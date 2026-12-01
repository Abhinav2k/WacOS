//! voz.cpp: Ditado (o microfone da Siri e do Spotlight): o reconhecimento de fala do próprio Windows
//! (Windows.Media.SpeechRecognition), numa thread. Uma frase por vez: o texto parcial chega enquanto a pessoa fala
//! (HypothesisGenerated) e o final quando ela para (1,2 s de silêncio). Idioma: o do WacOS, se o Windows tiver; senão o de
//! fala do Windows. Precisa do "Reconhecimento de fala online" ligado (Privacidade > Fala); desligado, avisa (Privacidade).
//! Mensagens para a janela que pediu: wParam = Tipo, lParam = Box<String> (quem recebe solta com `texto`).
#![allow(dead_code)]

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::Mutex;

use comum::windows::core::*;
use comum::windows::Foundation::{IAsyncOperation, TimeSpan, TypedEventHandler};
use comum::windows::Globalization::Language;
use comum::windows::Media::SpeechRecognition::*;
use comum::windows::Media::SpeechSynthesis::SpeechSynthesizer;
use comum::windows::Storage::Streams::DataReader;
use comum::windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FLAGS, SND_MEMORY, SND_NODEFAULT};
use comum::windows::Win32::System::SystemInformation::GetTickCount64;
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
static PAL_GEN: AtomicI32 = AtomicI32::new(0); // a escuta da palavra de ativação (`palavra`): cada uma tem um número
static PAL_ATIVA: AtomicBool = AtomicBool::new(false); // a sessão contínua dela ainda segura o microfone
/// a palavra pedida (a Ilha): o ditado da Siri/Spotlight pausa a escuta e, ao terminar, liga de novo com isto
static PAL_PEDIDO: Mutex<Option<(isize, u32, String)>> = Mutex::new(None);
fn retoma_palavra() {
    let p = PAL_PEDIDO.lock().unwrap().clone();
    if let Some((to, msg, nome)) = p {
        palavra(HWND(to as *mut _), msg, &nome);
    }
}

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
fn para_ditado() {
    GEN.fetch_add(1, Ordering::SeqCst);
    if let Some(op) = OP.lock().unwrap().as_ref() {
        let _ = op.Cancel();
    }
    ATIVA.store(false, Ordering::SeqCst);
}
pub fn parar() {
    let era = ATIVA.load(Ordering::SeqCst);
    para_ditado();
    if era {
        retoma_palavra(); // a escuta da palavra de ativação (se houver) volta
    }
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
    para_ditado();
    let gen = GEN.fetch_add(1, Ordering::SeqCst) + 1;
    ATIVA.store(true, Ordering::SeqCst);
    PAL_GEN.fetch_add(1, Ordering::SeqCst); // a palavra de ativação larga o microfone antes; volta no fim
    let to = to.0 as isize;
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        for _ in 0..40 {
            if !PAL_ATIVA.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50)); // até 2 s para a escuta da palavra fechar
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
        {
            let mut g = OP.lock().unwrap();
            if gen == GEN.load(Ordering::SeqCst) {
                *g = None;
                ATIVA.store(false, Ordering::SeqCst);
            }
        }
        if gen == GEN.load(Ordering::SeqCst) {
            retoma_palavra();
        }
    });
}

// ---------------------------------------------------------------- fala (a resposta da IA da Ilha em voz alta)
// As vozes do próprio Windows (Windows.Media.SpeechSynthesis), no PC, sem internet e sem custo. O texto vira um WAV na
// memória (numa thread) e toca pelo PlaySound assíncrono; `falando` diz se ainda toca pela duração do WAV.
static FALA_MX: Mutex<Vec<u8>> = Mutex::new(Vec::new()); // o som tocando agora (o PlaySound lê daqui até acabar)
static FALA_FIM: AtomicU64 = AtomicU64::new(0); // quando termina (GetTickCount64); 0 = calada
static FALA_GEN: AtomicI32 = AtomicI32::new(0);

