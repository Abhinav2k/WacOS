//! "Esconder as telas do Windows" (esconder_telas_windows, padrão ligado; pedido de 18/12/2026: "chega de ver qualquer
//! coisa do Windows") e "crash_mac" (padrão ligado): valores do registro do usuário (só HKCU, nada da máquina toda)
//! aplicados pelo Shell ao abrir e quando os ajustes mudam. O valor de antes de cada um fica no ajustes.txt
//! (antes_<id>; "x" = não existia) e volta exatamente como era quando o ajuste é desligado. Só guarda o de antes de
//! um valor que o Shell de fato trocou.
//!  - esconder_telas_windows: a sugestão de janelas do encaixe (Snap Assist) e a barra do encaixe no alto da tela, a
//!    Game Bar e a gravação em segundo plano (GameDVR), o botão dos Widgets, o Copilot (a política de usuário
//!    documentada TurnOffWindowsCopilot e o botão), o Print Screen abrindo a Ferramenta de Captura (o PrtSc vai para a
//!    nossa Captura de Tela pelo gancho do teclado). O Mixer de Volume do Windows (sndvol.exe) fecha ao aparecer e
//!    abre o menu Som da barra de menus no lugar (sem a barra: Ajustes > Som; a página de som das Configurações já
//!    vira Ajustes > Som pelo ajustes_no_lugar_windows). O aviso de reinício do Windows Update só tem políticas da máquina
//!    (HKLM): fica de fora. Os Widgets também só têm política da máquina (Dsh\AllowNewsAndInterests): fica só o botão.
//!  - crash_mac: Windows Error Reporting\DontShowUI=1, sem o "X parou de funcionar"; o Shell mostra o alerta do Mac
//!    "X fechou inesperadamente." (falhas.rs).
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use comum::windows::Win32::Foundation::*;
use comum::windows::Win32::System::Registry::*;
use comum::windows::Win32::UI::Accessibility::*;
use comum::windows::Win32::UI::WindowsAndMessaging::*;
use comum::*;

use crate::{apps, log, menubar, shell, som};

struct Reg {
    /// a chave do valor de antes no ajustes.txt: antes_<id>
    id: &'static str,
    chave: &'static str,
    nome: &'static str,
    valor: u32,
}
const ADV: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced";
const TELAS: [Reg; 9] = [
    Reg { id: "snap_flyout", chave: ADV, nome: "EnableSnapAssistFlyout", valor: 0 },
    Reg { id: "snap_bar", chave: ADV, nome: "EnableSnapBar", valor: 0 },
    Reg { id: "gamebar_captura", chave: "Software\\Microsoft\\Windows\\CurrentVersion\\GameDVR", nome: "AppCaptureEnabled", valor: 0 },
    Reg { id: "gamebar_dvr", chave: "System\\GameConfigStore", nome: "GameDVR_Enabled", valor: 0 },
    Reg { id: "gamebar_controle", chave: "Software\\Microsoft\\GameBar", nome: "UseNexusForGameBarEnabled", valor: 0 },
    // o Windows 11 recente protege este valor (UCPD): a gravação pode falhar; aí nada é guardado e fica como está
    Reg { id: "widgets_botao", chave: ADV, nome: "TaskbarDa", valor: 0 },
    Reg { id: "copilot_politica", chave: "Software\\Policies\\Microsoft\\Windows\\WindowsCopilot", nome: "TurnOffWindowsCopilot", valor: 1 },
    Reg { id: "copilot_botao", chave: ADV, nome: "ShowCopilotButton", valor: 0 },
    Reg { id: "prtsc_recorte", chave: "Control Panel\\Keyboard", nome: "PrintScreenKeyForSnippingEnabled", valor: 0 },
];
const CRASH: [Reg; 1] = [Reg { id: "wer_dontshowui", chave: "Software\\Microsoft\\Windows\\Windows Error Reporting", nome: "DontShowUI", valor: 1 }];

/// lido no sync (o gancho do teclado não lê ajustes)
static ESCONDER: AtomicBool = AtomicBool::new(false);

pub fn esconder_ligado() -> bool {
    shell::setting("esconder_telas_windows", "1") == "1"
}
pub fn crash_ligado() -> bool {
    shell::setting("crash_mac", "1") == "1"
}
/// para o gancho do teclado: o PrtSc vai para a nossa Captura e o Win+G (Game Bar) é engolido
pub fn esconder() -> bool {
    ESCONDER.load(Ordering::Relaxed)
}

