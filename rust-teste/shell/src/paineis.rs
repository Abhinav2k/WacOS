//! Painel de Cores e Painel de Fontes do Mac no lugar das janelas "Cor" (ChooseColor) e "Fonte" (ChooseFont) do
//! Windows, por fora, como a Executar (executar.rs). `cores_mac=1` e `fontes_mac=1` ligam; desligados por padrão;
//! de fora no Leopard. As duas são diálogos clássicos com controles de id fixo (sem depender do idioma):
//!  - Cor: campos Matiz/Sat./Lum./Vermelho/Verde/Azul (703..708) e "Definir cores personalizadas >>" (719);
//!  - Fonte: listas Fonte (1136), Estilo (1137) e Tamanho (1138).
//! A janela do Windows sai da tela ao aparecer; os valores dela são lidos numa thread (WM_GETTEXT com prazo: o Windows
//! passa essa mensagem entre processos) e o painel do Mac abre com eles. No OK, outra thread escreve neles (WM_SETTEXT;
//! na Fonte, as letras no campo de cada lista, que acha o item sozinha) e aperta OK nela. Cancelar/Esc aperta Cancelar.
//! Se ela não fechar em 2,5 s (outra pergunta dela, programa ocupado), volta para a tela. O programa recebe a resposta
//! pelo caminho de sempre. Porte de a35bd0b (branch nativo, testado na VM).
#![allow(dead_code)]

use comum::windows::core::*;
use comum::windows::Win32::Foundation::*;
use comum::windows::Win32::Graphics::Direct2D::*;
use comum::windows::Win32::Graphics::DirectWrite::*;
use comum::windows::Win32::Graphics::Dwm::*;
use comum::windows::Win32::Graphics::Gdi::*;
use comum::windows::Win32::UI::Input::KeyboardAndMouse::*;
use comum::windows::Win32::UI::WindowsAndMessaging::*;
use comum::*;

use crate::{alertas, anim, apps, backdrop, liquid, log, shell, ui};

const WM_PN_ABRIR: u32 = WM_APP + 90;
const WM_PN_FRAME: u32 = WM_APP + 91;
const RODA: usize = 180;
const LINHA: f32 = 20.0;
const TAMANHOS: [i32; 18] = [8, 9, 10, 11, 12, 13, 14, 16, 18, 20, 24, 28, 32, 36, 48, 64, 72, 96];
const AMOSTRAS: [u32; 12] = [0xFF3B30, 0xFF9500, 0xFFCC00, 0x34C759, 0x00C7BE, 0x30B0C7, 0x007AFF, 0x5856D6, 0xAF52DE, 0xFF2D55, 0xA2845E, 0x000000];
const ID_COR: [i32; 3] = [706, 707, 708];
const ID_DEFINIR: i32 = 719;
const ID_FAMILIA: i32 = 1136;
const ID_ESTILO: i32 = 1137;
const ID_TAMANHO: i32 = 1138;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Modo {
    #[default]
    Nada,
    Cor,
    Fonte,
}
/// o que a thread leu da janela do Windows
struct Lido {
    dlg: isize,
    onde: RECT,
    modo: Modo,
    rgb: [i32; 3],
    familias: Vec<String>,
    familia: String,
    estilo: String,
    tamanho: String,
}
#[derive(Default)]
struct S {
    wnd: HWND,
    back: HWND,
    shadow: HWND,
    glass: bool,
    s: ui::GpuSurface,
    modo: Modo,
    dlg: HWND,
    onde: RECT,
    open_at: f64,
    hover: i32,
    press: i32,
    /// 1 = roda, 2 = brilho
    arrasto: i32,
    // cor
    h: f32,
    sat: f32,
    v: f32,
    v_roda: f32,
    px_roda: Vec<u8>,
    r_roda: RectF,
    r_brilho: RectF,
    r_amostras: [RectF; 12],
    // fonte
    familias: Vec<String>,
    estilos: Vec<String>,
    familia: String,
    estilo: String,
    tamanho: String,
    rol_fam: i32,
    rol_est: i32,
    rol_tam: i32,
    r_fam: RectF,
    r_est: RectF,
    r_tam: RectF,
    /// 0 = Cancelar, 1 = OK
    btn: [RectF; 2],
    foto: bool,
}
static SS: Global<Option<S>> = Global::new(None);
fn g() -> &'static mut S {
    SS.get().get_or_insert_with(|| S { hover: -1, press: -1, v: 1.0, v_roda: -1.0, tamanho: "12".into(), ..Default::default() })
}
fn ligado(m: Modo) -> bool {
    if liquid::leopard() {
        return false;
    }
    match m {
        Modo::Cor => shell::setting("cores_mac", "0") == "1",
        Modo::Fonte => shell::setting("fontes_mac", "0") == "1",
        Modo::Nada => false,
    }
}
pub fn algum_ligado() -> bool {
    ligado(Modo::Cor) || ligado(Modo::Fonte)
}
fn tahoe() -> bool {
    liquid::on() && !liquid::golden()
}
fn golden() -> bool {
    liquid::golden()
}
fn sc() -> f32 {
    if g().foto {
        ui::foto_scale()
    } else {
        ui::scale(g().wnd)
    }
}
fn raio() -> f32 {
    if golden() {
        16.0
    } else if tahoe() {
        26.0
    } else {
        12.0
    }
}
fn largura() -> f32 {
    if g().modo == Modo::Cor {
        300.0
    } else {
        560.0
    }
}
fn altura() -> f32 {
    if g().modo == Modo::Cor {
        376.0
    } else {
        364.0
    }
}

// ---------------------------------------------------------------- cores (testadas)

