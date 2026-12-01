//! O volume do próprio Spotify pelo painel da Ilha (pedido de 01/12/2026), pela Web API oficial (comum::spotify; a
//! conta é conectada em Ajustes > Ilha Dinâmica > Spotify). Uma thread à parte, para não travar a interface: o slider
//! manda PUT /v1/me/player/volume (com 150 ms de espera para juntar o arrasto) e, enquanto a Música do painel está à
//! vista, lê GET /v1/me/player a cada ~3 s para mostrar o volume real. Sem Premium (403), sem conta ou sem conexão, a
//! ilha volta ao volume do Spotify no mixer do Windows, como antes; o motivo vai uma vez para o log, sem tokens.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};

use crate::log;

#[derive(Default)]
struct Est {
    /// o volume pedido pelo slider (0..100) e quando
    quer: Option<u8>,
    quer_at: u64,
    /// o volume que o Spotify informou (ou o último pedido) e quando
    volume: Option<u8>,
    lido_at: u64,
    /// a Música do painel está à vista (atualizado a cada quadro dela)
    olhando_at: u64,
    /// o motivo de não poder usar a API (sem Premium...); vazio = pode
    bloqueio: String,
    /// conectado (lido do spotify.bin no máximo a cada 5 s)
    conectado: bool,
    conectado_at: u64,
}
static EST: Mutex<Option<Est>> = Mutex::new(None);
static CV: Condvar = Condvar::new();
static RODANDO: AtomicBool = AtomicBool::new(false);

fn agora() -> u64 {
    unsafe { comum::windows::Win32::System::SystemInformation::GetTickCount64() }
}
fn com<R>(f: impl FnOnce(&mut Est) -> R) -> R {
    let mut g = EST.lock().unwrap();
    f(g.get_or_insert_with(Est::default))
}
/// o painel pode mandar no volume do Spotify (conta conectada e sem bloqueio, como falta de Premium)
pub fn ativo() -> bool {
    let t = agora();
    let precisa = com(|e| e.conectado_at == 0 || t - e.conectado_at > 5000);
    if precisa {
        let c = comum::spotify::conectado(); // lê o arquivo cifrado: fora do lock
        com(|e| {
            if c && !e.conectado {
                e.bloqueio.clear(); // conectou de novo: tenta de novo
            }
            e.conectado = c;
            e.conectado_at = t;
        });
    }
    com(|e| e.conectado && e.bloqueio.is_empty())
}
/// o volume do Spotify (0..1) que a API informou nos últimos 10 s (ou o último pedido)
pub fn volume() -> Option<f32> {
    let t = agora();
    com(|e| e.volume.filter(|_| t - e.lido_at < 10_000 || e.quer.is_some()).map(|v| v as f32 / 100.0))
}
/// o slider mudou: manda (juntando o arrasto em 150 ms)
pub fn pede_volume(v: f32) {
    let n = (v.clamp(0.0, 1.0) * 100.0).round() as u8;
    let t = agora();
    com(|e| {
        e.quer = Some(n);
        e.quer_at = t;
        e.volume = Some(n);
        e.lido_at = t;
    });
    liga();
}
/// a Música do painel está à vista: lê o volume real de vez em quando
pub fn acompanha() {
    let t = agora();
    com(|e| e.olhando_at = t);
    liga();
}
fn liga() {
    CV.notify_all();
    if !RODANDO.swap(true, Ordering::SeqCst) {
        std::thread::spawn(trabalho);
    }
}
fn bloqueia(motivo: &str) {
    let novo = com(|e| {
        let n = e.bloqueio.is_empty();
        e.bloqueio = motivo.to_string();
        n
    });
    if novo {
        log!("spotify: volume pelo mixer do Windows ({motivo})");
    }
}
/// a resposta de um pedido: true = deu certo
fn trata(r: &std::result::Result<comum::siri::Resposta, String>, o_que: &str) -> bool {
    match r {
        Ok(x) if (200..300).contains(&x.status) => true,
        Ok(x) if x.status == 403 => {
            bloqueia("a Web API do Spotify exige o Premium para mudar o volume");
            false
        }
        Ok(x) if x.status == 404 => {
            log!("spotify: {o_que}: nenhum aparelho do Spotify ativo");
            false
        }
        Ok(x) if x.status == 429 => {
            log!("spotify: {o_que}: muitos pedidos, espera um pouco");
            false
        }
        Ok(x) => {
            log!("spotify: {o_que}: HTTP {}", x.status);
            false
        }
        Err(e) => {
            if !comum::spotify::conectado() {
                bloqueia(e);
            } else {
                log!("spotify: {o_que}: {e}");
            }
            false
        }
    }
}
fn trabalho() {
    let mut ocioso = agora();
    loop {
        // espera um aviso ou 100 ms
        {
            let g = EST.lock().unwrap();
            let _ = CV.wait_timeout(g, std::time::Duration::from_millis(100));
        }
        let t = agora();
        let (manda, ler, bloqueado) = com(|e| {
            let manda = if e.quer.is_some() && t - e.quer_at >= 150 { e.quer.take() } else { None };
            let ler = t - e.olhando_at < 4000 && t - e.lido_at >= 3000 && e.quer.is_none();
            (manda, ler, !e.bloqueio.is_empty())
        });
        if bloqueado {
            com(|e| e.quer = None);
        } else if let Some(n) = manda {
            let r = comum::spotify::api("PUT", &format!("/v1/me/player/volume?volume_percent={n}"));
            if trata(&r, "volume") {
                com(|e| e.lido_at = agora());
            }
            ocioso = t;
        } else if ler {
            let r = comum::spotify::api("GET", "/v1/me/player");
            if let Ok(x) = &r {
                if x.status == 200 {
                    if let Some(v) = x.corpo.find("\"device\"").and_then(|i| comum::spotify::jnum(&x.corpo[i..], "volume_percent")) {
                        com(|e| {
                            if e.quer.is_none() {
                                e.volume = Some(v.clamp(0.0, 100.0) as u8);
                            }
                            e.lido_at = agora();
                        });
                    }
                } else if x.status != 204 {
                    trata(&r, "leitura");
                    com(|e| e.lido_at = agora()); // não insiste a cada 100 ms
                } else {
                    com(|e| e.lido_at = agora());
                }
            } else {
                trata(&r, "leitura");
                com(|e| e.lido_at = agora());
            }
            ocioso = t;
        }
        // 30 s sem nada para fazer: a thread acaba (volta no próximo pedido)
        let parado = com(|e| e.quer.is_none() && t - e.olhando_at > 4000);
        if parado && t - ocioso > 30_000 {
            RODANDO.store(false, Ordering::SeqCst);
            if com(|e| e.quer.is_some() || agora() - e.olhando_at < 4000) && !RODANDO.swap(true, Ordering::SeqCst) {
                continue; // pediram enquanto fechava
            }
            return;
        }
        if !parado {
            ocioso = t;
        }
    }
}