fn ler(chave: &str, nome: &str) -> Option<u32> {
    let mut v = 0u32;
    let mut cb = 4u32;
    let (k, n) = (wz(chave), wz(nome));
    unsafe { RegGetValueW(HKEY_CURRENT_USER, pc(&k), pc(&n), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as *mut _), Some(&mut cb)).ok().ok()? };
    Some(v)
}
fn gravar(chave: &str, nome: &str, v: u32) -> bool {
    let (k, n) = (wz(chave), wz(nome));
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, pc(&k), pc(&n), REG_DWORD.0, Some(&v as *const _ as *const _), 4).is_ok() }
}
fn apagar(chave: &str, nome: &str) {
    let (k, n) = (wz(chave), wz(nome));
    unsafe {
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, pc(&k), pc(&n));
    }
}
/// liga (grava o valor, guardando o de antes) ou desliga (devolve o de antes); true se mudou algo no registro
fn aplica(lista: &[Reg], on: bool) -> bool {
    let mut mudou = false;
    for r in lista {
        let k = format!("antes_{}", r.id);
        let antes = shell::setting(&k, "");
        if on {
            let atual = ler(r.chave, r.nome);
            if atual == Some(r.valor) {
                continue;
            }
            if gravar(r.chave, r.nome, r.valor) {
                if antes.is_empty() {
                    shell::set_setting(&k, &atual.map(|v| v.to_string()).unwrap_or_else(|| "x".into()));
                }
                log!("sem_windows: {}\\{} = {} (antes: {:?})", r.chave, r.nome, r.valor, atual);
                mudou = true;
            } else {
                log!("sem_windows: {}\\{} não pôde ser gravado; fica como está", r.chave, r.nome);
            }
        } else if !antes.is_empty() {
            if antes == "x" {
                apagar(r.chave, r.nome);
            } else if let Ok(v) = antes.parse::<u32>() {
                gravar(r.chave, r.nome, v);
            }
            shell::set_setting(&k, "");
            log!("sem_windows: {}\\{} devolvido ({antes})", r.chave, r.nome);
            mudou = true;
        }
    }
    mudou
}
/// o Explorador e os outros releem a barra de tarefas e as políticas (numa thread: o broadcast pode demorar)
fn avisa() {
    std::thread::spawn(|| unsafe {
        for t in ["TraySettings", "Policy", "WindowsThemeElement"] {
            let w = wz(t);
            let mut r = 0usize;
            let _ = SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w.as_ptr() as isize), SMTO_ABORTIFHUNG, 2000, Some(&mut r));
        }
    });
}
/// na partida e quando o ajustes.txt muda
pub fn sync() {
    if shell::foto() {
        return;
    }
    let esc = esconder_ligado();
    ESCONDER.store(esc, Ordering::Relaxed);
    let a = aplica(&TELAS, esc);
    aplica(&CRASH, crash_ligado());
    if a {
        avisa();
    }
}

// ---------------------------------------------------------------- o Mixer de Volume do Windows (sndvol.exe)

static PIDS: Mutex<Option<HashMap<u32, bool>>> = Mutex::new(None);

fn e_sndvol(pid: u32) -> bool {
    let mut g = PIDS.lock().unwrap_or_else(|e| e.into_inner());
    let m = g.get_or_insert_with(HashMap::new);
    if let Some(v) = m.get(&pid) {
        return *v;
    }
    if m.len() > 256 {
        m.clear();
    }
    let v = apps::exe_of_pid(pid).to_lowercase().ends_with("\\sndvol.exe");
    m.insert(pid, v);
    v
}
unsafe extern "system" fn ao_mostrar(_: HWINEVENTHOOK, _: u32, h: HWND, obj: i32, child: i32, _: u32, _: u32) {
    if obj != OBJID_WINDOW.0 || child != 0 || h.0.is_null() || !ESCONDER.load(Ordering::Relaxed) || GetAncestor(h, GA_ROOT) != h || !GetWindow(h, GW_OWNER).unwrap_or_default().0.is_null() {
        return;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(h, Some(&mut pid));
    if pid == 0 || !e_sndvol(pid) {
        return;
    }
    // some já (não pisca) e fecha; o nosso menu Som abre no lugar (sem a barra de menus: Ajustes > Som)
    let _ = SetWindowPos(h, None, -32000, -32000, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
    let _ = PostMessageW(h, WM_CLOSE, WPARAM(0), LPARAM(0));
    log!("sem_windows: Mixer de Volume do Windows fechado; menu Som no lugar");
    shell::na_interface(Box::new(|| match menubar::sound_icon() {
        Some(r) if !som::is_open() => som::toggle(r),
        Some(_) => {}
        None => shell::open_settings("ms-settings:sound"),
    }));
}
/// na partida: aplica os valores e vigia o Mixer de Volume
pub fn iniciar() {
    sync();
    unsafe {
        let _ = SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(ao_mostrar), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
    }
}