pub fn para_rgb(h: f32, s: f32, v: f32) -> (i32, i32, i32) {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g_, b) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    (((r + m) * 255.0).round() as i32, ((g_ + m) * 255.0).round() as i32, ((b + m) * 255.0).round() as i32)
}
pub fn de_rgb(r: i32, g_: i32, b: i32) -> (f32, f32, f32) {
    let (r, g_, b) = (r as f32 / 255.0, g_ as f32 / 255.0, b as f32 / 255.0);
    let mx = r.max(g_).max(b);
    let mn = r.min(g_).min(b);
    let d = mx - mn;
    let v = mx;
    let s = if mx > 0.0 { d / mx } else { 0.0 };
    let mut h = 0.0;
    if d > 0.0 {
        h = if mx == r {
            60.0 * (((g_ - b) / d) % 6.0)
        } else if mx == g_ {
            60.0 * ((b - r) / d + 2.0)
        } else {
            60.0 * ((r - g_) / d + 4.0)
        };
        if h < 0.0 {
            h += 360.0;
        }
    }
    (h, s, v)
}
fn refaz_roda() {
    let st = g();
    if (st.v_roda - st.v).abs() < 0.002 && !st.px_roda.is_empty() {
        return;
    }
    st.v_roda = st.v;
    st.px_roda = vec![0u8; RODA * RODA * 4];
    let c = RODA as f32 / 2.0;
    for y in 0..RODA {
        for x in 0..RODA {
            let (dx, dy) = (x as f32 + 0.5 - c, y as f32 + 0.5 - c);
            let d = (dx * dx + dy * dy).sqrt() / c;
            if d > 1.0 {
                continue;
            }
            let a = ((1.0 - d) * c).min(1.0); // borda suave
            let mut h = (-dy).atan2(dx).to_degrees();
            if h < 0.0 {
                h += 360.0;
            }
            let (r, g_, b) = para_rgb(h, d, st.v);
            let p = &mut st.px_roda[(y * RODA + x) * 4..(y * RODA + x) * 4 + 4];
            p[0] = (b as f32 * a) as u8;
            p[1] = (g_ as f32 * a) as u8;
            p[2] = (r as f32 * a) as u8;
            p[3] = (255.0 * a) as u8;
        }
    }
}

// ---------------------------------------------------------------- fontes do sistema (DirectWrite)

fn nome_local(n: &IDWriteLocalizedStrings, loc: &[u16]) -> String {
    unsafe {
        let (mut idx, mut existe) = (0u32, BOOL(0));
        let _ = n.FindLocaleName(PCWSTR(loc.as_ptr()), &mut idx, &mut existe);
        if !existe.as_bool() {
            let en = wz("en-us");
            let _ = n.FindLocaleName(pc(&en), &mut idx, &mut existe);
        }
        if !existe.as_bool() {
            idx = 0;
        }
        let len = n.GetStringLength(idx).unwrap_or(0);
        let mut b = vec![0u16; len as usize + 1];
        let _ = n.GetString(idx, &mut b);
        from_w(&b)
    }
}
/// as famílias do sistema, em ordem (como a janela Fonte do Windows 11: "Arial Black" é o estilo Black de "Arial")
fn familias(dw: &IDWriteFactory) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    unsafe {
        let mut col = None;
        if dw.GetSystemFontCollection(&mut col, false).is_err() {
            return v;
        }
        let Some(col) = col else { return v };
        let mut loc = vec![0u16; 85];
        comum::windows::Win32::Globalization::GetUserDefaultLocaleName(&mut loc);
        for i in 0..col.GetFontFamilyCount() {
            let Ok(f) = col.GetFontFamily(i) else { continue };
            let Ok(n) = f.GetFamilyNames() else { continue };
            let s = nome_local(&n, &loc);
            if !s.is_empty() && !s.starts_with('@') {
                v.push(s);
            }
        }
    }
    v.sort_by_key(|a| a.to_lowercase());
    v.dedup();
    v
}
/// os estilos de uma família (Regular, Italic, Bold, Black...), na ordem de peso
fn estilos_de(familia: &str) -> Vec<String> {
    let mut v: Vec<(i32, String)> = Vec::new();
    unsafe {
        let mut col = None;
        if ui::dw().GetSystemFontCollection(&mut col, false).is_err() {
            return Vec::new();
        }
        let Some(col) = col else { return Vec::new() };
        let (mut idx, mut existe) = (0u32, BOOL(0));
        let fw = wz(familia);
        let _ = col.FindFamilyName(pc(&fw), &mut idx, &mut existe);
        if !existe.as_bool() {
            return Vec::new();
        }
        let Ok(f) = col.GetFontFamily(idx) else { return Vec::new() };
        let en = wz("en-us");
        for i in 0..f.GetFontCount() {
            let Ok(fo) = f.GetFont(i) else { continue };
            if fo.GetSimulations() != DWRITE_FONT_SIMULATIONS_NONE {
                continue;
            }
            let Ok(n) = fo.GetFaceNames() else { continue };
            let nome = nome_local(&n, &en);
            if !nome.is_empty() && !v.iter().any(|x| x.1 == nome) {
                v.push((fo.GetWeight().0 * 2 + (fo.GetStyle() != DWRITE_FONT_STYLE_NORMAL) as i32, nome));
            }
        }
    }
    v.sort();
    v.into_iter().map(|x| x.1).collect()
}

// ---------------------------------------------------------------- a janela do Windows

