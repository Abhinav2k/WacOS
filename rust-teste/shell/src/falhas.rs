//! "X fechou inesperadamente." no lugar do "X parou de funcionar" do Windows (crash_mac, padrão ligado; pedido de
//! 18/12/2026). O sem_windows.rs grava Windows Error Reporting\DontShowUI=1 (só HKCU), e o Windows não mostra mais a
//! janela dele. O Windows continua rodando o WerFault.exe para cada programa que cai ("WerFault.exe -u -p <pid> -s
//! <n>"): uma thread olha a lista de processos (toolhelp, a cada 1,5 s, só com o ajuste ligado), lê a linha de comando
//! de cada WerFault novo e acha o processo que caiu (ainda vivo enquanto o WerFault o examina). Só programas com
//! janela visível (um serviço ou um ajudante de fundo que cai não incomoda ninguém, como no Mac). O alerta do Mac
//! (alertas::escolher) tem Reabrir (o botão azul: abre o .exe de novo), Ignorar e Relatar… (o relatório do Windows,
//! Report.wer, no nosso TextEdit; sem ele, nada).
use std::collections::HashSet;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};

use comum::windows::core::*;
use comum::windows::Win32::Foundation::*;
use comum::windows::Win32::System::Diagnostics::ToolHelp::*;
use comum::windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use comum::windows::Win32::System::Threading::*;
use comum::windows::Win32::UI::WindowsAndMessaging::*;
use comum::*;

use crate::{alertas, apps, log, sem_windows, shell};

static RODANDO: AtomicBool = AtomicBool::new(false);