fn agora() -> u64 {
    unsafe { GetTickCount64() }
}
pub fn falando() -> bool {
    agora() < FALA_FIM.load(Ordering::SeqCst)
}
pub fn calar() {
    FALA_GEN.fetch_add(1, Ordering::SeqCst);
    let _g = FALA_MX.lock().unwrap();
    if FALA_FIM.load(Ordering::SeqCst) != 0 {
        unsafe {
            let _ = PlaySoundW(PCWSTR::null(), None, SND_FLAGS(0));
        }
    }
    FALA_FIM.store(0, Ordering::SeqCst);
}
fn sintetiza(texto: &str, nome_voz: &str) -> Result<(Vec<u8>, String)> {
    let s = SpeechSynthesizer::new()?;
    // automática: a voz padrão do Windows (a resposta vem na língua que a pessoa falou, não na da interface);
    // escolhida no Ajustes: a de mesmo nome
    if !nome_voz.is_empty() {
        for v in SpeechSynthesizer::AllVoices()? {
            if v.DisplayName()?.to_string() == nome_voz {
                s.SetVoice(&v)?;
                break;
            }
        }
    }
    let st = s.SynthesizeTextToStreamAsync(&HSTRING::from(texto))?.get()?;
    let n = st.Size()?;
    if !(64..=(64u64 << 20)).contains(&n) {
        return Err(Error::from(E_FAIL));
    }
    let rd = DataReader::CreateDataReader(&st.GetInputStreamAt(0)?)?;
    rd.LoadAsync(n as u32)?.get()?;
    let mut b = vec![0u8; n as usize];
    rd.ReadBytes(&mut b)?;
    Ok((b, s.Voice()?.DisplayName()?.to_string()))
}
/// lê o texto em voz alta (nome_voz vazio: a voz padrão do Windows)
pub fn falar(texto: &str, nome_voz: &str) {
    calar();
    if texto.is_empty() {
        return;
    }
    let gen = FALA_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    FALA_FIM.store(agora() + 30000, Ordering::SeqCst); // "falando" já enquanto prepara
    let (texto, nome_voz) = (texto.to_string(), nome_voz.to_string());
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        match sintetiza(&texto, &nome_voz) {
            Ok((mut b, voz)) => {
                // a duração pelo cabeçalho do WAV: bytes por segundo (offset 28) e o tamanho do bloco "data"
                let rd32 = |b: &[u8], i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
                let por_seg = rd32(&b, 28);
                let mut dados = b.len() as u32 - 44;
                let mut i = 12usize;
                while i + 8 <= b.len() {
                    let tam = rd32(&b, i + 4);
                    if &b[i..i + 4] == b"data" {
                        dados = tam;
                        break;
                    }
                    i += 8 + tam as usize + (tam & 1) as usize;
                }
                let ms = if por_seg > 0 { dados as u64 * 1000 / por_seg as u64 } else { 0 };
                let mut g = FALA_MX.lock().unwrap();
                if gen != FALA_GEN.load(Ordering::SeqCst) {
                    return; // calada (ou outra fala) enquanto preparava
                }
                unsafe {
                    let _ = PlaySoundW(PCWSTR::null(), None, SND_FLAGS(0));
                }
                std::mem::swap(&mut *g, &mut b);
                let ok = unsafe { PlaySoundW(PCWSTR(g.as_ptr() as *const u16), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT).as_bool() };
                FALA_FIM.store(if ok { agora() + ms + 150 } else { 0 }, Ordering::SeqCst);
                log!("voz: falando {ms} ms ({voz})");
            }
            Err(e) => {
                log!("voz: não falou (0x{:08X} {})", e.code().0 as u32, e.message());
                if gen == FALA_GEN.load(Ordering::SeqCst) {
                    FALA_FIM.store(0, Ordering::SeqCst);
                }
            }
        }
    });
}

