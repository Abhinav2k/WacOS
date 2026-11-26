//! revelar.cpp: "Clique no papel de parede para mostrar a mesa" (macOS Sonoma/Sequoia): um clique num lugar vazio da mesa
//! empurra as janelas para as bordas, deixando uma faixa de cada uma; outro clique ou ativar qualquer janela as traz de
//! volta. Animado por miniaturas do DWM numa camada por cima (mola suave do Mac); as janelas de verdade pulam para o lugar
//! final escondidas atrás dela. O gancho do mouse só anota o ponto (uma thread dela pergunta o que está embaixo).
//! O caminho das fotos pelo compositor (revelar_motor=composicao, fotogpu.cpp) não foi portado: sempre miniaturas.
#![allow(dead_code)]

use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};

use comum::windows::core::*;
use comum::windows::Win32::Foundation::*;
use comum::windows::Win32::Graphics::Dwm::*;
use comum::windows::Win32::Graphics::Gdi::*;
use comum::windows::Win32::System::Com::*;
use comum::windows::Win32::System::SystemInformation::GetTickCount;
use comum::windows::Win32::System::Threading::GetCurrentThreadId;
use comum::windows::Win32::UI::Accessibility::*;
use comum::windows::Win32::UI::HiDpi::GetDpiForWindow;
use comum::windows::Win32::UI::Shell::{IVirtualDesktopManager, VirtualDesktopManager};
use comum::windows::Win32::UI::WindowsAndMessaging::*;
use comum::*;

use crate::missioncontrol;
use crate::{anim, apps, dock, ilha, log, menubar, mesa, notificacoes, shell, spotlight, ui};

const WM_RV_CLICK: u32 = WM_APP + 80;
const WM_RV_FRAME: u32 = WM_APP + 81;
const WM_RV_DOWN: u32 = WM_APP + 82;
const WM_RV_UP: u32 = WM_APP + 83;
const PEEK: i32 = 40; // px de cada janela que ficam à mostra na borda
const RESPONSE: f32 = 0.42;
const DAMPING: f32 = 0.95;

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Idle,
    Out,
    Back,
    SettleOut,
    SettleBack,
}
#[derive(Clone, Copy, Default)]
struct Moved {
    h: isize,
    from: RECT,
    to: RECT,
    failed: bool,
    at_edge: bool,
    /// parte visível da janela (sem a borda invisível)
    src: RECT,
}
struct S {
    wnd: HWND,
    ov: HWND,
    revealed: bool,
    anim_at: u32,
    moved: Vec<Moved>,
    uia: Option<IUIAutomation>,
    phase: Phase,
    t0: f64,
    dur: f32,
    ov_rect: RECT,
    desk_thumbs: Vec<isize>,
    win_thumbs: Vec<isize>,
    from_k: f32,
}
static SS: Global<Option<S>> = Global::new(None);
fn s() -> &'static mut S {
    SS.get().get_or_insert_with(|| S { wnd: HWND::default(), ov: HWND::default(), revealed: false, anim_at: 0, moved: Vec::new(), uia: None, phase: Phase::Idle, t0: 0.0, dur: 0.45, ov_rect: RECT::default(), desk_thumbs: Vec::new(), win_thumbs: Vec::new(), from_k: 0.0 })
}
static HOOK: AtomicIsize = AtomicIsize::new(0);
static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);
static WORKER: AtomicU32 = AtomicU32::new(0);
static WND: AtomicIsize = AtomicIsize::new(0);