/// a linha de comando de outro processo (NtQueryInformationProcess, ProcessCommandLineInformation = 60)
fn linha_de_comando(pid: u32) -> Option<String> {
    type Nqip = unsafe extern "system" fn(HANDLE, u32, *mut c_void, u32, *mut u32) -> i32;
    unsafe {
        let nt = GetModuleHandleW(w!("ntdll.dll")).ok()?;
        let f: Nqip = std::mem::transmute(GetProcAddress(nt, s!("NtQueryInformationProcess"))?);
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u8; 4096];
        let mut n = 0u32;
        let st = f(p, 60, buf.as_mut_ptr() as *mut c_void, buf.len() as u32, &mut n);
        let _ = CloseHandle(p);
        if st < 0 {
            return None;
        }
        // UNICODE_STRING { Length: u16, MaximumLength: u16, Buffer: *u16 } seguido do texto, no mesmo buffer
        let len = u16::from_ne_bytes([buf[0], buf[1]]) as usize / 2;
        let ptr = *(buf.as_ptr().add(8) as *const *const u16);
        if ptr.is_null() || len == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len)))
    }
}
/// o pid depois do "-p" (WerFault de uma falha; o de um app travado usa /h e fica de fora)
pub fn pid_da_falha(cmd: &str) -> Option<u32> {
    let partes: Vec<&str> = cmd.split_whitespace().collect();
    if partes.iter().any(|p| p.eq_ignore_ascii_case("/h") || p.eq_ignore_ascii_case("-h")) {
        return None;
    }
    let i = partes.iter().position(|p| p.eq_ignore_ascii_case("-p"))?;
    partes.get(i + 1)?.parse().ok().filter(|&p| p != 0)
}
fn tem_janela_visivel(pid: u32) -> bool {
    struct B {
        pid: u32,
        achou: bool,
    }
    unsafe extern "system" fn cb(h: HWND, l: LPARAM) -> BOOL {
        let b = &mut *(l.0 as *mut B);
        let mut p = 0u32;
        GetWindowThreadProcessId(h, Some(&mut p));
        if p == b.pid && IsWindowVisible(h).as_bool() && GetWindow(h, GW_OWNER).unwrap_or_default().0.is_null() {
            b.achou = true;
            return FALSE;
        }
        TRUE
    }
    let mut b = B { pid, achou: false };
    unsafe {
        let _ = EnumWindows(Some(cb), LPARAM(&mut b as *mut B as isize));
    }
    b.achou
}
fn werfaults() -> Vec<u32> {
    let mut v = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut pe = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut pe).is_ok();
        while ok {
            let n = pe.szExeFile.iter().position(|&c| c == 0).unwrap_or(pe.szExeFile.len());
            if String::from_utf16_lossy(&pe.szExeFile[..n]).eq_ignore_ascii_case("WerFault.exe") {
                v.push(pe.th32ProcessID);
            }
            ok = Process32NextW(snap, &mut pe).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    v
}
/// o Report.wer mais novo deste .exe (o Windows o grava em ReportQueue ou ReportArchive alguns segundos depois)
fn relatorio(exe: &str) -> Option<std::path::PathBuf> {
    let nome = exe.rsplit(['\\', '/']).next()?.to_lowercase();
    let base = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").ok()?).join("Microsoft\\Windows\\WER");
    let mut melhor: Option<(std::time::SystemTime, std::path::PathBuf)> = None;
    for sub in ["ReportQueue", "ReportArchive"] {
        let Ok(rd) = std::fs::read_dir(base.join(sub)) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if !n.starts_with(&format!("appcrash_{nome}")) {
                continue;
            }
            let wer = e.path().join("Report.wer");
            let Ok(t) = std::fs::metadata(&wer).and_then(|m| m.modified()) else { continue };
            if melhor.as_ref().map_or(true, |m| t > m.0) {
                melhor = Some((t, wer));
            }
        }
    }
    melhor.map(|m| m.1)
}
fn alerta(exe: String, nome: String) {
    let titulo = tr("{app} fechou inesperadamente.").replace("{app}", &nome);
    let texto = tr("Clique em Reabrir para abrir o aplicativo de novo. Clique em Relatar para ver os detalhes.");
    let exe2 = exe.clone();
    let ok = alertas::escolher(
        &titulo,
        &texto,
        &tr("Reabrir"),
        &tr("Ignorar"),
        &tr("Relatar…"),
        Box::new(move |r| match r {
            1 => {
                log!("falhas: reabrindo {exe2}");
                shell::abrir(Some("open"), &exe2, "", "", SW_SHOWNORMAL);
            }
            2 => match relatorio(&exe2) {
                Some(p) => shell::abrir(Some("open"), &format!("{}\\{}", shell::dir(), nomes::EXE_TEXTEDIT), &format!("\"{}\"", p.display()), "", SW_SHOWNORMAL),
                None => log!("falhas: sem relatório do Windows para {exe2}"),
            },
            _ => {}
        }),
        &exe,
    );
    if !ok {
        log!("falhas: {nome} caiu, mas já havia um alerta na tela");
    }
}
fn vigia() {
    let meu = std::process::id();
    let mut vistos: HashSet<u32> = werfaults().into_iter().collect(); // os de antes de o Shell abrir não contam
    while sem_windows::crash_ligado() && !shell::foto() {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let agora = werfaults();
        vistos.retain(|p| agora.contains(p));
        for wf in agora {
            if !vistos.insert(wf) {
                continue;
            }
            let Some(cmd) = linha_de_comando(wf) else { continue };
            let Some(pid) = pid_da_falha(&cmd) else { continue };
            if pid == meu {
                continue;
            }
            let exe = apps::exe_of_pid(pid);
            let base = exe.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
            if exe.is_empty() || base == "explorer.exe" || base == "werfault.exe" || !tem_janela_visivel(pid) {
                log!("falhas: WerFault do pid {pid} ({exe}) sem janela; sem alerta");
                continue;
            }
            let nome = apps::exe_name(&exe);
            log!("falhas: {nome} ({exe}) caiu; alerta do Mac");
            shell::na_interface(Box::new(move || alerta(exe, nome)));
        }
    }
    RODANDO.store(false, Ordering::SeqCst);
}
/// na partida e quando os ajustes mudam: liga a vigia com crash_mac (ela sai sozinha quando desliga)
pub fn sync() {
    if !sem_windows::crash_ligado() || shell::foto() || RODANDO.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(vigia);
}

#[cfg(test)]
mod testes {
    use super::pid_da_falha;

    #[test]
    fn linha_do_werfault() {
        assert_eq!(pid_da_falha("C:\\WINDOWS\\system32\\WerFault.exe -u -p 12345 -s 678"), Some(12345));
        assert_eq!(pid_da_falha("WerFault.exe -u -p 0 -s 1"), None);
        assert_eq!(pid_da_falha("WerFault.exe /h /shared Global\\abc /t 1 /p 99"), None);
        assert_eq!(pid_da_falha("WerFault.exe -k -rq"), None);
    }
}