// ---------------------------------------------------------------- palavra de ativação ("Sexta-feira")
// Uma sessão contínua do reconhecimento do Windows com uma gramática de lista (só o nome, "ei <nome>", "ok <nome>"): roda
// no PC e só aceita confiança média ou alta. O microfone fica em uso o tempo todo: por isso é um ajuste à parte,
// desligado por padrão. Enquanto a Ilha ouve o comando (`ouvir`) ela para; a Ilha liga de novo quando termina.
fn idioma_de_gramatica() -> String {
    let codigo = comum::idioma::code().to_lowercase();
    if let Ok(v) = SpeechRecognizer::SupportedGrammarLanguages() {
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
/// a língua em que a palavra de ativação é ouvida (a do WacOS, se houver gramática; senão a de fala do Windows):
/// o nome do assistente segue ela ("Sexta-feira" num reconhecedor em inglês nunca seria ouvido)
pub fn lingua_da_palavra() -> String {
    static T: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    T.get_or_init(|| {
        let t = idioma_de_gramatica();
        if !t.is_empty() {
            return t;
        }
        SpeechRecognizer::new().and_then(|r| r.CurrentLanguage()).and_then(|l| l.LanguageTag()).map(|x| x.to_string()).unwrap_or_default()
    })
    .clone()
}
pub fn palavra_parar() {
    *PAL_PEDIDO.lock().unwrap() = None;
    PAL_GEN.fetch_add(1, Ordering::SeqCst);
}
fn escuta_palavra(to: isize, msg: u32, nome: &str, gen: i32) -> Result<u32> {
    let tag = idioma_de_gramatica();
    let rec = if tag.is_empty() { SpeechRecognizer::new()? } else { SpeechRecognizer::Create(&Language::CreateLanguage(&HSTRING::from(&tag))?)? };
    let baixo = nome.to_lowercase();
    let frases: Vec<HSTRING> = [baixo.clone(), format!("ei {baixo}"), format!("ok {baixo}"), format!("hey {baixo}")].iter().map(HSTRING::from).collect();
    let lista: comum::windows::Foundation::Collections::IIterable<HSTRING> = comum::windows::Foundation::Collections::IIterable::<HSTRING>::try_from(frases)?;
    rec.Constraints()?.Append(&SpeechRecognitionListConstraint::CreateWithTag(&lista, &HSTRING::from("palavra"))?)?;
    let c = rec.CompileConstraintsAsync()?.get()?;
    if c.Status()? != SpeechRecognitionResultStatus::Success {
        log!("voz: a palavra de ativação não compilou ({:?}, {tag})", c.Status()?);
        return Ok(60000);
    }
    let fim = std::sync::Arc::new(AtomicI32::new(-1));
    let ses = rec.ContinuousRecognitionSession()?;
    ses.SetAutoStopSilenceTimeout(TimeSpan { Duration: 24 * 3600 * 10_000_000 })?;
    ses.ResultGenerated(&TypedEventHandler::<SpeechContinuousRecognitionSession, SpeechContinuousRecognitionResultGeneratedEventArgs>::new(move |_, a| {
        if let Some(a) = a.as_ref() {
            let r = a.Result()?;
            if r.Status()? != SpeechRecognitionResultStatus::Success {
                return Ok(());
            }
            let conf = r.Confidence()?;
            if conf != SpeechRecognitionConfidence::High && conf != SpeechRecognitionConfidence::Medium {
                return Ok(());
            }
            log!("voz: palavra de ativação (\"{}\", confiança {:?})", r.Text()?, conf);
            if gen == PAL_GEN.load(Ordering::SeqCst) {
                unsafe {
                    let _ = PostMessageW(HWND(to as *mut _), msg, WPARAM(0), LPARAM(0));
                }
            }
        }
        Ok(())
    }))?;
    let f2 = fim.clone();
    ses.Completed(&TypedEventHandler::<SpeechContinuousRecognitionSession, SpeechContinuousRecognitionCompletedEventArgs>::new(move |_, a| {
        if let Some(a) = a.as_ref() {
            f2.store(a.Status()?.0, Ordering::SeqCst);
        }
        Ok(())
    }))?;
    ses.StartAsync()?.get()?;
    log!("voz: esperando a palavra \"{nome}\" ({})", if tag.is_empty() { "idioma de fala do Windows" } else { &tag });
    while gen == PAL_GEN.load(Ordering::SeqCst) && fim.load(Ordering::SeqCst) < 0 {
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    if fim.load(Ordering::SeqCst) < 0 {
        if let Ok(op) = ses.CancelAsync() {
            let _ = op.get();
        }
        return Ok(0);
    }
    log!("voz: a escuta da palavra parou sozinha ({})", fim.load(Ordering::SeqCst));
    Ok(3000)
}
/// escuta contínua só do nome (gramática local): `msg` para `to` ao ouvir
pub fn palavra(to: HWND, msg: u32, nome: &str) {
    let to = to.0 as isize;
    *PAL_PEDIDO.lock().unwrap() = Some((to, msg, nome.to_string()));
    let gen = PAL_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    if nome.is_empty() {
        return;
    }
    let nome = nome.to_string();
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        for _ in 0..40 {
            if !PAL_ATIVA.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50)); // a sessão anterior ainda fechando
        }
        if gen != PAL_GEN.load(Ordering::SeqCst) || ATIVA.load(Ordering::SeqCst) {
            return; // parada de novo, ou o ditado está com o microfone
        }
        PAL_ATIVA.store(true, Ordering::SeqCst);
        let espera = match escuta_palavra(to, msg, &nome, gen) {
            Ok(e) => e,
            Err(e) => {
                log!("voz: palavra de ativação: erro 0x{:08X} {}", e.code().0 as u32, e.message());
                60000
            }
        };
        PAL_ATIVA.store(false, Ordering::SeqCst);
        if espera > 0 {
            let mut t = 0;
            while t < espera && gen == PAL_GEN.load(Ordering::SeqCst) {
                std::thread::sleep(std::time::Duration::from_millis(200));
                t += 200;
            }
            if gen == PAL_GEN.load(Ordering::SeqCst) && !ATIVA.load(Ordering::SeqCst) {
                palavra(HWND(to as *mut _), msg, &nome);
            }
        }
    });
}
