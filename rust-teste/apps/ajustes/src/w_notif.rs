//! Notificações: o que vinha de Sistema > Notificações do Windows. Cada app tem a chave
//! HKCU\...\Notifications\Settings\<AUMID> (Enabled=0 desliga); as opções gerais ficam em valores NOC_GLOBAL_* e
//! nas dicas do ContentDeliveryManager.
#![allow(dead_code)]

use std::sync::Mutex;

use comum::windows::Win32::System::Registry::HKEY_CURRENT_USER;
use comum::*;

use crate::modelo::*;
use crate::paginas::*;
use crate::rebuild;
use crate::w_comum as wc;

const NS: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings";
const CDM: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager";

/// AUMID → nome (lido numa thread: o shell:AppsFolder de cada app leva alguns milissegundos)
static APPS: Mutex<Option<Vec<(String, String)>>> = Mutex::new(None);
static LENDO: Mutex<bool> = Mutex::new(false);

fn nome_sistema(aumid: &str) -> Option<&'static str> {
    const M: &[(&str, &str)] = &[
        ("Windows.SystemToast.SecurityAndMaintenance", "Segurança e Manutenção"),
        ("Windows.SystemToast.WindowsUpdate", "Windows Update"),
        ("Windows.SystemToast.BackgroundAccess", "Bateria e apps em segundo plano"),
        ("Windows.SystemToast.AutoPlay", "Reprodução Automática"),
        ("Windows.SystemToast.BthQuickPair", "Bluetooth"),
        ("Windows.SystemToast.Print.Notification", "Impressão"),
        ("Windows.SystemToast.Suggested", "Sugestões"),
        ("Windows.SystemToast.StartupApp", "Aplicativos de inicialização"),
        ("Windows.SystemToast.HelloFace", "Windows Hello"),
        ("Windows.Defender.SecurityCenter", "Segurança do Windows"),
    ];
    M.iter().find(|(k, _)| *k == aumid).map(|(_, v)| *v)
}
fn le_agora() -> Vec<(String, String)> {
    let mut r: Vec<(String, String)> = Vec::new();
    for k in wc::subkeys(HKEY_CURRENT_USER, NS) {
        let nome = match nome_sistema(&k) {
            Some(n) => tr(n),
            None => {
                if k.starts_with("Windows.SystemToast.") || k.starts_with("Microsoft.Windows.") && !k.contains('!') {
                    continue;
                }
                match wc::nome_aumid(&k) {
                    Some(n) => n,
                    None => continue,
                }
            }
        };
        if r.iter().any(|(_, n)| *n == nome) {
            continue;
        }
        r.push((k, nome));
    }
    r.sort_by_key(|(_, n)| n.to_lowercase());
    r
}
fn apps() -> Option<Vec<(String, String)>> {
    if let Some(l) = APPS.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        return Some(l.clone());
    }
    if crate::modo_foto() {
        return Some(le_agora().into_iter().take(8).collect());
    }
    let mut lendo = LENDO.lock().unwrap_or_else(|e| e.into_inner());
    if !*lendo {
        *lendo = true;
        std::thread::spawn(|| {
            unsafe {
                let _ = comum::windows::Win32::System::Com::CoInitializeEx(None, comum::windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
            }
            let l = le_agora();
            *APPS.lock().unwrap_or_else(|e| e.into_inner()) = Some(l);
            rebuild();
        });
    }
    None
}
fn reg_flag(label: &str, key: &'static str, name: &'static str, def: u32, detail: &str) -> Row {
    toggle(label, move || wc::dword_or(HKEY_CURRENT_USER, key, name, def) != 0, move |on| {
        wc::set_dword(HKEY_CURRENT_USER, key, name, on as u32);
    }, detail)
}
/// os grupos novos da página Notificações
pub fn grupos() -> Vec<Group> {
    let mut gs = Vec::new();
    gs.push(g(vec![
        reg_flag("Mostrar notificações na tela bloqueada", NS, "NOC_GLOBAL_SETTING_ALLOW_TOASTS_ABOVE_LOCK", 1, ""),
        reg_flag("Permitir que as notificações toquem sons", NS, "NOC_GLOBAL_SETTING_ALLOW_NOTIFICATION_SOUND", 1, ""),
        wc::so_windows("Não Incomodar automático", "ms-settings:notifications", "Horários e situações em que o Não Incomodar liga sozinho"),
    ], "", ""));
    let mut gr = g(vec![], "Notificações dos Aplicativos", "");
    match apps() {
        None => gr.rows.push(note("Lendo os aplicativos…")),
        Some(l) => {
            for (aumid, nome) in l {
                let (a1, a2) = (aumid.clone(), aumid.clone());
                let mut r = toggle(&nome, move || wc::dword_or(HKEY_CURRENT_USER, &format!("{NS}\\{a1}"), "Enabled", 1) != 0, move |on| {
                    wc::set_dword(HKEY_CURRENT_USER, &format!("{NS}\\{a2}"), "Enabled", on as u32);
                }, "");
                r.literal_value = true;
                gr.rows.push(r);
            }
            if gr.rows.is_empty() {
                gr.rows.push(note("Nenhum aplicativo enviou notificações ainda."));
            }
        }
    }
    gs.push(gr);
    gs.push(g(vec![
        reg_flag("Mostrar a experiência de boas-vindas do Windows", CDM, "SubscribedContent-310093Enabled", 1, "Depois de atualizações e ao entrar, para mostrar novidades"),
        reg_flag("Sugerir maneiras de configurar o dispositivo", "Software\\Microsoft\\Windows\\CurrentVersion\\UserProfileEngagement", "ScoobeSystemSettingEnabled", 1, ""),
        reg_flag("Dicas e sugestões ao usar o Windows", CDM, "SubscribedContent-338389Enabled", 1, ""),
    ], "Dicas do Windows", ""));
    gs
}
