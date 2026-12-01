//! O Spotify pela Web API oficial (pedido de 01/12/2026: "conectar o volume do painel ao volume do próprio Spotify").
//! OAuth com PKCE (sem segredo): a pessoa cria um app grátis em developer.spotify.com/dashboard e cola o Client ID
//! (ajuste ilha_spotify_client); "Conectar" abre o login no navegador, um servidorzinho em 127.0.0.1:43821 pega o
//! código uma vez, e o refresh_token fica cifrado com o DPAPI em %APPDATA%\Shell\spotify.bin. O access_token vive só
//! na memória e é renovado quando expira. Nada de token nos logs.
use std::ffi::c_void;
use std::io::{Read, Write};
use std::sync::Mutex;

use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Cryptography::*;

use crate::data_path;
use crate::siri::{http, jle, Formato, Provedor, Resposta};

pub const PORTA: u16 = 43821;
pub const REDIRECT: &str = "http://127.0.0.1:43821/callback";
const ESCOPOS: &str = "user-read-playback-state user-modify-playback-state";
static CONTAS: Provedor = Provedor { nome: "Spotify", fmt: Formato::Nada, host: "accounts.spotify.com", caminho: "", caminho_modelos: "", porta: 443, precisa_chave: false, preferido: "", modelos: &[], site: "developer.spotify.com" };
static API: Provedor = Provedor { nome: "Spotify", fmt: Formato::Nada, host: "api.spotify.com", caminho: "", caminho_modelos: "", porta: 443, precisa_chave: false, preferido: "", modelos: &[], site: "developer.spotify.com" };

// ---- o refresh_token cifrado (DPAPI): "client_id\nrefresh_token"
fn arquivo() -> std::path::PathBuf {
    data_path("spotify.bin")
}
fn grava(client: &str, refresh: &str) -> bool {
    let t: Vec<u16> = format!("{client}\n{refresh}").encode_utf16().collect();
    unsafe {
        let inb = CRYPT_INTEGER_BLOB { cbData: (t.len() * 2) as u32, pbData: t.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        if CryptProtectData(&inb, w!("WacOS Spotify"), None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).is_err() {
            return false;
        }
        let ok = std::fs::write(arquivo(), std::slice::from_raw_parts(out.pbData, out.cbData as usize)).is_ok();
        std::ptr::write_bytes(out.pbData, 0, out.cbData as usize);
        let _ = LocalFree(HLOCAL(out.pbData as *mut c_void));
        ok
    }
}
/// (client_id, refresh_token) guardados; None = não conectado
fn le() -> Option<(String, String)> {
    let b = std::fs::read(arquivo()).ok()?;
    if b.is_empty() || b.len() >= 65536 {
        return None;
    }
    unsafe {
        let inb = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        CryptUnprotectData(&inb, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).ok()?;
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(out.pbData as *const u16, out.cbData as usize / 2));
        std::ptr::write_bytes(out.pbData, 0, out.cbData as usize);
        let _ = LocalFree(HLOCAL(out.pbData as *mut c_void));
        let (c, r) = s.split_once('\n')?;
        (!c.is_empty() && !r.is_empty()).then(|| (c.to_string(), r.to_string()))
    }
}
/// conectado (tem o refresh_token guardado)
pub fn conectado() -> bool {
    le().is_some()
}
/// esquece a conta (apaga o spotify.bin e o access_token da memória)
pub fn desconecta() {
    let _ = std::fs::remove_file(arquivo());
    *ACESSO.lock().unwrap() = None;
}