fn is_desktop_window(h: HWND) -> bool {
    mesa::is_desk_class(&shell::class_name(unsafe { GetAncestor(h, GA_ROOT) }))
}
/// o gancho só anota o ponto e passa adiante (WindowFromPoint aqui travava o mouse do PC com o app ocupado, 20/11/2026)
unsafe extern "system" fn mouse_hook(code: i32, w_: WPARAM, l: LPARAM) -> LRESULT {
    let wk = WORKER.load(Ordering::Relaxed);
    if code == HC_ACTION as i32 && wk != 0 && (w_.0 == WM_LBUTTONDOWN as usize || w_.0 == WM_LBUTTONUP as usize) {
        let m = &*(l.0 as *const MSLLHOOKSTRUCT);
        let lp = ((m.pt.y as u16 as u32) << 16 | m.pt.x as u16 as u32) as isize;
        let _ = PostThreadMessageW(wk, if w_.0 == WM_LBUTTONDOWN as usize { WM_RV_DOWN } else { WM_RV_UP }, WPARAM((m.flags & LLMHF_INJECTED != 0) as usize), LPARAM(lp));
    }
    CallNextHookEx(HHOOK(HOOK.load(Ordering::Relaxed) as *mut _), code, w_, l)
}
fn worker() {
    unsafe {
        let mut msg = MSG::default();
        let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE); // cria a fila antes de o gancho postar
        let (mut down, mut down_on_desk) = (POINT::default(), false);
        while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
            let pt = POINT { x: get_x_lparam(msg.lParam), y: get_y_lparam(msg.lParam) };
            if msg.message == WM_RV_DOWN || msg.message == WM_RV_UP {
                ilha::botao_mouse(msg.message == WM_RV_DOWN, pt);
            }
            if msg.message == WM_RV_DOWN {
                if notificacoes::is_open() {
                    // diagnóstico: onde o clique cai com a Central aberta
                    log!("clique com a Central aberta: {},{} sobre {}{}", pt.x, pt.y, shell::class_name(GetAncestor(WindowFromPoint(pt), GA_ROOT)), if msg.wParam.0 != 0 { " (simulado)" } else { "" });
                }
                down = pt;
                down_on_desk = is_desktop_window(WindowFromPoint(pt));
                if down_on_desk && spotlight::is_open() {
                    spotlight::clicked_desktop();
                }
            } else if msg.message == WM_RV_UP && down_on_desk {
                down_on_desk = false;
                if (pt.x - down.x).abs() <= 4 && (pt.y - down.y).abs() <= 4 {
                    // clique, não arrasto de seleção
                    let _ = PostMessageW(HWND(WND.load(Ordering::Relaxed) as *mut _), WM_RV_CLICK, WPARAM(0), msg.lParam);
                }
            }
        }
    }
}
/// vazio = não há ícone da área de trabalho embaixo do clique
fn empty_spot(pt: POINT) -> bool {
    unsafe {
        if shell::class_name(GetAncestor(WindowFromPoint(pt), GA_ROOT)) == "SequoiaMesa" {
            return !mesa::icon_at(pt); // a nossa mesa não tem itens de UI Automation
        }
        let Some(uia) = s().uia.clone() else { return true };
        let Ok(e) = uia.ElementFromPoint(pt) else { return true };
        let tw = uia.ControlViewWalker().ok();
        let mut cur = Some(e);
        for _ in 0..3 {
            let Some(c) = cur.take() else { break };
            let t = c.CurrentControlType().unwrap_or_default();
            if t == UIA_ListItemControlTypeId {
                return false;
            }
            if t == UIA_ListControlTypeId || t == UIA_PaneControlTypeId {
                break;
            }
            cur = tw.as_ref().and_then(|w| w.GetParentElement(&c).ok());
        }
        true
    }
}
fn wanted(h: HWND, vdm: Option<&IVirtualDesktopManager>) -> bool {
    unsafe {
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || apps::is_shell_window(h) {
            return false;
        }
        let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
        if (ex & WS_EX_TOOLWINDOW.0 != 0 && ex & WS_EX_APPWINDOW.0 == 0) || ex & WS_EX_TOPMOST.0 != 0 {
            return false;
        }
        if !GetWindow(h, GW_OWNER).unwrap_or_default().0.is_null() && ex & WS_EX_APPWINDOW.0 == 0 {
            return false;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut _ as *mut _, 4);
        if cloaked != 0 || GetWindowTextLengthW(h) == 0 || is_desktop_window(h) {
            return false;
        }
        let c = shell::class_name(h);
        if c == "Shell_TrayWnd" || c == "Shell_SecondaryTrayWnd" {
            return false;
        }
        if let Some(v) = vdm {
            if let Ok(on) = v.IsWindowOnCurrentVirtualDesktop(h) {
                if !on.as_bool() {
                    return false;
                }
            }
        }
        true
    }
}
fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}
/// posição da janela (tela) para o avanço k (0 lugar, 1 borda)
fn at(m: &Moved, k: f32) -> RECT {
    let dx = lerp(0.0, (m.to.left - m.from.left) as f32, k).round() as i32;
    RECT { left: m.from.left + dx, top: m.from.top, right: m.from.right + dx, bottom: m.from.bottom }
}
fn clear_thumbs() {
    let st = s();
    unsafe {
        for t in st.desk_thumbs.drain(..).chain(st.win_thumbs.drain(..)).filter(|t| *t != 0) {
            let _ = DwmUnregisterThumbnail(t);
        }
    }
}
fn place_thumbs(k: f32) {
    let st = s();
    let o = st.ov_rect;
    for (i, m) in st.moved.iter().enumerate() {
        let Some(&th) = st.win_thumbs.get(i) else { continue };
        if th == 0 {
            continue;
        }
        // só a parte visível: a borda invisível aparecia como uma linha clara acompanhando a janela
        let r = at(m, k);
        let p = DWM_THUMBNAIL_PROPERTIES {
            dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_VISIBLE | DWM_TNP_OPACITY | DWM_TNP_SOURCECLIENTAREAONLY,
            rcSource: m.src,
            rcDestination: RECT { left: r.left + m.src.left - o.left, top: r.top + m.src.top - o.top, right: r.left + m.src.right - o.left, bottom: r.top + m.src.bottom - o.top },
            fVisible: true.into(),
            opacity: 255,
            fSourceClientAreaOnly: false.into(),
        };
        unsafe {
            let _ = DwmUpdateThumbnailProperties(th, &p);
        }
    }
}
/// mostra a camada com a mesa e as janelas na posição k
fn show_overlay(k: f32) {
    let alheias = shell::alheias_no_topo(); // as "sempre por cima" de outros apps voltam por cima depois (issue #33)
    clear_thumbs();
    let st = s();
    let o = st.ov_rect;
    unsafe {
        let _ = SetWindowPos(st.ov, HWND_TOPMOST, o.left, o.top, o.right - o.left, o.bottom - o.top, SWP_NOACTIVATE);
        // a mesa: as janelas da área de trabalho, de baixo para cima
        let mut desk = Vec::new();
        let mut h = GetTopWindow(None).unwrap_or_default();
        while !h.0.is_null() {
            if mesa::is_desk_class(&shell::class_name(h)) && IsWindowVisible(h).as_bool() {
                desk.push(h);
            }
            h = GetWindow(h, GW_HWNDNEXT).unwrap_or_default();
        }
        desk.reverse();
        for d in desk {
            let Ok(th) = DwmRegisterThumbnail(st.ov, d) else { continue };
            let mut wr = RECT::default();
            let _ = GetWindowRect(d, &mut wr);
            let p = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY, rcDestination: RECT { left: wr.left - o.left, top: wr.top - o.top, right: wr.right - o.left, bottom: wr.bottom - o.top }, fVisible: true.into(), opacity: 255, ..Default::default() };
            let _ = DwmUpdateThumbnailProperties(th, &p);
            st.desk_thumbs.push(th as isize);
        }
        // as janelas, de baixo para cima (moved está de cima para baixo)
        st.win_thumbs = vec![0; st.moved.len()];
        for i in (0..st.moved.len()).rev() {
            if let Ok(th) = DwmRegisterThumbnail(st.ov, HWND(st.moved[i].h as *mut _)) {
                st.win_thumbs[i] = th as isize;
            }
        }
        place_thumbs(k);
        let _ = ShowWindow(st.ov, SW_SHOWNOACTIVATE);
        dock::raise(); // o Dock e a barra de menus continuam por cima, como no Mac
        let mb = menubar::hwnd();
        if !mb.0.is_null() {
            let _ = SetWindowPos(mb, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
        let _ = DwmFlush(); // a camada aparece antes das janelas de verdade se mexerem
    }
    shell::devolve_alheias(&alheias);
}
fn hide_overlay() {
    unsafe {
        let _ = ShowWindow(s().ov, SW_HIDE);
    }
    clear_thumbs();
}
/// as janelas de verdade: uma por vez e sem esperar (uma travada não segura as outras)
fn move_real(k: f32) {
    for m in s().moved.iter_mut() {
        let h = HWND(m.h as *mut _);
        unsafe {
            if !IsWindow(h).as_bool() {
                continue;
            }
            let r = at(m, k);
            if IsIconic(h).as_bool() {
                // minimizada com as janelas na borda: muda o lugar de restaurar, a partir da borda
                let mut wp = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                if m.at_edge && k < 0.5 && GetWindowPlacement(h, &mut wp).is_ok() {
                    m.at_edge = false;
                    let dx = r.left - m.to.left;
                    wp.rcNormalPosition.left += dx;
                    wp.rcNormalPosition.right += dx;
                    wp.flags = WINDOWPLACEMENT_FLAGS(0);
                    wp.showCmd = SW_SHOWMINNOACTIVE.0 as u32;
                    let _ = SetWindowPlacement(h, &wp);
                }
                continue;
            }
            let ok = SetWindowPos(h, None, r.left, r.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS).is_ok();
            if ok {
                m.at_edge = k > 0.5;
            } else if !m.failed {
                m.failed = true;
                log!("revelar: o Windows não deixou mover \"{}\"", shell::window_text(h));
            }
        }
    }
}
fn progress() -> f32 {
    anim::spring(((anim::now() - s().t0) / 1000.0) as f32, RESPONSE, DAMPING).min(1.0)
}
fn step() {
    let st = s();
    let t = ((anim::now() - st.t0) / 1000.0) as f32;
    if matches!(st.phase, Phase::Out | Phase::Back) {
        let sp = progress();
        let k = if st.phase == Phase::Out { lerp(st.from_k, 1.0, sp) } else { lerp(st.from_k, 0.0, sp) };
        place_thumbs(k);
        if t >= st.dur {
            if st.phase == Phase::Out {
                move_real(1.0); // atrás da camada: ninguém vê o pulo
            }
            st.phase = if st.phase == Phase::Out { Phase::SettleOut } else { Phase::SettleBack };
            st.t0 = anim::now();
        }
        return;
    }
    if matches!(st.phase, Phase::SettleOut | Phase::SettleBack) && anim::now() - st.t0 > 70.0 {
        // as janelas já redesenharam no lugar novo
        let back = st.phase == Phase::SettleBack;
        hide_overlay();
        st.phase = Phase::Idle;
        ui::frame_clock(st.wnd, WM_RV_FRAME, false);
        if back {
            st.revealed = false;
            if let Some(f) = st.moved.first() {
                let h = HWND(f.h as *mut _);
                if unsafe { IsWindow(h).as_bool() } {
                    shell::libera_frente(); // a que estava na frente volta a ter o foco
                    unsafe {
                        let _ = SetForegroundWindow(h);
                    }
                }
            }
            st.moved.clear();
        }
    }
}
fn reveal() {
    let st = s();
    unsafe {
        let mut c = POINT::default();
        let _ = GetCursorPos(&mut c);
        let mon = MonitorFromPoint(c, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(mon, &mut mi);
        st.ov_rect = mi.rcMonitor;
        let mb = menubar::hwnd();
        let dpi = GetDpiForWindow(if mb.0.is_null() { GetDesktopWindow() } else { mb });
        let peek = PEEK * if dpi == 0 { 96 } else { dpi as i32 } / 96;
        let vdm: Option<IVirtualDesktopManager> = if mesa::standalone() { None } else { CoCreateInstance(&VirtualDesktopManager, None, CLSCTX_ALL).ok() };
        st.moved.clear();
        let mid = (mi.rcWork.left + mi.rcWork.right) / 2;
        let mut h = GetTopWindow(None).unwrap_or_default();
        while !h.0.is_null() {
            if wanted(h, vdm.as_ref()) && MonitorFromWindow(h, MONITOR_DEFAULTTONULL) == mon {
                let mut m = Moved { h: h.0 as isize, ..Default::default() };
                let _ = GetWindowRect(h, &mut m.from);
                let mut vis = m.from;
                let _ = DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut vis as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32);
                if IsZoomed(h).as_bool() {
                    let v = vis;
                    let _ = IntersectRect(&mut vis, &v, &mi.rcMonitor); // maximizada: só o que está na tela
                }
                m.src = RECT { left: vis.left - m.from.left, top: vis.top - m.from.top, right: vis.right - m.from.left, bottom: vis.bottom - m.from.top };
                let (left, w_, cx) = (vis.left - m.from.left, vis.right - vis.left, (vis.left + vis.right) / 2);
                // para a borda mais perto, deixando uma faixa (as maximizadas também, como no Mac)
                let nx = if cx < mid { mi.rcWork.left - w_ + peek } else { mi.rcWork.right - peek };
                let dx = nx - left - m.from.left;
                m.to = RECT { left: m.from.left + dx, top: m.from.top, right: m.from.right + dx, bottom: m.from.bottom };
                st.moved.push(m);
            }
            h = GetWindow(h, GW_HWNDNEXT).unwrap_or_default();
        }
    }
    if st.moved.is_empty() {
        return;
    }
    st.revealed = true;
    st.from_k = 0.0;
    show_overlay(0.0);
    st.phase = Phase::Out;
    st.t0 = anim::now();
    st.anim_at = unsafe { GetTickCount() };
    ui::frame_clock(st.wnd, WM_RV_FRAME, true);
    unsafe { SetTimer(st.wnd, 9, 500, None) }; // trava de segurança
    log!("revelar: {} janelas para as bordas", st.moved.len());
}
fn restore() {
    let st = s();
    if !st.revealed || matches!(st.phase, Phase::Back | Phase::SettleBack) {
        return;
    }
    let mut k = 1.0;
    if st.phase == Phase::Out {
        k = lerp(st.from_k, 1.0, progress()); // ainda saindo: volta de onde está
    } else if st.phase == Phase::Idle {
        show_overlay(1.0); // a camada aparece com elas na borda e as de verdade voltam escondidas
    }
    move_real(0.0);
    st.from_k = k;
    st.phase = Phase::Back;
    st.t0 = anim::now();
    st.anim_at = unsafe { GetTickCount() };
    ui::frame_clock(st.wnd, WM_RV_FRAME, true);
    unsafe { SetTimer(st.wnd, 9, 500, None) };
}
unsafe extern "system" fn overlay_proc(h: HWND, m: u32, w_: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_MOUSEACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    DefWindowProcW(h, m, w_, l)
}
unsafe extern "system" fn proc_(h: HWND, m: u32, w_: WPARAM, l: LPARAM) -> LRESULT {
    let st = s();
    match m {
        WM_RV_CLICK => {
            let pt = POINT { x: get_x_lparam(l), y: get_y_lparam(l) };
            if missioncontrol::is_open() {
                return LRESULT(0);
            }
            // em cima do Dock (o vidro dele): o clique passa pelos vãos entre os ícones (Reddit, 20/11/2026)
            if let Some(mut r) = dock::vidro() {
                let f = dock::fundo();
                let d = GetDpiForWindow(if f.0.is_null() { GetDesktopWindow() } else { f });
                let e = 12 * if d == 0 { 96 } else { d as i32 } / 96;
                r = RECT { left: r.left - e, top: r.top - e, right: r.right + e, bottom: r.bottom + e };
                if PtInRect(&r, pt).as_bool() {
                    return LRESULT(0);
                }
            }
            // "Clicar no papel de parede para mostrar a mesa" vem em "Só no Organizador Visual" (macOS 15/26); ao lado do
            // Dock (a faixa da borda dele) o clique sempre mostra a mesa
            if !st.revealed {
                let modo = shell::setting("clique_mostra_mesa", "palco");
                let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                let _ = GetMonitorInfoW(MonitorFromPoint(pt, MONITOR_DEFAULTTOPRIMARY), &mut mi);
                let mb = menubar::hwnd();
                let dpi = GetDpiForWindow(if mb.0.is_null() { GetDesktopWindow() } else { mb });
                let faixa = 100 * if dpi == 0 { 96 } else { dpi as i32 } / 96;
                let beside = match dock::posicao() {
                    1 => pt.x < mi.rcMonitor.left + faixa,
                    2 => pt.x >= mi.rcMonitor.right - faixa,
                    _ => pt.y >= mi.rcMonitor.bottom - faixa,
                };
                if modo == "0" || (modo == "palco" && shell::setting("organizador", "0") != "1" && !beside) {
                    return LRESULT(0);
                }
            }
            if !empty_spot(pt) {
                return LRESULT(0); // clicou num ícone: só seleciona, como no Mac
            }
            if st.revealed {
                restore();
            } else {
                reveal();
            }
            return LRESULT(0);
        }
        WM_RV_FRAME => {
            ui::frame_ack(h, WM_RV_FRAME);
            step();
            return LRESULT(0);
        }
        WM_TIMER if w_.0 == 9 => {
            // trava de segurança: a camada engole os cliques; se os quadros pararem, termina à força
            if st.phase == Phase::Idle {
                let _ = KillTimer(h, 9);
            } else if GetTickCount().wrapping_sub(st.anim_at) > 2500 {
                log!("revelar: animação parada há 2,5 s: terminando à força");
                if st.phase == Phase::Out {
                    move_real(1.0);
                    st.phase = Phase::SettleOut;
                } else if st.phase == Phase::Back {
                    st.phase = Phase::SettleBack;
                }
                st.t0 = anim::now() - 1000.0;
                step();
                if st.phase != Phase::Idle {
                    hide_overlay();
                    st.phase = Phase::Idle;
                    ui::frame_clock(st.wnd, WM_RV_FRAME, false);
                }
                let _ = KillTimer(h, 9);
            }
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(h, m, w_, l)
}
fn hook_thread() {
    shell::thread_de_gancho();
    unsafe {
        HOOK_THREAD.store(GetCurrentThreadId(), Ordering::Relaxed);
        let hi = comum::windows::Win32::System::LibraryLoader::GetModuleHandleW(None).map(|m| HINSTANCE(m.0)).unwrap_or_default();
        let hk = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), hi, 0).unwrap_or_default();
        HOOK.store(hk.0 as isize, Ordering::Relaxed);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
        if !hk.is_invalid() {
            let _ = UnhookWindowsHookEx(hk);
        }
        HOOK.store(0, Ordering::Relaxed);
    }
}
pub fn start() {
    let st = s();
    if shell::foto() || !st.wnd.0.is_null() || shell::setting("clique_mostra_mesa", "palco") == "0" {
        return; // já ligado, ou "Nunca": nem o gancho do mouse
    }
    unsafe {
        let hi = shell::inst();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: hi, lpszClassName: w!("ShellRevelar"), ..Default::default() });
        st.wnd = CreateWindowExW(WS_EX_TOOLWINDOW, w!("ShellRevelar"), w!(""), WS_POPUP, 0, 0, 0, 0, HWND_MESSAGE, None, hi, None).unwrap_or_default();
        WND.store(st.wnd.0 as isize, Ordering::Relaxed);
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(overlay_proc), hInstance: hi, lpszClassName: w!("ShellRevelarCamada"), ..Default::default() });
        st.ov = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT, w!("ShellRevelarCamada"), w!(""), WS_POPUP, 0, 0, 1, 1, None, None, hi, None).unwrap_or_default();
        apps::ours().push(st.ov);
        st.dur = anim::spring_duration(RESPONSE, DAMPING).min(0.6);
        st.uia = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok();
    }
    std::thread::spawn(|| {
        WORKER.store(unsafe { GetCurrentThreadId() }, Ordering::Relaxed);
        worker();
    });
    std::thread::spawn(hook_thread);
}
/// modo jogo: sem o gancho global do mouse enquanto o jogo roda; volta numa thread nova quando o jogo fecha
pub fn pausar(p: bool) {
    if s().wnd.0.is_null() {
        return; // "clique mostra a mesa" desligado: não há gancho
    }
    if p {
        let t = HOOK_THREAD.swap(0, Ordering::Relaxed);
        if t != 0 {
            unsafe {
                let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    } else if HOOK_THREAD.load(Ordering::Relaxed) == 0 {
        std::thread::spawn(hook_thread);
    }
}
/// outra janela veio para a frente (clicou na faixa de uma janela, Alt+Tab, Dock): todas voltam
pub fn foreground(h: HWND) {
    let st = s();
    if !st.revealed || h.0.is_null() || apps::is_shell_window(h) || is_desktop_window(h) {
        return;
    }
    if matches!(st.phase, Phase::Out | Phase::SettleOut) || unsafe { GetTickCount() }.wrapping_sub(st.anim_at) < 900 {
        return; // o foco pulando enquanto as janelas saem não conta
    }
    restore();
}
/// as maximizadas não são mais minimizadas neste porte (vão para a borda, como no Mac): nenhuma é "nossa"
pub fn owns(_h: HWND) -> bool {
    false
}
pub fn stop() {
    let st = s();
    if !st.ov.0.is_null() {
        hide_overlay();
    }
    if st.revealed {
        // devolve as janelas na hora
        for m in &st.moved {
            let h = HWND(m.h as *mut _);
            unsafe {
                if IsWindow(h).as_bool() {
                    let _ = SetWindowPos(h, None, m.from.left, m.from.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
        }
        st.moved.clear();
        st.revealed = false;
    }
    let t = HOOK_THREAD.load(Ordering::Relaxed);
    if t != 0 {
        unsafe {
            let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
    st.uia = None;
}
