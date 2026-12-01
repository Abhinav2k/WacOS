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
use comum::siri;
use comum::windows::Win32::Media::Audio::*;
use comum::windows::Win32::Media::MMSYSERR_NOERROR;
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
// Motor "windows": as vozes do próprio Windows (Windows.Media.SpeechSynthesis), no PC, sem internet e sem custo; o texto
// vira um WAV na memória e toca pelo PlaySound. Motores "gemini" e "openai" (pedido de 01/12/2026: "voz mais realista, em
// tempo real"): um pedido só, com a chave já colada para a Siri, lido aos pedaços (Gemini por SSE, OpenAI pelo corpo em
// partes); o PCM (16 bits, 24 kHz, mono) vai para o waveOut assim que chega. Falhou antes de tocar: a voz do Windows lê.
static FALA_MX: Mutex<Vec<u8>> = Mutex::new(Vec::new()); // o som tocando agora (o PlaySound lê daqui até acabar)
static FALA_FIM: AtomicU64 = AtomicU64::new(0); // quando termina (GetTickCount64); 0 = calada
static FALA_GEN: AtomicI32 = AtomicI32::new(0);
/// o waveOut das vozes da nuvem: o aparelho, os buffers na fila e quando a fila termina de tocar
struct Wo {
    h: isize,
    bufs: Vec<(Box<WAVEHDR>, Vec<u8>)>,
    fim: u64,
}
unsafe impl Send for Wo {}
static WO: Mutex<Wo> = Mutex::new(Wo { h: 0, bufs: Vec::new(), fim: 0 });