/// o texto de um controle de outro processo (WM_GETTEXT com prazo; só fora da thread da interface)
fn texto(h: HWND) -> String {
    unsafe {
        let mut n = 0usize;
        if h.0.is_null() || SendMessageTimeoutW(h, WM_GETTEXTLENGTH, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 300, Some(&mut n)).0 == 0 || n == 0 || n > 1024 {
            return String::new();
        }
        let mut b = vec![0u16; n + 1];
        let mut lidos = 0usize;
        if SendMessageTimeoutW(h, WM_GETTEXT, WPARAM(n + 1), LPARAM(b.as_mut_ptr() as isize), SMTO_ABORTIFHUNG, 300, Some(&mut lidos)).0 == 0 {
            return String::new();
        }
        b.truncate(lidos.min(n));
        String::from_utf16_lossy(&b)
    }
}
fn item(dlg: HWND, id: i32) -> HWND {
    unsafe { GetDlgItem(dlg, id).unwrap_or_default() }
}
fn e(dlg: HWND, id: i32, classe: &str) -> bool {
    let c = item(dlg, id);
    !c.0.is_null() && shell::class_name(c).eq_ignore_ascii_case(classe)
}
/// a janela do Windows é a Cor ou a Fonte? (pelos ids, sem depender do idioma)
pub fn qual(h: HWND) -> Modo {
    if shell::class_name(h) != "#32770" || !e(h, IDOK.0, "Button") || !e(h, IDCANCEL.0, "Button") {
        return Modo::Nada;
    }
    if (703..=708).all(|id| e(h, id, "Edit")) && e(h, ID_DEFINIR, "Button") {
        return Modo::Cor;
    }
    if [ID_FAMILIA, ID_ESTILO, ID_TAMANHO].iter().all(|&id| e(h, id, "ComboBox")) {
        return Modo::Fonte;
    }
    Modo::Nada
}
/// chamado pelo gancho da Executar (fora do evento): a original sai da tela e uma thread lê os valores dela
pub fn take(dlg: HWND) -> bool {
    let m = qual(dlg);
    if !ligado(m) {
        return false;
    }
    if !g().dlg.0.is_null() && unsafe { IsWindow(g().dlg).as_bool() } {
        return true; // já há um painel aberto: fica a do Windows (nem mexe)
    }
    let mut onde = RECT::default();
    unsafe {
        let _ = GetWindowRect(dlg, &mut onde);
        if SetWindowPos(dlg, None, -32000, -32000, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS).is_err() {
            return true; // elevado
        }
    }
    let (h, wnd) = (dlg.0 as isize, g().wnd.0 as isize);
    std::thread::spawn(move || {
        let dlg = HWND(h as *mut _);
        let mut l = Lido { dlg: h, onde, modo: m, rgb: [0; 3], familias: Vec::new(), familia: String::new(), estilo: String::new(), tamanho: String::new() };
        if m == Modo::Cor {
            for k in 0..3 {
                l.rgb[k] = texto(item(dlg, ID_COR[k])).trim().parse::<i32>().unwrap_or(0).clamp(0, 255);
            }
        } else {
            if let Ok(dw) = unsafe { DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) } {
                l.familias = familias(&dw);
            }
            l.familia = texto(item(dlg, ID_FAMILIA));
            l.estilo = texto(item(dlg, ID_ESTILO));
            l.tamanho = texto(item(dlg, ID_TAMANHO));
        }
        let b = Box::into_raw(Box::new(l));
        unsafe {
            if PostMessageW(HWND(wnd as *mut _), WM_PN_ABRIR, WPARAM(0), LPARAM(b as isize)).is_err() {
                drop(Box::from_raw(b));
                let _ = SetWindowPos(dlg, HWND_TOP, onde.left, onde.top, 0, 0, SWP_NOSIZE | SWP_ASYNCWINDOWPOS);
            }
        }
    });
    true
}
fn abrir(l: Box<Lido>) {
    let st = g();
    let dlg = HWND(l.dlg as *mut _);
    if !unsafe { IsWindow(dlg).as_bool() } {
        return;
    }
    st.dlg = dlg;
    st.onde = l.onde;
    st.modo = l.modo;
    st.hover = -1;
    st.press = -1;
    st.arrasto = 0;
    if l.modo == Modo::Cor {
        let (h, s, v) = de_rgb(l.rgb[0], l.rgb[1], l.rgb[2]);
        (st.h, st.sat, st.v) = (h, s, v);
        st.v_roda = -1.0;
    } else {
        st.familias = l.familias;
        st.familia = l.familia;
        st.estilos = estilos_de(&st.familia);
        st.estilo = if l.estilo.is_empty() { st.estilos.first().cloned().unwrap_or_default() } else { l.estilo };
        st.tamanho = if l.tamanho.is_empty() { "12".into() } else { l.tamanho };
        mostra_escolhidos();
    }
    unsafe {
        // no meio da dona, logo abaixo do topo dela (como uma folha do Mac); sem dona, no monitor da original
        let dona = GetWindow(dlg, GW_OWNER).unwrap_or_default();
        let mut base = RECT::default();
        if dona.0.is_null() || GetWindowRect(dona, &mut base).is_err() || base.right - base.left < 200 || base.left <= -30000 {
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromRect(&st.onde, MONITOR_DEFAULTTONEAREST), &mut mi);
            base = mi.rcWork;
        }
        let k = ui::scale_mon(MonitorFromRect(&base, MONITOR_DEFAULTTONEAREST));
        let (w, h) = ((largura() * k).round() as i32, (altura() * k).round() as i32);
        let (x, y) = ((base.left + base.right - w) / 2, base.top + (60.0 * k) as i32);
        let _ = SetWindowPos(st.wnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE);
        let _ = SetWindowPos(st.back, st.wnd, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        alertas::sombra(&mut st.shadow, st.back, x, y, w, h, k, raio());
        st.open_at = anim::now();
        paint();
        let _ = ShowWindow(st.wnd, SW_SHOW);
        ui::frame_clock(st.wnd, WM_PN_FRAME, true);
        shell::traz_pra_frente(st.wnd);
    }
    log!("{}: painel do Mac", if l.modo == Modo::Cor { "cores" } else { "fontes" });
}
/// rola as listas da Fonte até o escolhido (com folga de três linhas acima)
fn mostra_escolhidos() {
    let st = g();
    let rol = |i: Option<usize>| i.map(|i| if i > 6 { i as i32 - 3 } else { 0 }).unwrap_or(0);
    st.rol_fam = rol(st.familias.iter().position(|f| f.eq_ignore_ascii_case(&st.familia)));
    st.rol_est = rol(st.estilos.iter().position(|e| e.eq_ignore_ascii_case(&st.estilo)));
    st.rol_tam = rol(TAMANHOS.iter().position(|t| t.to_string() == st.tamanho.trim()));
}
fn esconde() {
    let st = g();
    unsafe {
        if !st.shadow.0.is_null() {
            let _ = ShowWindow(st.shadow, SW_HIDE);
        }
        let _ = ShowWindow(st.wnd, SW_HIDE);
        let _ = ShowWindow(st.back, SW_HIDE);
    }
    ui::frame_clock(st.wnd, WM_PN_FRAME, false);
    st.dlg = HWND::default();
    st.modo = Modo::Nada;
    st.arrasto = 0;
}
/// digita o texto no campo da lista `id` da janela Fonte (ela acha e seleciona o item sozinha)
fn escrever(dlg: HWND, id: i32, t: &str) {
    let combo = item(dlg, id);
    let campo = unsafe { FindWindowExW(combo, None, w!("Edit"), PCWSTR::null()).unwrap_or_default() };
    if campo.0.is_null() {
        return;
    }
    unsafe {
        let mut r = 0usize;
        let vazio = [0u16];
        let _ = SendMessageTimeoutW(campo, WM_SETTEXT, WPARAM(0), LPARAM(vazio.as_ptr() as isize), SMTO_ABORTIFHUNG, 500, Some(&mut r));
        for c in t.encode_utf16() {
            let _ = SendMessageTimeoutW(campo, WM_CHAR, WPARAM(c as usize), LPARAM(1), SMTO_ABORTIFHUNG, 500, Some(&mut r));
        }
    }
}
/// responde na original, numa thread (ela pode estar ocupada); se não fechar em 2,5 s, volta para a tela
fn fechar(ok: bool) {
    let st = g();
    if st.dlg.0.is_null() {
        return;
    }
    let (dlg, onde, modo) = (st.dlg.0 as isize, st.onde, st.modo);
    let rgb = para_rgb(st.h, st.sat, st.v);
    let (fam, est, tam) = (st.familia.clone(), st.estilo.clone(), st.tamanho.clone());
    esconde();
    std::thread::spawn(move || unsafe {
        let dlg = HWND(dlg as *mut _);
        let mut r = 0usize;
        if ok && modo == Modo::Cor {
            if !IsWindowVisible(item(dlg, ID_COR[0])).as_bool() {
                // a parte das cores personalizadas (onde ficam os campos) estava fechada
                let _ = SendMessageTimeoutW(dlg, WM_COMMAND, WPARAM(ID_DEFINIR as usize), LPARAM(item(dlg, ID_DEFINIR).0 as isize), SMTO_ABORTIFHUNG, 500, Some(&mut r));
            }
            for (k, v) in [rgb.0, rgb.1, rgb.2].iter().enumerate() {
                let t = wz(&v.to_string());
                let _ = SendMessageTimeoutW(item(dlg, ID_COR[k]), WM_SETTEXT, WPARAM(0), LPARAM(t.as_ptr() as isize), SMTO_ABORTIFHUNG, 500, Some(&mut r));
            }
            log!("cores: RGB({}, {}, {}) pelo painel do Mac", rgb.0, rgb.1, rgb.2);
        } else if ok && modo == Modo::Fonte {
            // em sequência, com pausas: a janela Fonte refaz a lista de estilos quando a família muda (e desfazia o
            // estilo escrito logo depois); o OK só depois de ela ter lido tudo
            escrever(dlg, ID_FAMILIA, &fam);
            std::thread::sleep(std::time::Duration::from_millis(350));
            if !est.is_empty() {
                escrever(dlg, ID_ESTILO, &est);
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
            escrever(dlg, ID_TAMANHO, &tam);
            std::thread::sleep(std::time::Duration::from_millis(250));
            log!("fontes: {fam}, {est}, {tam} pelo painel do Mac");
        }
        let id = if ok { IDOK.0 } else { IDCANCEL.0 };
        let _ = PostMessageW(dlg, WM_COMMAND, WPARAM(id as usize), LPARAM(item(dlg, id).0 as isize));
        std::thread::sleep(std::time::Duration::from_millis(2500));
        if IsWindow(dlg).as_bool() && IsWindowVisible(dlg).as_bool() {
            let _ = SetWindowPos(dlg, HWND_TOP, onde.left, onde.top, 0, 0, SWP_NOSIZE | SWP_ASYNCWINDOWPOS);
            log!("paineis: a janela do Windows não fechou; voltou para a tela");
        }
    });
}

// ---------------------------------------------------------------- desenho

fn fmt(size: f32, wt: DWRITE_FONT_WEIGHT, a: DWRITE_TEXT_ALIGNMENT) -> IDWriteTextFormat {
    let tf = ui::format(size, wt, false, a);
    unsafe {
        let _ = tf.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        let _ = tf.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
    }
    tf
}
fn tinta() -> (Cor, f32) {
    let dark = ui::dark();
    // como os alertas (alertas::tint): o material do Mac apaga o que está atrás; Piece::piso segura esta opacidade
    // mesmo com a transparência no mínimo nos Ajustes
    if golden() {
        (if dark { col(0.15, 0.15, 0.16, 0.88) } else { col(0.97, 0.96, 0.95, 0.86) }, 30.0)
    } else if tahoe() {
        (if dark { col(0.15, 0.15, 0.16, 0.88) } else { col(0.97, 0.97, 0.98, 0.86) }, 30.0)
    } else {
        (if dark { col(0.17, 0.17, 0.18, 0.88) } else { col(0.95, 0.95, 0.96, 0.85) }, 30.0)
    }
}
unsafe fn txt(dc: &ID2D1DeviceContext, br: &ID2D1SolidColorBrush, t: &str, tf: &IDWriteTextFormat, r: RectF, c: Cor) {
    br.SetColor(&c);
    dc.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_ALIASED);
    dc.DrawText(&w(t), tf, &r, br, D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
    dc.PopAxisAlignedClip();
}
/// caixa clara das listas e da prévia
unsafe fn caixa(dc: &ID2D1DeviceContext, br: &ID2D1SolidColorBrush, r: RectF) {
    let dark = ui::dark();
    let rad = if tahoe() || golden() { 10.0 } else { 6.0 };
    br.SetColor(&if dark { col(1.0, 1.0, 1.0, 0.07) } else { col(1.0, 1.0, 1.0, 0.85) });
    dc.FillRoundedRectangle(&rr(r, rad, rad), br);
    br.SetColor(&if dark { col(1.0, 1.0, 1.0, 0.12) } else { col(0.0, 0.0, 0.0, 0.10) });
    dc.DrawRoundedRectangle(&rr(inflate(r, -0.5), rad - 0.5, rad - 0.5), br, 1.0, None);
}
unsafe fn botao(dc: &ID2D1DeviceContext, br: &ID2D1SolidColorBrush, i: usize, rotulo: &str) {
    let st = g();
    let dark = ui::dark();
    let r = st.btn[i];
    let padrao = i == 1;
    let (hv, down) = (st.hover == i as i32, st.press == i as i32 && st.hover == i as i32);
    let texto = if dark { col(1.0, 1.0, 1.0, 0.92) } else { col(0.0, 0.0, 0.0, 0.86) };
    let rad = if tahoe() || golden() { r.bottom - r.top } else { 14.0 } / 2.0;
    if padrao {
        let a = if tahoe() { col(0.0, 0.525, 1.0, 1.0) } else { ui::accent() };
        br.SetColor(&if down { col(a.r * 0.85, a.g * 0.85, a.b * 0.85, 1.0) } else { a });
    } else if tahoe() || golden() {
        let a = if dark { 0.13 + if down { 0.09 } else if hv { 0.04 } else { 0.0 } } else { 0.08 + if down { 0.08 } else if hv { 0.03 } else { 0.0 } };
        br.SetColor(&if dark { col(1.0, 1.0, 1.0, a) } else { col(0.0, 0.0, 0.0, a) });
    } else {
        if !dark {
            br.SetColor(&col(0.0, 0.0, 0.0, 0.12));
            dc.FillRoundedRectangle(&rr(rf(r.left, r.top + 0.5, r.right, r.bottom + 0.8), rad, rad), br);
        }
        br.SetColor(&if dark { col(1.0, 1.0, 1.0, if down { 0.30 } else { 0.20 }) } else if down { col(0.90, 0.90, 0.92, 1.0) } else { col(1.0, 1.0, 1.0, 1.0) });
    }
    dc.FillRoundedRectangle(&rr(r, rad, rad), br);
    txt(dc, br, rotulo, &fmt(13.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_CENTER), r, if padrao { col(1.0, 1.0, 1.0, 1.0) } else { texto });
}
unsafe fn desenha_cor(dc: &ID2D1DeviceContext, br: &ID2D1SolidColorBrush, wd: f32) {
    let st = g();
    let dark = ui::dark();
    refaz_roda();
    let rt: ID2D1RenderTarget = dc.cast().unwrap();
    st.r_roda = rf((wd - RODA as f32) / 2.0, 44.0, (wd + RODA as f32) / 2.0, 44.0 + RODA as f32);
    if let Some(b) = ui::bitmap(&rt, RODA as u32, RODA as u32, &st.px_roda) {
        dc.DrawBitmap(&b, Some(&st.r_roda), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
    }
    // o ponto da cor escolhida na roda
    let (cx, cy, rr_) = ((st.r_roda.left + st.r_roda.right) / 2.0, (st.r_roda.top + st.r_roda.bottom) / 2.0, RODA as f32 / 2.0);
    let ang = st.h.to_radians();
    let p = pt(cx + ang.cos() * st.sat * rr_, cy - ang.sin() * st.sat * rr_);
    br.SetColor(&col(1.0, 1.0, 1.0, 1.0));
    dc.DrawEllipse(&ell(p, 5.0, 5.0), br, 2.0, None);
    br.SetColor(&col(0.0, 0.0, 0.0, 0.5));
    dc.DrawEllipse(&ell(p, 6.5, 6.5), br, 1.0, None);
    // brilho
    st.r_brilho = rf(30.0, 236.0, wd - 30.0, 248.0);
    let (r1, g1, b1) = para_rgb(st.h, st.sat, 1.0);
    if let Some(lb) = linear(&rt, &[(0.0, col(0.0, 0.0, 0.0, 1.0)), (1.0, col(r1 as f32 / 255.0, g1 as f32 / 255.0, b1 as f32 / 255.0, 1.0))], pt(st.r_brilho.left, 0.0), pt(st.r_brilho.right, 0.0)) {
        dc.FillRoundedRectangle(&rr(st.r_brilho, 6.0, 6.0), &lb);
    }
    let kx = st.r_brilho.left + st.v * (st.r_brilho.right - st.r_brilho.left);
    let kc = pt(kx, (st.r_brilho.top + st.r_brilho.bottom) / 2.0);
    br.SetColor(&col(1.0, 1.0, 1.0, 1.0));
    dc.FillEllipse(&ell(kc, 8.0, 8.0), br);
    br.SetColor(&col(0.0, 0.0, 0.0, 0.3));
    dc.DrawEllipse(&ell(kc, 8.0, 8.0), br, 1.0, None);
    // amostras (como os lápis do Mac)
    let passo = (wd - 60.0) / 12.0;
    for k in 0..12 {
        let x = 30.0 + k as f32 * passo;
        st.r_amostras[k] = rf(x + 2.0, 262.0, x + passo - 2.0, 280.0);
        let c = AMOSTRAS[k];
        br.SetColor(&col(((c >> 16) & 255) as f32 / 255.0, ((c >> 8) & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, 1.0));
        dc.FillRoundedRectangle(&rr(st.r_amostras[k], 4.0, 4.0), br);
    }
    // a cor atual e o hex
    let (cr, cg, cb) = para_rgb(st.h, st.sat, st.v);
    let atual = rf(30.0, 292.0, 90.0, 316.0);
    br.SetColor(&col(cr as f32 / 255.0, cg as f32 / 255.0, cb as f32 / 255.0, 1.0));
    dc.FillRoundedRectangle(&rr(atual, 5.0, 5.0), br);
    br.SetColor(&if dark { col(1.0, 1.0, 1.0, 0.20) } else { col(0.0, 0.0, 0.0, 0.15) });
    dc.DrawRoundedRectangle(&rr(atual, 5.0, 5.0), br, 1.0, None);
    txt(dc, br, &format!("#{cr:02X}{cg:02X}{cb:02X}"), &fmt(13.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING), rf(100.0, 292.0, 220.0, 316.0), if dark { col(1.0, 1.0, 1.0, 0.6) } else { col(0.0, 0.0, 0.0, 0.55) });
}
fn peso_de(estilo: &str) -> (DWRITE_FONT_WEIGHT, DWRITE_FONT_STYLE) {
    let es = estilo.to_lowercase();
    let peso = if es.contains("black") || es.contains("heavy") {
        DWRITE_FONT_WEIGHT_BLACK
    } else if es.contains("semibold") {
        DWRITE_FONT_WEIGHT_SEMI_BOLD
    } else if es.contains("bold") {
        DWRITE_FONT_WEIGHT_BOLD
    } else if es.contains("light") {
        DWRITE_FONT_WEIGHT_LIGHT
    } else {
        DWRITE_FONT_WEIGHT_NORMAL
    };
    (peso, if es.contains("italic") || es.contains("oblique") { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL })
}
unsafe fn desenha_fonte(dc: &ID2D1DeviceContext, br: &ID2D1SolidColorBrush, wd: f32, ht: f32) {
    let st = g();
    let dark = ui::dark();
    let texto = if dark { col(1.0, 1.0, 1.0, 0.92) } else { col(0.0, 0.0, 0.0, 0.86) };
    let fraco = if dark { col(1.0, 1.0, 1.0, 0.55) } else { col(0.0, 0.0, 0.0, 0.50) };
    let acc = ui::accent();
    // prévia, como a faixa do Painel de Fontes do Mac
    let prev = rf(20.0, 42.0, wd - 20.0, 96.0);
    caixa(dc, br, prev);
    let tam = st.tamanho.trim().parse::<f32>().unwrap_or(12.0).clamp(6.0, 40.0);
    let (peso, estilo) = peso_de(&st.estilo);
    let fam = wz(&st.familia);
    if let Ok(fp) = ui::dw().CreateTextFormat(pc(&fam), None, peso, estilo, DWRITE_FONT_STRETCH_NORMAL, tam, w!("")) {
        let _ = fp.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
        let _ = fp.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
        let _ = fp.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
        if !st.familia.is_empty() {
            txt(dc, br, &tr("A rápida raposa marrom pula"), &fp, prev, texto);
        }
    }
    // colunas: Família | Estilo | Tamanho
    let (y0, y1) = (108.0, ht - 16.0 - 28.0 - 16.0);
    st.r_fam = rf(20.0, y0 + 18.0, 20.0 + 276.0, y1);
    st.r_est = rf(st.r_fam.right + 8.0, y0 + 18.0, st.r_fam.right + 8.0 + 150.0, y1);
    st.r_tam = rf(st.r_est.right + 8.0, y0 + 18.0, wd - 20.0, y1);
    let f11 = fmt(11.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_ALIGNMENT_LEADING);
    txt(dc, br, &tr("Família"), &f11, rf(st.r_fam.left + 4.0, y0, st.r_fam.right, y0 + 16.0), fraco);
    txt(dc, br, &tr("Estilo"), &f11, rf(st.r_est.left + 4.0, y0, st.r_est.right, y0 + 16.0), fraco);
    txt(dc, br, &tr("Tamanho"), &f11, rf(st.r_tam.left + 4.0, y0, st.r_tam.right, y0 + 16.0), fraco);
    let f13 = fmt(13.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING);
    let rl = if tahoe() || golden() { 6.0 } else { 4.0 };
    let coluna = |r: RectF, itens: &[String], rol: i32, atual: &str| {
        caixa(dc, br, r);
        dc.PushAxisAlignedClip(&inflate(r, -1.0), D2D1_ANTIALIAS_MODE_ALIASED);
        for (i, it) in itens.iter().enumerate().skip(rol.max(0) as usize) {
            let y = r.top + 4.0 + (i as i32 - rol) as f32 * LINHA;
            if y > r.bottom {
                break;
            }
            let li = rf(r.left + 4.0, y, r.right - 4.0, y + LINHA);
            let sel = it.eq_ignore_ascii_case(atual);
            if sel {
                br.SetColor(&acc);
                dc.FillRoundedRectangle(&rr(li, rl, rl), br);
            }
            txt(dc, br, it, &f13, rf(li.left + 6.0, li.top, li.right - 4.0, li.bottom), if sel { col(1.0, 1.0, 1.0, 1.0) } else { texto });
        }
        dc.PopAxisAlignedClip();
    };
    let (fams, ests) = (st.familias.clone(), st.estilos.clone());
    coluna(st.r_fam, &fams, st.rol_fam, &st.familia.clone());
    coluna(st.r_est, &ests, st.rol_est, &st.estilo.clone());
    let tams: Vec<String> = TAMANHOS.iter().map(|t| t.to_string()).collect();
    coluna(st.r_tam, &tams, st.rol_tam, &st.tamanho.clone());
}
fn paint() {
    let st = g();
    let k = sc();
    let (wd, ht) = (largura(), altura());
    let (wpx, hpx) = ((wd * k).round() as i32, (ht * k).round() as i32);
    let r_ = raio();
    let Some(dc) = ui::gpu_begin(&mut st.s, wpx, hpx, k) else { return };
    unsafe {
        if let Ok(br) = dc.CreateSolidColorBrush(&col(0.0, 0.0, 0.0, 1.0), None) {
            let rt: ID2D1RenderTarget = dc.cast().unwrap();
            if st.foto {
                backdrop::foto_vidro(&dc, rf(0.0, 0.0, wd, ht), r_, tinta().0);
            }
            if !backdrop::liquid() || !backdrop::real() {
                if liquid::on() {
                    liquid::rim0(&rt, rf(0.0, 0.0, wd, ht), r_, ui::dark());
                } else {
                    br.SetColor(&if ui::dark() { col(1.0, 1.0, 1.0, 0.14) } else { col(0.0, 0.0, 0.0, 0.12) });
                    dc.DrawRoundedRectangle(&rr(rf(0.5, 0.5, wd - 0.5, ht - 0.5), r_ - 0.5, r_ - 0.5), &br, 1.0, None);
                }
            }
            let texto = if ui::dark() { col(1.0, 1.0, 1.0, 0.92) } else { col(0.0, 0.0, 0.0, 0.86) };
            // título, como a barra do painel do Mac
            txt(&dc, &br, &if st.modo == Modo::Cor { tr("Cores") } else { tr("Fontes") }, &fmt(13.0, DWRITE_FONT_WEIGHT_BOLD, DWRITE_TEXT_ALIGNMENT_CENTER), rf(10.0, 10.0, wd - 10.0, 34.0), texto);
            if st.modo == Modo::Cor {
                desenha_cor(&dc, &br, wd);
            } else {
                desenha_fonte(&dc, &br, wd, ht);
            }
            let y = ht - 16.0 - 28.0;
            st.btn[1] = rf(wd - 20.0 - 88.0, y, wd - 20.0, y + 28.0);
            st.btn[0] = rf(st.btn[1].left - 8.0 - 88.0, y, st.btn[1].left - 8.0, y + 28.0);
            botao(&dc, &br, 0, &tr("Cancelar"));
            botao(&dc, &br, 1, "OK");
        }
    }
    ui::gpu_end(&mut st.s);
    if st.foto {
        return;
    }
    let (tn, frost) = tinta();
    if st.glass {
        backdrop::set_pieces(st.back, wpx as f32, hpx as f32, &[backdrop::Piece { r: rf(0.0, 0.0, wpx as f32, hpx as f32), radius: r_ * k, piso: tn.a, ..Default::default() }], tn, frost);
    }
    let mo = anim::panel_in(anim::now() - st.open_at);
    ui::gpu_motion(&st.s, mo.scale, wpx as f32 / 2.0, hpx as f32 / 2.0, mo.fade);
    if st.glass {
        backdrop::fade(st.back, mo.fade, mo.scale, wpx as f32 / 2.0, hpx as f32 / 2.0);
    }
}

// ---------------------------------------------------------------- entrada

fn cor_na_roda(x: f32, y: f32) {
    let st = g();
    let (cx, cy, r) = ((st.r_roda.left + st.r_roda.right) / 2.0, (st.r_roda.top + st.r_roda.bottom) / 2.0, RODA as f32 / 2.0);
    let (dx, dy) = (x - cx, y - cy);
    st.sat = ((dx * dx + dy * dy).sqrt() / r).min(1.0);
    st.h = (-dy).atan2(dx).to_degrees();
    if st.h < 0.0 {
        st.h += 360.0;
    }
    if st.v < 0.05 {
        st.v = 1.0;
    }
}
fn brilho_em(x: f32) {
    let st = g();
    st.v = ((x - st.r_brilho.left) / (st.r_brilho.right - st.r_brilho.left)).clamp(0.0, 1.0);
}
fn clique(x: f32, y: f32) {
    let st = g();
    if st.modo == Modo::Cor {
        let (cx, cy) = ((st.r_roda.left + st.r_roda.right) / 2.0, (st.r_roda.top + st.r_roda.bottom) / 2.0);
        if (x - cx).hypot(y - cy) <= RODA as f32 / 2.0 + 2.0 {
            st.arrasto = 1;
            cor_na_roda(x, y);
        } else if in_rect(&inflate(st.r_brilho, 8.0), x, y) {
            st.arrasto = 2;
            brilho_em(x);
        }
        for k in 0..12 {
            if in_rect(&st.r_amostras[k], x, y) {
                let c = AMOSTRAS[k];
                (st.h, st.sat, st.v) = de_rgb(((c >> 16) & 255) as i32, ((c >> 8) & 255) as i32, (c & 255) as i32);
            }
        }
    } else {
        let linha = |r: &RectF, rol: i32| rol + ((y - r.top - 4.0) / LINHA).floor() as i32;
        if in_rect(&st.r_fam, x, y) {
            let i = linha(&st.r_fam, st.rol_fam);
            if i >= 0 && (i as usize) < st.familias.len() {
                st.familia = st.familias[i as usize].clone();
                st.estilos = estilos_de(&st.familia);
                if !st.estilos.contains(&st.estilo) {
                    st.estilo = st.estilos.first().cloned().unwrap_or_default();
                }
                st.rol_est = st.estilos.iter().position(|e| *e == st.estilo).map(|i| if i > 6 { i as i32 - 3 } else { 0 }).unwrap_or(0);
            }
        }
        if in_rect(&st.r_est, x, y) {
            let i = linha(&st.r_est, st.rol_est);
            if i >= 0 && (i as usize) < st.estilos.len() {
                st.estilo = st.estilos[i as usize].clone();
            }
        }
        if in_rect(&st.r_tam, x, y) {
            let i = linha(&st.r_tam, st.rol_tam);
            if i >= 0 && (i as usize) < TAMANHOS.len() {
                st.tamanho = TAMANHOS[i as usize].to_string();
            }
        }
    }
    paint();
}
unsafe extern "system" fn proc_(h: HWND, m: u32, w_: WPARAM, l: LPARAM) -> LRESULT {
    let st = g();
    match m {
        WM_PN_ABRIR => {
            let b = Box::from_raw(l.0 as *mut Lido);
            if st.dlg.0.is_null() {
                abrir(b);
            } else {
                let d = HWND(b.dlg as *mut _);
                let _ = SetWindowPos(d, HWND_TOP, b.onde.left, b.onde.top, 0, 0, SWP_NOSIZE | SWP_ASYNCWINDOWPOS);
            }
            LRESULT(0)
        }
        WM_PN_FRAME => {
            ui::frame_ack(h, WM_PN_FRAME);
            if !st.dlg.0.is_null() {
                paint();
            }
            if st.dlg.0.is_null() || anim::panel_in(anim::now() - st.open_at).done {
                ui::frame_clock(h, WM_PN_FRAME, false);
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let k = sc();
            let (x, y) = (get_x_lparam(l) as f32 / k, get_y_lparam(l) as f32 / k);
            if let Some(i) = (0..2).find(|&i| in_rect(&st.btn[i], x, y)) {
                st.press = i as i32;
                st.hover = i as i32;
                SetCapture(h);
                paint();
                return LRESULT(0);
            }
            clique(x, y);
            if st.arrasto != 0 {
                SetCapture(h);
            } else if y < 36.0 {
                // a faixa do título arrasta o painel
                let _ = ReleaseCapture();
                let _ = SendMessageW(h, WM_NCLBUTTONDOWN, WPARAM(HTCAPTION as usize), l);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let k = sc();
            let (x, y) = (get_x_lparam(l) as f32 / k, get_y_lparam(l) as f32 / k);
            if st.arrasto == 1 {
                cor_na_roda(x, y);
                paint();
            } else if st.arrasto == 2 {
                brilho_em(x);
                paint();
            } else {
                let hv = (0..2).find(|&i| in_rect(&st.btn[i], x, y)).map(|i| i as i32).unwrap_or(-1);
                if hv != st.hover {
                    st.hover = hv;
                    paint();
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let k = sc();
            let (x, y) = (get_x_lparam(l) as f32 / k, get_y_lparam(l) as f32 / k);
            let p = st.press;
            st.press = -1;
            st.arrasto = 0;
            let _ = ReleaseCapture();
            if p >= 0 && in_rect(&st.btn[p as usize], x, y) {
                fechar(p == 1);
            } else if !st.dlg.0.is_null() {
                paint();
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let mut p = POINT { x: get_x_lparam(l), y: get_y_lparam(l) };
            let _ = ScreenToClient(h, &mut p);
            let k = sc();
            let (x, y) = (p.x as f32 / k, p.y as f32 / k);
            let passo = if ((w_.0 >> 16) as i16) > 0 { -3 } else { 3 };
            if st.modo == Modo::Fonte && in_rect(&st.r_fam, x, y) {
                st.rol_fam = (st.rol_fam + passo).clamp(0, (st.familias.len() as i32 - 5).max(0));
            }
            if st.modo == Modo::Fonte && in_rect(&st.r_est, x, y) {
                st.rol_est = (st.rol_est + passo).clamp(0, (st.estilos.len() as i32 - 5).max(0));
            }
            if st.modo == Modo::Fonte && in_rect(&st.r_tam, x, y) {
                st.rol_tam = (st.rol_tam + passo).clamp(0, TAMANHOS.len() as i32 - 5);
            }
            paint();
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if w_.0 == VK_ESCAPE.0 as usize {
                fechar(false);
            } else if w_.0 == VK_RETURN.0 as usize {
                fechar(true);
            }
            LRESULT(0)
        }
        WM_MOVE => {
            if !st.dlg.0.is_null() {
                let mut r = RECT::default();
                let _ = GetWindowRect(h, &mut r);
                let _ = SetWindowPos(st.back, h, r.left, r.top, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                if !st.shadow.0.is_null() {
                    let m_ = (70.0 * sc()) as i32;
                    let _ = SetWindowPos(st.shadow, st.back, r.left - m_, r.top - m_, 0, 0, SWP_NOSIZE | SWP_NOACTIVATE);
                }
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            BeginPaint(h, &mut ps);
            let _ = EndPaint(h, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, w_, l),
    }
}
unsafe extern "system" fn back_proc(h: HWND, m: u32, w_: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_MOUSEACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    DefWindowProcW(h, m, w_, l)
}
pub fn create(hi: HINSTANCE) -> bool {
    let st = g();
    unsafe {
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc_), hInstance: hi, lpszClassName: w!("ShellPainelMac"), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() });
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(back_proc), hInstance: hi, lpszClassName: w!("ShellPainelMacFundo"), ..Default::default() });
        st.wnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP, w!("ShellPainelMac"), w!("Painel"), WS_POPUP, 0, 0, 10, 10, None, None, hi, None).unwrap_or_default();
        st.back = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP, w!("ShellPainelMacFundo"), w!(""), WS_POPUP, 0, 0, 10, 10, None, None, hi, None).unwrap_or_default();
        if st.wnd.0.is_null() || st.back.0.is_null() {
            return false;
        }
        st.glass = backdrop::attach(st.back);
        let corner: u32 = if st.glass { 1 } else { 2 };
        if !st.glass {
            let _ = DestroyWindow(st.back);
            st.back = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("ShellPainelMacFundo"), w!(""), WS_POPUP, 0, 0, 10, 10, None, None, hi, None).unwrap_or_default();
            ui::acrylic(st.back, if ui::dark() { 0xE020_1E1E } else { 0xE0F6_F6F6 });
        }
        let _ = DwmSetWindowAttribute(st.back, DWMWINDOWATTRIBUTE(33), &corner as *const _ as *const _, 4);
        let none: u32 = 0xFFFF_FFFE;
        let _ = DwmSetWindowAttribute(st.back, DWMWINDOWATTRIBUTE(34), &none as *const _ as *const _, 4);
        apps::ours().push(st.wnd);
        apps::ours().push(st.back);
        st.s.hwnd = st.wnd;
    }
    true
}
/// o Shell vai fechar: a janela do Windows que estiver no painel volta para a tela
pub fn stop() {
    let st = g();
    unsafe {
        if !st.dlg.0.is_null() && IsWindow(st.dlg).as_bool() {
            let _ = SetWindowPos(st.dlg, HWND_TOP, st.onde.left, st.onde.top, 0, 0, SWP_NOSIZE | SWP_ASYNCWINDOWPOS);
        }
    }
}
/// modo foto: --painel=cores ou --painel=fontes
pub fn foto(tela_w: f32, tela_h: f32, fontes: bool) {
    let st = g();
    st.foto = true;
    if fontes {
        st.modo = Modo::Fonte;
        st.familias = familias(ui::dw());
        st.familia = if st.familias.iter().any(|f| f == "Segoe UI") { "Segoe UI".into() } else { st.familias.first().cloned().unwrap_or_default() };
        st.estilos = estilos_de(&st.familia);
        st.estilo = st.estilos.iter().find(|e| e.as_str() == "Bold").cloned().or_else(|| st.estilos.first().cloned()).unwrap_or_default();
        st.tamanho = "24".into();
        mostra_escolhidos();
    } else {
        st.modo = Modo::Cor;
        (st.h, st.sat, st.v) = de_rgb(0, 122, 255);
    }
    let k = ui::foto_scale();
    st.s.foto_pos = ((tela_w - largura()) / 2.0 * k, (tela_h - altura()) / 2.0 * k);
    paint();
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn hsv_ida_e_volta() {
        for &(r, g_, b) in &[(0, 122, 255), (255, 59, 48), (0, 0, 0), (255, 255, 255), (52, 199, 89), (128, 128, 128)] {
            let (h, s, v) = de_rgb(r, g_, b);
            assert_eq!(para_rgb(h, s, v), (r, g_, b), "{r} {g_} {b}");
        }
        assert_eq!(para_rgb(0.0, 1.0, 1.0), (255, 0, 0));
        assert_eq!(para_rgb(120.0, 1.0, 1.0), (0, 255, 0));
        assert_eq!(para_rgb(240.0, 1.0, 0.5), (0, 0, 128));
    }
    #[test]
    fn pesos() {
        assert_eq!(peso_de("Bold Italic"), (DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_STYLE_ITALIC));
        assert_eq!(peso_de("Semibold").0, DWRITE_FONT_WEIGHT_SEMI_BOLD);
        assert_eq!(peso_de("Regular"), (DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL));
    }
}