// ---- PKCE: o verificador aleatório e o desafio SHA-256 em base64url sem "="
fn aleatorio(n: usize) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
    let mut b = vec![0u8; n];
    unsafe {
        let _ = BCryptGenRandom(BCRYPT_ALG_HANDLE::default(), &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    }
    b.iter().map(|x| A[*x as usize % A.len()] as char).collect()
}
fn sha256(m: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut d = m.to_vec();
    d.push(0x80);
    while d.len() % 64 != 56 {
        d.push(0);
    }
    d.extend_from_slice(&((m.len() as u64) * 8).to_be_bytes());
    for bl in d.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([bl[i * 4], bl[i * 4 + 1], bl[i * 4 + 2], bl[i * 4 + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    let mut o = [0u8; 32];
    for i in 0..8 {
        o[i * 4..i * 4 + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    o
}
fn base64url(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut o = String::new();
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        if c.len() > 1 {
            o.push(T[(n >> 6) as usize & 63] as char);
        }
        if c.len() > 2 {
            o.push(T[n as usize & 63] as char);
        }
    }
    o
}
fn url_cod(t: &str) -> String {
    t.bytes()
        .map(|c| match c {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (c as char).to_string(),
            _ => format!("%{c:02X}"),
        })
        .collect()
}
/// um número do JSON ("volume_percent": 42)
pub fn jnum(s: &str, chave: &str) -> Option<f64> {
    let k = format!("\"{chave}\"");
    let i = s.find(&k)? + k.len();
    let r = s[i..].trim_start().strip_prefix(':')?.trim_start();
    let n: String = r.chars().take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-').collect();
    n.parse().ok()
}

// ---- o access_token na memória
struct Acesso {
    token: String,
    vence: std::time::Instant,
}
static ACESSO: Mutex<Option<Acesso>> = Mutex::new(None);
fn guarda_acesso(r: &Resposta) -> Option<String> {
    let token = jle(&r.corpo, "access_token", 0)?.0;
    let dura = jnum(&r.corpo, "expires_in").unwrap_or(3600.0);
    *ACESSO.lock().unwrap() = Some(Acesso { token: token.clone(), vence: std::time::Instant::now() + std::time::Duration::from_secs_f64((dura - 60.0).max(30.0)) });
    Some(token)
}
const FORM: &str = "Content-Type: application/x-www-form-urlencoded\r\n";
/// o access_token válido (renova com o refresh_token se venceu). Bloqueia: só fora da thread da interface.
/// Err = o motivo, sem dados sensíveis
pub fn acesso() -> std::result::Result<String, String> {
    if let Some(a) = ACESSO.lock().unwrap().as_ref() {
        if std::time::Instant::now() < a.vence {
            return Ok(a.token.clone());
        }
    }
    let (client, refresh) = le().ok_or_else(|| "não conectado".to_string())?;
    let corpo = format!("grant_type=refresh_token&refresh_token={}&client_id={}", url_cod(&refresh), url_cod(&client));
    let r = http(&CONTAS, "POST", "/api/token", FORM, corpo.as_bytes(), 15000);
    if r.status != 200 {
        if r.status == 400 || r.status == 401 {
            desconecta(); // o acesso foi revogado: precisa conectar de novo
        }
        return Err(if r.status == 0 { "sem conexão".into() } else { format!("renovação HTTP {}", r.status) });
    }
    if let Some((novo, _)) = jle(&r.corpo, "refresh_token", 0) {
        grava(&client, &novo); // o Spotify pode trocar o refresh_token
    }
    guarda_acesso(&r).ok_or_else(|| "resposta sem token".to_string())
}
/// um pedido à Web API com o access_token; o status e o corpo
pub fn api(metodo: &str, caminho: &str) -> std::result::Result<Resposta, String> {
    let t = acesso()?;
    // o PUT sem corpo precisa do tamanho (senão o Spotify responde 411)
    let cab = format!("Authorization: Bearer {t}\r\n{}", if metodo == "PUT" { "Content-Length: 0\r\n" } else { "" });
    let r = http(&API, metodo, caminho, &cab, &[], 10000);
    if r.status == 401 {
        *ACESSO.lock().unwrap() = None; // venceu antes da hora: a próxima renova
    }
    Ok(r)
}

/// conecta: abre o login no navegador, espera o retorno em 127.0.0.1:43821 (até 3 min), troca o código pelos tokens,
/// guarda o refresh_token e devolve o nome da conta. Bloqueia (rodar numa thread). Err = o motivo para mostrar
pub fn conecta(client: &str) -> std::result::Result<String, String> {
    let client = client.trim();
    if client.len() < 16 {
        return Err("Client ID inválido".into());
    }
    let verif = aleatorio(64);
    let desafio = base64url(&sha256(verif.as_bytes()));
    let estado = aleatorio(24);
    let lst = std::net::TcpListener::bind(("127.0.0.1", PORTA)).map_err(|_| format!("a porta {PORTA} está ocupada"))?;
    lst.set_nonblocking(true).map_err(|e| e.to_string())?;
    let url = format!(
        "https://accounts.spotify.com/authorize?client_id={}&response_type=code&redirect_uri={}&code_challenge_method=S256&code_challenge={}&state={}&scope={}",
        url_cod(client),
        url_cod(REDIRECT),
        desafio,
        estado,
        url_cod(ESCOPOS)
    );
    if !crate::shell_open(&url, None) {
        return Err("não abriu o navegador".into());
    }
    // espera o navegador voltar (uma vez só, até 3 minutos)
    let fim = std::time::Instant::now() + std::time::Duration::from_secs(180);
    let (codigo, erro) = loop {
        if std::time::Instant::now() > fim {
            return Err("o tempo para entrar no Spotify acabou".into());
        }
        match lst.accept() {
            Ok((mut c, _)) => {
                let _ = c.set_nonblocking(false);
                let _ = c.set_read_timeout(Some(std::time::Duration::from_secs(5)));
                let mut b = [0u8; 4096];
                let n = c.read(&mut b).unwrap_or(0);
                let pedido = String::from_utf8_lossy(&b[..n]).to_string();
                let linha = pedido.lines().next().unwrap_or("");
                let caminho = linha.split(' ').nth(1).unwrap_or("");
                if !caminho.starts_with("/callback") {
                    let _ = c.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                    continue;
                }
                let q = caminho.split_once('?').map(|x| x.1).unwrap_or("");
                let par = |k: &str| q.split('&').find_map(|p| p.split_once('=').filter(|(a, _)| *a == k).map(|(_, v)| v.to_string()));
                let ok = par("state").as_deref() == Some(estado.as_str()) && par("code").is_some();
                let pagina = if ok {
                    "<!doctype html><meta charset=utf-8><title>WacOS</title><body style=\"font:16px system-ui;background:#111;color:#eee;display:grid;place-items:center;height:90vh\"><div>Pronto, pode fechar esta janela. / Done, you can close this window.</div>"
                } else {
                    "<!doctype html><meta charset=utf-8><title>WacOS</title><body style=\"font:16px system-ui;background:#111;color:#eee;display:grid;place-items:center;height:90vh\"><div>Não deu para conectar. Tente de novo nos Ajustes. / Couldn't connect, try again in Settings.</div>"
                };
                let _ = c.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{pagina}", pagina.len()).as_bytes());
                break (if ok { par("code") } else { None }, par("error"));
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => std::thread::sleep(std::time::Duration::from_millis(150)),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(150)),
        }
    };
    let codigo = codigo.ok_or_else(|| match erro.as_deref() {
        Some("access_denied") => "a autorização foi recusada".to_string(),
        _ => "o retorno do Spotify não confere".to_string(),
    })?;
    let corpo = format!("grant_type=authorization_code&code={}&redirect_uri={}&client_id={}&code_verifier={}", url_cod(&codigo), url_cod(REDIRECT), url_cod(client), verif);
    let r = http(&CONTAS, "POST", "/api/token", FORM, corpo.as_bytes(), 15000);
    if r.status != 200 {
        return Err(if r.status == 0 { "sem conexão".into() } else { format!("o Spotify recusou o código (HTTP {})", r.status) });
    }
    let refresh = jle(&r.corpo, "refresh_token", 0).ok_or_else(|| "resposta sem refresh_token".to_string())?.0;
    if !grava(client, &refresh) {
        return Err("não deu para guardar o acesso".into());
    }
    guarda_acesso(&r);
    // o nome da conta
    let eu = api("GET", "/v1/me").map_err(|e| e)?;
    Ok(jle(&eu.corpo, "display_name", 0).map(|x| x.0).filter(|n| !n.is_empty()).or_else(|| jle(&eu.corpo, "id", 0).map(|x| x.0)).unwrap_or_else(|| "Spotify".into()))
}

#[cfg(test)]
mod testes {
    // o desafio S256 conferido com o hashlib do Python (sha256 + base64url sem "=")
    #[test]
    fn pkce_do_rfc() {
        let v = "dBjftJeZ4CVP-mJ92K9mlFZ2E8-QK1g3sOKFS8rkLIs";
        assert_eq!(super::base64url(&super::sha256(v.as_bytes())), "J5knlZk-UfA9DLsCIQzkKedcypad1DL78Gm67DPaVqY");
        assert_eq!(super::jnum("{\"device\":{\"volume_percent\": 42}}", "volume_percent"), Some(42.0));
    }
}