fn agora() -> u64 {
    unsafe { GetTickCount64() }
}
pub fn falando() -> bool {
    agora() < FALA_FIM.load(Ordering::SeqCst)
}
fn wo_fecha(w: &mut Wo) {
    if w.h == 0 {
        return;
    }
    let h = HWAVEOUT(w.h as *mut _);
    unsafe {
        let _ = waveOutReset(h);
        for (hdr, _) in w.bufs.iter_mut() {
            let _ = waveOutUnprepareHeader(h, &mut **hdr, std::mem::size_of::<WAVEHDR>() as u32);
        }
        w.bufs.clear();
        let _ = waveOutClose(h);
    }
    w.h = 0;
}
fn wo_toca(pcm: &[u8], gen: i32) -> bool {
    let mut w = WO.lock().unwrap();
    if gen != FALA_GEN.load(Ordering::SeqCst) || pcm.len() < 2 {
        return false;
    }
    unsafe {
        if w.h == 0 {
            let f = WAVEFORMATEX { wFormatTag: WAVE_FORMAT_PCM as u16, nChannels: 1, nSamplesPerSec: 24000, nAvgBytesPerSec: 48000, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
            let mut h = HWAVEOUT::default();
            if waveOutOpen(Some(&mut h), WAVE_MAPPER, &f, 0, 0, CALLBACK_NULL) != MMSYSERR_NOERROR {
                return false;
            }
            w.h = h.0 as isize;
            w.fim = 0;
        }
        let h = HWAVEOUT(w.h as *mut _);
        let mut dados = pcm[..pcm.len() & !1].to_vec();
        let mut hdr = Box::new(WAVEHDR { lpData: PSTR(dados.as_mut_ptr()), dwBufferLength: dados.len() as u32, ..Default::default() });
        let tam = std::mem::size_of::<WAVEHDR>() as u32;
        if waveOutPrepareHeader(h, &mut *hdr, tam) != MMSYSERR_NOERROR || waveOutWrite(h, &mut *hdr, tam) != MMSYSERR_NOERROR {
            return false;
        }
        let ms = dados.len() as u64 * 1000 / 48000;
        w.bufs.push((hdr, dados)); // o Vec não muda de lugar ao entrar na lista: o ponteiro do cabeçalho continua valendo
        w.fim = w.fim.max(agora()) + ms;
    }
    true
}
pub fn calar() {
    FALA_GEN.fetch_add(1, Ordering::SeqCst);
    let _g = FALA_MX.lock().unwrap();
    if FALA_FIM.load(Ordering::SeqCst) != 0 {
        unsafe {
            let _ = PlaySoundW(PCWSTR::null(), None, SND_FLAGS(0));
        }
    }
    wo_fecha(&mut WO.lock().unwrap());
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
fn fala_windows(texto: &str, nome_voz: &str, gen: i32) {
    match sintetiza(texto, nome_voz) {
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
}
fn de_base64(t: &str) -> Vec<u8> {
    let mut o = Vec::with_capacity(t.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in t.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => continue,
        } as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            o.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    o
}
/// o pedido com a resposta lida aos pedaços: `cada(pedaço)` assim que chega. Devolve o status (0 = sem conexão)
fn http_aos_pedacos(pv: &siri::Provedor, caminho: &str, cab: &str, corpo: &[u8], cada: &mut dyn FnMut(&[u8]) -> bool, erro_corpo: &mut Vec<u8>) -> u32 {
    use comum::windows::Win32::Networking::WinHttp::*;
    let mut status = 0u32;
    unsafe {
        let s = WinHttpOpen(w!("WacOS-Voz/1.0"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0);
        let hz = wz(pv.host);
        let c = if s.is_null() { std::ptr::null_mut() } else { WinHttpConnect(s, pc(&hz), pv.porta, 0) };
        let cz = wz(caminho);
        let q = if c.is_null() { std::ptr::null_mut() } else { WinHttpOpenRequest(c, w!("POST"), pc(&cz), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), WINHTTP_FLAG_SECURE) };
        if !s.is_null() {
            let _ = WinHttpSetTimeouts(s, 10000, 10000, 15000, 45000);
        }
        let cabw: Vec<u16> = cab.encode_utf16().collect();
        let ok = !q.is_null()
            && WinHttpSendRequest(q, Some(&cabw), Some(corpo.as_ptr() as *const std::ffi::c_void), corpo.len() as u32, corpo.len() as u32, 0).is_ok()
            && WinHttpReceiveResponse(q, std::ptr::null_mut()).is_ok();
        if ok {
            let mut sz = 4u32;
            let _ = WinHttpQueryHeaders(q, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(), Some(&mut status as *mut _ as *mut std::ffi::c_void), &mut sz, std::ptr::null_mut());
            let mut b = vec![0u8; 64 * 1024];
            loop {
                let mut n = 0u32;
                if WinHttpQueryDataAvailable(q, &mut n).is_err() || n == 0 {
                    break;
                }
                let mut lido = 0u32;
                if WinHttpReadData(q, b.as_mut_ptr() as *mut std::ffi::c_void, n.min(b.len() as u32), &mut lido).is_err() || lido == 0 {
                    break;
                }
                let pedaco = &b[..lido as usize];
                if status != 200 {
                    if erro_corpo.len() < 65536 {
                        erro_corpo.extend_from_slice(pedaco);
                    }
                    continue;
                }
                if !cada(pedaco) {
                    break; // calada no meio: para de ler
                }
            }
        }
        for h in [q, c, s] {
            if !h.is_null() {
                let _ = WinHttpCloseHandle(h);
            }
        }
    }
    status
}
/// o modelo de voz do Gemini desta conta (da lista do serviço: o "flash lite" de voz mais novo; 01/12/2026: começou a falar
/// em 0,6 s, o flash em 1,8 s); guardado até reiniciar. ilha_ia_gemini_modelo escolhe um à mão
fn modelo_tts_gemini(pv: &siri::Provedor, cab: &str) -> String {
    let mao = shell::setting("ilha_ia_gemini_modelo", "");
    if !mao.is_empty() {
        return mao;
    }
    static ACHADO: Mutex<String> = Mutex::new(String::new());
    let mut a = ACHADO.lock().unwrap();
    if !a.is_empty() {
        return a.clone();
    }
    let r = siri::http(pv, "GET", pv.caminho_modelos, cab, b"", 20000);
    let mut v = Vec::new();
    let mut at = 0;
    while let Some((n, fim)) = siri::jle(&r.corpo, "name", at) {
        at = fim + 1;
        if let Some(m) = n.strip_prefix("models/") {
            if m.contains("tts") && !m.contains("pro") {
                v.push(m.to_string());
            }
        }
    }
    let peso = |m: &str| (if m.contains("preview") { 2 } else { 0 }) + (if m.contains("lite") { 0 } else { 1 });
    v.sort_by(|a, b| peso(a).cmp(&peso(b)).then(b.cmp(a)));
    *a = v.first().cloned().unwrap_or_else(|| "gemini-2.5-flash-preview-tts".into());
    log!("voz: modelo de voz do Gemini {} (lista: {})", a, v.join(", "));
    a.clone()
}
/// a voz realista: um pedido só, tocando cada pedaço de áudio assim que chega. true = falou (mesmo que só uma parte)
fn fala_nuvem(texto: &str, motor: &str, nome_voz: &str, gen: i32) -> bool {
    let gemini = motor == "gemini";
    let p = if gemini { 1 } else { 3 }; // os índices de PROVEDORES: Google Gemini e OpenAI
    let pv = &siri::PROVEDORES[p];
    let chave = siri::le_chave(p);
    if chave.is_empty() {
        log!("voz: {motor} sem a chave do {}; voz do Windows", pv.nome);
        return false;
    }
    let cab = siri::cabecalhos(pv, &chave);
    drop(chave);
    let t0 = agora();
    let mut pend: Vec<u8> = Vec::new();
    let mut sse = String::new();
    let mut tocou = false;
    let mut parar = false;
    // o primeiro pedaço sai com 0,15 s (começar logo); os outros com 0,4 s (menos buffers no waveOut)
    let solta = |pend: &mut Vec<u8>, fim: bool, tocou: &mut bool, parar: &mut bool| {
        let min = if *tocou { 19200 } else { 7200 };
        if pend.len() < 2 || (!fim && pend.len() < min) {
            return;
        }
        let n = pend.len() & !1;
        if !wo_toca(&pend[..n], gen) {
            *parar = true;
            return;
        }
        if !*tocou {
            log!("voz: {motor} começou a falar em {} ms", agora() - t0);
        }
        *tocou = true;
        pend.drain(..n);
        let fim_wo = WO.lock().unwrap().fim;
        FALA_FIM.store(fim_wo.max(agora() + 30000), Ordering::SeqCst); // ainda vem mais
    };
    let voz = |padrao: &str| if nome_voz.is_empty() { padrao.to_string() } else { nome_voz.to_string() };
    let mut erro_corpo = Vec::new();
    let st = if gemini {
        let caminho = format!("/v1beta/models/{}:streamGenerateContent?alt=sse", modelo_tts_gemini(pv, &cab));
        let body = format!(
            "{{\"contents\":[{{\"parts\":[{{\"text\":{}}}]}}],\"generationConfig\":{{\"responseModalities\":[\"AUDIO\"],\"speechConfig\":{{\"voiceConfig\":{{\"prebuiltVoiceConfig\":{{\"voiceName\":{}}}}}}}}}}}",
            siri::jstr(texto),
            siri::jstr(&voz("Kore"))
        );
        http_aos_pedacos(pv, &caminho, &cab, body.as_bytes(), &mut |d: &[u8]| {
            sse.push_str(&String::from_utf8_lossy(d));
            loop {
                let (e, pulo) = match (sse.find("\r\n\r\n"), sse.find("\n\n")) {
                    (Some(a), Some(b)) if a <= b => (a, 4),
                    (_, Some(b)) => (b, 2),
                    (Some(a), None) => (a, 4),
                    (None, None) => break,
                };
                let ev: String = sse.drain(..e + pulo).collect();
                let mut at = 0;
                while let Some(i) = ev[at..].find("\"inlineData\"") {
                    match siri::jle(&ev, "data", at + i) {
                        Some((b64, fim)) => {
                            pend.extend(de_base64(&b64));
                            at = fim + 1;
                        }
                        None => break,
                    }
                }
                solta(&mut pend, false, &mut tocou, &mut parar);
            }
            !parar && gen == FALA_GEN.load(Ordering::SeqCst)
        }, &mut erro_corpo)
    } else {
        let body = format!(
            "{{\"model\":\"gpt-4o-mini-tts\",\"voice\":{},\"input\":{},\"response_format\":\"pcm\",\"instructions\":\"Speak naturally and warmly, at a lively conversational pace, like a helpful voice assistant.\"}}",
            siri::jstr(&voz("marin")),
            siri::jstr(texto)
        );
        http_aos_pedacos(pv, "/v1/audio/speech", &cab, body.as_bytes(), &mut |d: &[u8]| {
            pend.extend_from_slice(d);
            solta(&mut pend, false, &mut tocou, &mut parar);
            !parar && gen == FALA_GEN.load(Ordering::SeqCst)
        }, &mut erro_corpo)
    };
    drop(cab);
    if gen != FALA_GEN.load(Ordering::SeqCst) {
        return true;
    }
    solta(&mut pend, true, &mut tocou, &mut parar);
    if !tocou {
        let e = if st == 0 { "sem conexão".to_string() } else { format!("HTTP {st} {}", siri::erro_do_servico(&String::from_utf8_lossy(&erro_corpo)).chars().take(160).collect::<String>()) };
        log!("voz: {motor} não falou ({e}); voz do Windows");
        return false;
    }
    FALA_FIM.store(WO.lock().unwrap().fim + 250, Ordering::SeqCst);
    log!("voz: {motor} terminou de receber em {} ms", agora() - t0);
    true
}
/// lê o texto em voz alta. motor: "windows" (no PC), "gemini" ou "openai" (realistas, com a chave da Siri; falhou: lê com
/// a do Windows). nome_voz vazio = a padrão do motor (Windows: a padrão do Windows; Gemini: Kore; OpenAI: marin)
pub fn falar(texto: &str, motor: &str, nome_voz: &str) {
    calar();
    if texto.is_empty() {
        return;
    }
    let gen = FALA_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    FALA_FIM.store(agora() + 30000, Ordering::SeqCst); // "falando" já enquanto prepara
    let (texto, motor, nome_voz) = (texto.to_string(), motor.to_string(), nome_voz.to_string());
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        if (motor == "gemini" || motor == "openai") && fala_nuvem(&texto, &motor, &nome_voz, gen) {
            return;
        }
        if gen == FALA_GEN.load(Ordering::SeqCst) {
            fala_windows(&texto, if motor == "windows" { &nome_voz } else { "" }, gen);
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
pub fn palavra_parar() {
    *PAL_PEDIDO.lock().unwrap() = None;
    PAL_GEN.fetch_add(1, Ordering::SeqCst);
}
fn escuta_palavra(to: isize, msg: u32, nome: &str, gen: i32) -> Result<u32> {
    let tag = idioma_de_gramatica();
    let rec = if tag.is_empty() { SpeechRecognizer::new()? } else { SpeechRecognizer::Create(&Language::CreateLanguage(&HSTRING::from(&tag))?)? };
    // o nome que a pessoa escolheu ("Hey Siri" por padrão) e as variações com "hey", "ei" e "ok" na frente
    let baixo = nome.to_lowercase();
    let mut base = baixo.as_str();
    for pre in ["hey ", "ei ", "ok ", "oi "] {
        if let Some(r) = base.strip_prefix(pre) {
            if !r.is_empty() {
                base = r;
                break;
            }
        }
    }
    let mut frases: Vec<HSTRING> = Vec::new();
    for f in [baixo.clone(), format!("hey {base}"), format!("ei {base}"), format!("ok {base}"), if base.chars().count() >= 6 { base.to_string() } else { String::new() }] {
        if !f.is_empty() && !frases.iter().any(|x| x.to_string() == f) {
            frases.push(HSTRING::from(f));
        }
    }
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
