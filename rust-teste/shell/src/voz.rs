//! voz.cpp: Ditado (o microfone da Siri e do Spotlight): o reconhecimento de fala do próprio Windows
//! (Windows.Media.SpeechRecognition), numa thread. Uma frase por vez: o texto parcial chega enquanto a pessoa fala
//! (HypothesisGenerated) e o final quando ela para (1,2 s de silêncio). Idioma: o do WacOS, se o Windows tiver; senão o de
//! fala do Windows. Precisa do "Reconhecimento de fala online" ligado (Privacidade > Fala); desligado, avisa (Privacidade).
//! Mensagens para a janela que pediu: wParam = Tipo, lParam = Box<String> (quem recebe solta com `texto`).
#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Mutex;

use comum::windows::core::*;
use comum::windows::Foundation::{IAsyncOperation, TimeSpan, TypedEventHandler};
use comum::windows::Globalization::Language;
use comum::windows::Media::SpeechRecognition::*;
use comum::windows::Win32::Foundation::*;
use comum::windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use comum::windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SW_SHOWNORMAL};
use comum::*;

use crate::{log, shell};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(usize)]
pub enum Tipo {
    Parcial = 0,
    Final = 1,
    Erro = 2,
    Privacidade = 3,
}
impl Tipo {
    pub fn de(w: WPARAM) -> Tipo {
        match w.0 {
            0 => Tipo::Parcial,
            1 => Tipo::Final,
            3 => Tipo::Privacidade,
            _ => Tipo::Erro,
        }
    }
}
static OP: Mutex<Option<IAsyncOperation<SpeechRecognitionResult>>> = Mutex::new(None);
static GEN: AtomicI32 = AtomicI32::new(0);
static ATIVA: AtomicBool = AtomicBool::new(false);

/// o texto de uma mensagem de voz (solta a memória)
pub unsafe fn texto(l: LPARAM) -> String {
    if l.0 == 0 {
        return String::new();
    }
    *Box::from_raw(l.0 as *mut String)
}
fn manda(to: isize, msg: u32, gen: i32, t: Tipo, s: String) {
    if gen != GEN.load(Ordering::SeqCst) {
        return; // de uma escuta que já foi parada
    }
    let p = Box::into_raw(Box::new(s));
    unsafe {
        if PostMessageW(HWND(to as *mut _), msg, WPARAM(t as usize), LPARAM(p as isize)).is_err() {
            drop(Box::from_raw(p)); // a janela sumiu: o texto se perde
        }
    }
}
/// o idioma do WacOS entre os que o Windows reconhece (pt-BR, en-US...); vazio = o de fala do Windows
fn idioma_de_fala() -> String {
    let codigo = comum::idioma::code().to_lowercase();
    if let Ok(v) = SpeechRecognizer::SupportedTopicLanguages() {
        for l in v {
            if let Ok(tag) = l.LanguageTag() {
                let tag = tag.to_string();
                if tag.to_lowercase().starts_with(&codigo) {
                    return tag;
                }
            }
        }
    }
    String::new()
}
pub fn ouvindo() -> bool {
    ATIVA.load(Ordering::SeqCst)
}
pub fn parar() {
    GEN.fetch_add(1, Ordering::SeqCst);
    if let Some(op) = OP.lock().unwrap().as_ref() {
        let _ = op.Cancel();
    }
    ATIVA.store(false, Ordering::SeqCst);
}
fn escuta(to: isize, msg: u32, gen: i32, tag: &str) -> Result<()> {
    let rec = if tag.is_empty() { SpeechRecognizer::new()? } else { SpeechRecognizer::Create(&Language::CreateLanguage(&HSTRING::from(tag))?)? };
    let t = rec.Timeouts()?;
    t.SetInitialSilenceTimeout(TimeSpan { Duration: 6 * 10_000_000 })?;
    t.SetEndSilenceTimeout(TimeSpan { Duration: 12 * 1_000_000 })?;
    rec.HypothesisGenerated(&TypedEventHandler::<SpeechRecognizer, SpeechRecognitionHypothesisGeneratedEventArgs>::new(move |_, a| {
        if let Some(a) = a.as_ref() {
            manda(to, msg, gen, Tipo::Parcial, a.Hypothesis()?.Text()?.to_string());
        }
        Ok(())
    }))?;
    let c = rec.CompileConstraintsAsync()?.get()?;
    if c.Status()? != SpeechRecognitionResultStatus::Success {
        log!("voz: não preparou o reconhecimento ({:?}, {tag})", c.Status()?);
        manda(to, msg, gen, Tipo::Erro, tr("O reconhecimento de fala do Windows não está disponível neste idioma."));
        return Ok(());
    }
    log!("voz: ouvindo ({})", if tag.is_empty() { "idioma de fala do Windows" } else { tag });
    let op = {
        let mut g = OP.lock().unwrap();
        if gen != GEN.load(Ordering::SeqCst) {
            return Ok(());
        }
        let op = rec.RecognizeAsync()?;
        *g = Some(op.clone());
        op
    };
    let r = op.get()?;
    let t = r.Text()?.to_string();
    log!("voz: {} letras (estado {:?})", t.chars().count(), r.Status()?);
    manda(to, msg, gen, Tipo::Final, t);
    Ok(())
}
/// começa a ouvir; o texto vai para `to` com a mensagem `msg`
pub fn ouvir(to: HWND, msg: u32) {
    parar();
    let gen = GEN.fetch_add(1, Ordering::SeqCst) + 1;
    ATIVA.store(true, Ordering::SeqCst);
    let to = to.0 as isize;
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let tag = idioma_de_fala();
        if let Err(e) = escuta(to, msg, gen, &tag) {
            let hr = e.code().0 as u32;
            // 0x800704C7: cancelada pela pessoa (clicou no microfone de novo, fechou o painel)
            if hr != 0x8007_04C7 {
                log!("voz: erro 0x{hr:08X} {}", e.message());
                if hr == 0x8004_5509 {
                    // o reconhecimento online está desligado: abre a página do Windows onde se liga (Privacidade > Fala)
                    if gen == GEN.load(Ordering::SeqCst) {
                        shell::abrir(Some("open"), "ms-settings:privacy-speech", "", "", SW_SHOWNORMAL);
                    }
                    manda(to, msg, gen, Tipo::Privacidade, tr("Para ditar, ligue o \"Reconhecimento de fala online\" em Configurações do Windows > Privacidade > Fala."));
                } else if hr == 0x8007_0005 {
                    manda(to, msg, gen, Tipo::Erro, tr("O Windows não deixou usar o microfone. Libere em Configurações > Privacidade > Microfone."));
                } else {
                    manda(to, msg, gen, Tipo::Erro, tr("Não deu para ouvir agora. Confira se há um microfone ligado."));
                }
            }
        }
        let mut g = OP.lock().unwrap();
        if gen == GEN.load(Ordering::SeqCst) {
            *g = None;
            ATIVA.store(false, Ordering::SeqCst);
        }
    });
}
