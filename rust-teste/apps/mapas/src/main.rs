//! Mapas: o Apple Maps da web (https://maps.apple.com) dentro de uma janela do WacOS.
//! A barra de ferramentas é nossa (Direct2D, unificada no macOS 27 com os semáforos); o mapa é um WebView2 logo
//! abaixo dela. Os controles da página que viraram botões da barra (barra lateral, tipo de mapa, localização) ficam
//! escondidos por um CSS injetado, e a barra comanda a página por JavaScript (window.wacos).
//! Cookies e preferências do site ficam em %LOCALAPPDATA%\WacOS\Maps.
//! --foto <png>: a janela fica escondida; quando o mapa termina de carregar, o CapturePreview do WebView2 entra
//! embaixo da barra e a foto sai pelo mesmo caminho dos outros apps.
#![windows_subsystem = "windows"]

use comum::app2d::{self, *};
use comum::windows::core::{Interface, PCWSTR, PWSTR};
use comum::windows::Win32::Foundation::*;
use comum::windows::Win32::Graphics::Direct2D::Common::*;
use comum::windows::Win32::Graphics::Direct2D::*;
use comum::windows::Win32::Graphics::DirectWrite::*;
use comum::windows::Win32::Graphics::Gdi::HDC;
use comum::windows::Win32::System::Com::*;
use comum::windows::Win32::UI::Input::KeyboardAndMouse::*;
use comum::windows::Win32::UI::Shell::SHCreateStreamOnFileEx;
use comum::windows::Win32::UI::WindowsAndMessaging::*;
use comum::*;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;

const URL: &str = "https://maps.apple.com/";
const WM_FIELDLOST: u32 = WM_APP + 77;
const WM_FOTO: u32 = WM_APP + 90;
const WM_MOUSELEAVE: u32 = 0x02A3;

/// O que a barra faz: comandos para a página
#[derive(Clone, Copy, PartialEq)]
enum Acao {
    Lateral,
    Tipo(i32),
    Local,
    Rotas,
    Busca,
}

#[derive(Default)]
struct App {
    controller: Option<ICoreWebView2Controller>,
    web: Option<ICoreWebView2>,
    /// 0 padrão, 1 híbrido, 2 satélite (a página avisa quando muda)
    tipo: i32,
    lateral: bool,
    carregou: bool,
    erro: String,
    hits: Vec<(Acao, RectF)>,
    hover: Option<Acao>,
    tf: std::collections::HashMap<&'static str, IDWriteTextFormat>,
    foto_png: Option<std::path::PathBuf>,
    foto_bmp: Option<ID2D1Bitmap>,
    foto_pedida: bool,
}
static A: Global<Option<App>> = Global::new(None);
fn a() -> &'static mut App {
    A.get().as_mut().unwrap()
}
fn tf(n: &str) -> &'static IDWriteTextFormat {
    &a().tf[n]
}

/// altura da barra: a unificada (com os semáforos) ou uma faixa sob a barra de título do Windows
fn tb() -> f32 {
    if bar() > 0.0 {
        bar()
    } else {
        46.0
    }
}

// ---------------------------------------------------------------- a página
/// CSS + window.wacos: roda em todo documento novo, antes do script da página
const SCRIPT: &str = r#"(() => {
  if (window.top !== window) return;
  const css = `
    .nav-expand-button, .mw-map-type-control, .map-type-popover, .mw-user-location-control { display: none !important; }
    html, body { user-select: none; -webkit-user-select: none; }
    input, textarea, [contenteditable] { user-select: text; -webkit-user-select: text; }
    ::-webkit-scrollbar { width: 8px; height: 8px; }
    ::-webkit-scrollbar-thumb { background: rgba(128,128,128,.45); border-radius: 4px; }
    ::-webkit-scrollbar-track { background: transparent; }`;
  const pos = () => {
    if (document.getElementById('wacos-css')) return;
    const s = document.createElement('style');
    s.id = 'wacos-css';
    s.textContent = css;
    (document.head || document.documentElement).appendChild(s);
  };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', pos); else pos();
  const q = (s) => document.querySelector(s);
  const espera = (ms) => new Promise(r => setTimeout(r, ms));
  const tipo = () => {
    const ins = document.querySelectorAll('.mw-map-type-button input');
    for (let i = 0; i < ins.length; i++) if (ins[i].checked) return i;
    const m = new URLSearchParams(location.search).get('map') || '';
    return m === 'hybrid' ? 1 : m === 'satellite' ? 2 : 0;
  };
  const lateral = () => { const w = q('#shell-wrapper'); return !!w && !w.classList.contains('nav-minimized'); };
  let ultimo = '';
  const avisa = () => {
    pos();
    const e = JSON.stringify({ t: tipo(), s: lateral() });
    if (e !== ultimo && window.chrome && chrome.webview) { ultimo = e; chrome.webview.postMessage(e); }
  };
  setInterval(avisa, 400);
  window.wacos = {
    lateral() { const b = q('.nav-expand-button'); if (b) b.click(); setTimeout(avisa, 60); },
    async tipo(i) {
      const c = q('.mw-map-type-control');
      let ins = document.querySelectorAll('.mw-map-type-button input');
      if (!ins.length && c) { c.click(); await espera(80); ins = document.querySelectorAll('.mw-map-type-button input'); }
      if (ins[i]) ins[i].click();
      await espera(60);
      if (c && q('.map-type-popover.mw-shown')) c.click();
      avisa();
    },
    local() { const b = q('.mw-user-location-control'); if (b) b.click(); },
    rotas() { const b = q('.directions-button'); if (b) b.click(); setTimeout(avisa, 60); },
    async buscar(t) {
      if (!lateral()) { const b = q('.nav-expand-button'); if (b) b.click(); await espera(150); }
      let i = q('form.mw-search-header input');
      if (!i) { const b = q('.search-button'); if (b) b.click(); await espera(300); i = q('form.mw-search-header input'); }
      if (!i) { location.href = '/search?query=' + encodeURIComponent(t); return; }
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, t);
      i.dispatchEvent(new Event('input', { bubbles: true }));
      if (i.form && i.form.requestSubmit) i.form.requestSubmit(); else i.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
      avisa();
    },
  };
})();"#;

fn script(js: &str) {
    let Some(w) = a().web.clone() else { return };
    let s = wz(js);
    let h = ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(())));
    unsafe {
        let _ = w.ExecuteScript(pc(&s), &h);
    }
}

fn js_str(t: &str) -> String {
    let mut o = String::from("\"");
    for c in t.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' | '\r' => o.push(' '),
            c if (c as u32) < 0x20 => {}
            '\u{2028}' | '\u{2029}' => o.push(' '),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn acao(x: Acao) {
    match x {
        Acao::Lateral => {
            a().lateral = !a().lateral;
            script("wacos.lateral()");
        }
        Acao::Tipo(i) => {
            a().tipo = i;
            script(&format!("wacos.tipo({i})"));
        }
        Acao::Local => script("wacos.local()"),
        Acao::Rotas => {
            a().lateral = true;
            script("wacos.rotas()");
        }
        Acao::Busca => abrir_busca(),
    }
    invalidate();
}

/// o campo de busca da barra (um EDIT por cima do desenho); Enter busca na página
fn abrir_busca() {
    let Some(r) = a().hits.iter().find(|h| h.0 == Acao::Busca).map(|h| h.1) else { return };
    field_open(rf(r.left + 30.0, r.top + 9.0, r.right - 12.0, r.bottom - 9.0), "", 13.0, false, |t, key| {
        if key == VK_RETURN.0 as i32 && !t.trim().is_empty() {
            a().lateral = true;
            script(&format!("wacos.buscar({})", js_str(t.trim())));
        }
    });
    invalidate();
}

fn tema_pagina() {
    let Some(w) = a().web.clone() else { return };
    unsafe {
        if let Ok(w13) = w.cast::<ICoreWebView2_13>() {
            if let Ok(p) = w13.Profile() {
                let _ = p.SetPreferredColorScheme(if dark() { COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK } else { COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT });
            }
        }
    }
}

fn ajustar() {
    let Some(c) = a().controller.clone() else { return };
    unsafe {
        let mut r = RECT::default();
        let _ = GetClientRect(wnd(), &mut r);
        r.top = (tb() * sc()).round() as i32;
        let _ = c.SetBounds(r);
    }
}

fn mesmo_site(url: &str) -> bool {
    let u = url.to_lowercase();
    let resto = u.strip_prefix("https://").unwrap_or("");
    let host = resto.split(['/', '?', '#']).next().unwrap_or("");
    host == "apple.com" || host.ends_with(".apple.com") || u.starts_with("about:") || u.starts_with("data:") || u.starts_with("blob:")
}

fn criar_web(h: HWND) {
    let pasta = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("WacOS").join("Maps");
    let _ = std::fs::create_dir_all(&pasta);
    let dados = wz(&pasta.to_string_lossy());
    let opts = CoreWebView2EnvironmentOptions::default();
    unsafe {
        opts.set_language(comum::idioma::INFO[comum::idioma::current()].locale.to_string());
        // sem a barra "o navegador é controlado" e sem o menu de tradução do Edge dentro do app
        opts.set_additional_browser_arguments("--disable-features=msSmartScreenProtection,Translate --autoplay-policy=no-user-gesture-required".to_string());
    }
    let hw = h.0 as isize;
    let pronto = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |res, env| {
        let h = HWND(hw as *mut _);
        let Some(env) = env.filter(|_| res.is_ok()) else {
            a().erro = tr("O Mapas precisa do WebView2 Runtime da Microsoft. Instale-o em go.microsoft.com/fwlink/p/?LinkId=2124703 e abra o app de novo.");
            invalidate();
            return Ok(());
        };
        let feito = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |res, c| {
            let Some(c) = c.filter(|_| res.is_ok()) else {
                a().erro = tr("Não foi possível abrir o mapa.");
                invalidate();
                return Ok(());
            };
            unsafe { configurar(h, c) }
        }));
        unsafe { env.CreateCoreWebView2Controller(h, &feito) }
    }));
    let r = unsafe { CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), pc(&dados), &ICoreWebView2EnvironmentOptions::from(opts), &pronto) };
    if r.is_err() {
        a().erro = tr("O Mapas precisa do WebView2 Runtime da Microsoft. Instale-o em go.microsoft.com/fwlink/p/?LinkId=2124703 e abra o app de novo.");
        invalidate();
    }
}

unsafe fn configurar(h: HWND, c: ICoreWebView2Controller) -> comum::windows::core::Result<()> {
    let w = c.CoreWebView2()?;
    if let Ok(c2) = c.cast::<ICoreWebView2Controller2>() {
        // o fundo antes da página pintar: a cor da janela (sem o clarão branco no escuro)
        let k = if dark() { 30 } else { 242 };
        let _ = c2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: k, G: k, B: k });
    }
    if let Ok(s) = w.Settings() {
        let _ = s.SetAreDevToolsEnabled(tem_arg("--devtools"));
        let _ = s.SetIsStatusBarEnabled(false);
        let _ = s.SetAreDefaultContextMenusEnabled(false);
        let _ = s.SetIsZoomControlEnabled(false);
        let _ = s.SetIsBuiltInErrorPageEnabled(true);
        if let Ok(s3) = s.cast::<ICoreWebView2Settings3>() {
            let _ = s3.SetAreBrowserAcceleratorKeysEnabled(false);
        }
        if let Ok(s4) = s.cast::<ICoreWebView2Settings4>() {
            let _ = s4.SetIsGeneralAutofillEnabled(false);
            let _ = s4.SetIsPasswordAutosaveEnabled(false);
        }
        if let Ok(s5) = s.cast::<ICoreWebView2Settings5>() {
            // a pinça do touchpad vai para o mapa, não para o zoom da página
            let _ = s5.SetIsPinchZoomEnabled(false);
        }
        if let Ok(s6) = s.cast::<ICoreWebView2Settings6>() {
            let _ = s6.SetIsSwipeNavigationEnabled(false);
        }
    }
    a().controller = Some(c.clone());
    a().web = Some(w.clone());
    tema_pagina();
    ajustar();
    let _ = c.SetIsVisible(true);
    let mut tok = Default::default();
    let s = wz(SCRIPT);
    let _ = w.AddScriptToExecuteOnDocumentCreated(pc(&s), &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_, _| Ok(()))));
    // links de fora da Apple (e janelas novas) abrem no navegador padrão
    let _ = w.add_NewWindowRequested(
        &NewWindowRequestedEventHandler::create(Box::new(|_, args| {
            if let Some(args) = args {
                let mut u = PWSTR::null();
                if args.Uri(&mut u).is_ok() {
                    let url = take_pwstr(u);
                    if url.starts_with("http") {
                        shell_open(&url, None);
                    }
                }
                let _ = args.SetHandled(true);
            }
            Ok(())
        })),
        &mut tok,
    );
    let _ = w.add_NavigationStarting(
        &NavigationStartingEventHandler::create(Box::new(|_, args| {
            if let Some(args) = args {
                let mut u = PWSTR::null();
                if args.Uri(&mut u).is_ok() {
                    let url = take_pwstr(u);
                    if !mesmo_site(&url) {
                        let _ = args.SetCancel(true);
                        if url.starts_with("http") {
                            shell_open(&url, None);
                        }
                    }
                }
            }
            Ok(())
        })),
        &mut tok,
    );
    let _ = w.add_NavigationCompleted(
        &NavigationCompletedEventHandler::create(Box::new(|_, args| {
            let ok = args
                .map(|a_| {
                    let mut b = BOOL(0);
                    unsafe { a_.IsSuccess(&mut b) }.is_ok() && b.as_bool()
                })
                .unwrap_or(false);
            if ok && !a().carregou {
                a().carregou = true;
                if a().foto_png.is_some() {
                    // a página ainda baixa os ladrilhos do mapa depois do "load"
                    let espera = arg_valor("--foto-espera").and_then(|v| v.parse().ok()).unwrap_or(6000u32);
                    unsafe {
                        SetTimer(wnd(), 77, espera, None);
                    }
                }
            }
            invalidate();
            Ok(())
        })),
        &mut tok,
    );
    // localização: só o próprio site, quando a pessoa toca em "Minha localização"
    let _ = w.add_PermissionRequested(
        &PermissionRequestedEventHandler::create(Box::new(|_, args| {
            if let Some(args) = args {
                let mut k = COREWEBVIEW2_PERMISSION_KIND::default();
                let mut u = PWSTR::null();
                if args.PermissionKind(&mut k).is_ok() && args.Uri(&mut u).is_ok() {
                    let url = take_pwstr(u);
                    if k == COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION && mesmo_site(&url) {
                        let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW);
                    }
                }
            }
            Ok(())
        })),
        &mut tok,
    );
    let _ = w.add_WebMessageReceived(
        &WebMessageReceivedEventHandler::create(Box::new(|_, args| {
            if let Some(args) = args {
                let mut m = PWSTR::null();
                if args.TryGetWebMessageAsString(&mut m).is_ok() {
                    let m = take_pwstr(m);
                    if let Some(p) = m.find("\"t\":") {
                        a().tipo = m[p + 4..].chars().next().and_then(|c| c.to_digit(10)).unwrap_or(0) as i32;
                    }
                    a().lateral = m.contains("\"s\":true");
                    invalidate();
                }
            }
            Ok(())
        })),
        &mut tok,
    );
    // atalhos do app mesmo com o foco no mapa
    let _ = c.add_AcceleratorKeyPressed(
        &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
            let mut vk = 0u32;
            let _ = args.KeyEventKind(&mut kind);
            let _ = args.VirtualKey(&mut vk);
            if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
                return Ok(());
            }
            if atalho(vk) {
                let _ = args.SetHandled(true);
            }
            Ok(())
        })),
        &mut tok,
    );
    let u = wz(&arg_valor("--url").filter(|u| mesmo_site(u)).unwrap_or_else(|| URL.to_string()));
    w.Navigate(pc(&u))?;
    let _ = h;
    Ok(())
}

/// Ctrl+W fecha, Ctrl+F busca, Ctrl+R recarrega, Ctrl+1/2/3 tipo de mapa, Ctrl+Alt+S barra lateral
fn atalho(vk: u32) -> bool {
    if !key_down(VK_CONTROL.0) {
        return false;
    }
    match vk {
        0x57 => unsafe {
            let _ = PostMessageW(wnd(), WM_CLOSE, WPARAM(0), LPARAM(0));
        },
        0x46 | 0x4C => acao(Acao::Busca),
        0x52 => {
            if let Some(w) = a().web.clone() {
                unsafe {
                    let _ = w.Reload();
                }
            }
        }
        0x31..=0x33 => acao(Acao::Tipo(vk as i32 - 0x31)),
        0x53 if key_down(VK_MENU.0) => acao(Acao::Lateral),
        _ => return false,
    }
    true
}

// ---------------------------------------------------------------- --foto
fn foto_capturar() {
    let (Some(w), Some(png)) = (a().web.clone(), a().foto_png.clone()) else {
        foto_timer(10);
        return;
    };
    if a().foto_pedida {
        return;
    }
    a().foto_pedida = true;
    unsafe {
        let p = wz(&png.to_string_lossy());
        let Ok(st) = SHCreateStreamOnFileEx(pc(&p), (STGM_CREATE | STGM_WRITE).0, 0, true, None) else {
            foto_timer(10);
            return;
        };
        let st2 = st.clone();
        let feito = CapturePreviewCompletedHandler::create(Box::new(move |_| {
            drop(st2);
            let _ = PostMessageW(wnd(), WM_FOTO, WPARAM(0), LPARAM(0));
            Ok(())
        }));
        if w.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &st, &feito).is_err() {
            foto_timer(10);
        }
    }
}

// ---------------------------------------------------------------- desenho
fn icon_local(c: Ponto, cor: Cor) {
    unsafe {
        br().SetColor(&cor);
        let b: ID2D1Brush = br().cast().unwrap();
        if comum::simbolo::draw(app2d::rt(), "location.fill", rf(c.x - 7.5, c.y - 7.5, c.x + 7.5, c.y + 7.5), &b) {
            return;
        }
        if let Ok(g) = d2d().CreatePathGeometry() {
            if let Ok(s) = g.Open() {
                s.BeginFigure(pt(c.x + 6.5, c.y - 6.5), D2D1_FIGURE_BEGIN_FILLED);
                s.AddLine(pt(c.x - 7.0, c.y - 0.6));
                s.AddLine(pt(c.x - 0.6, c.y + 0.6));
                s.AddLine(pt(c.x + 0.6, c.y + 7.0));
                s.EndFigure(D2D1_FIGURE_END_CLOSED);
                let _ = s.Close();
                app2d::rt().FillGeometry(&g, br(), None);
            }
        }
    }
}
/// o losango com a seta de virar (o símbolo de Rotas do Mapas)
fn icon_rotas(c: Ponto, cor: Cor) {
    unsafe {
        br().SetColor(&cor);
        if let Ok(g) = d2d().CreatePathGeometry() {
            if let Ok(s) = g.Open() {
                let r = 8.5;
                s.BeginFigure(pt(c.x, c.y - r), D2D1_FIGURE_BEGIN_HOLLOW);
                s.AddLine(pt(c.x + r, c.y));
                s.AddLine(pt(c.x, c.y + r));
                s.AddLine(pt(c.x - r, c.y));
                s.EndFigure(D2D1_FIGURE_END_CLOSED);
                let _ = s.Close();
                app2d::rt().DrawGeometry(&g, br(), 1.5, None);
            }
        }
        line(pt(c.x - 2.2, c.y + 3.2), pt(c.x - 2.2, c.y - 0.2), cor, 1.5);
        line(pt(c.x - 2.9, c.y - 0.2), pt(c.x + 2.4, c.y - 0.2), cor, 1.5);
        line(pt(c.x + 0.4, c.y - 2.4), pt(c.x + 2.6, c.y - 0.2), cor, 1.5);
        line(pt(c.x + 0.4, c.y + 2.0), pt(c.x + 2.6, c.y - 0.2), cor, 1.5);
    }
}

fn botao(x: Acao, r: RectF, dark: bool) {
    glass_button(r, dark, a().hover == Some(x));
    bar_button(r);
    a().hits.push((x, r));
}

fn paint() {
    if !begin_paint() {
        return;
    }
    a().hits.clear();
    let dark = dark();
    let sz = size();
    let tb = tb();
    let texto = if dark { rgb(245, 245, 247, 1.0) } else { rgb(29, 29, 31, 1.0) };
    let cinza = if dark { rgb(152, 152, 157, 1.0) } else { rgb(134, 134, 139, 1.0) };
    clear(if dark { rgb(30, 30, 30, 1.0) } else { rgb(242, 242, 242, 1.0) });
    // a barra: no Golden Gate / Tahoe é a unificada (os semáforos ficam nos primeiros 84 px)
    fill(rf(0.0, 0.0, sz.width, tb), if dark { rgb(38, 38, 40, 1.0) } else { rgb(248, 248, 248, 1.0) }, 0.0);
    fill(rf(0.0, tb - 0.5, sz.width, tb), if dark { rgb(0, 0, 0, 0.6) } else { rgb(0, 0, 0, 0.12) }, 0.0);
    let (y0, y1) = ((tb - 36.0) / 2.0, (tb + 36.0) / 2.0);
    let x0 = if bar() > 0.0 { 84.0 } else { 12.0 };
    let r = rf(x0, y0, x0 + 36.0, y1);
    botao(Acao::Lateral, r, dark);
    icon_sidebar(pt(x0 + 18.0, tb / 2.0), texto);
    let titulo = rf(x0 + 50.0, y0, x0 + 250.0, y1);
    if sz.width > 640.0 {
        text(&tr("Mapas"), tf("titulo"), titulo, texto);
    }
    // da direita para a esquerda: busca, tipo de mapa, localização, rotas
    let mut x = sz.width - 12.0;
    let busca_w = if sz.width > 900.0 { 230.0 } else { 170.0 };
    let rb = rf(x - busca_w, y0, x, y1);
    glass_field(rb, dark);
    icon_search(pt(rb.left + 18.0, tb / 2.0), cinza, 0.85);
    if app2d::s().field.h.0.is_null() {
        text(&tr("Buscar no Mapas"), tf("busca"), rf(rb.left + 32.0, y0, rb.right - 10.0, y1), cinza);
    }
    bar_button(rb);
    a().hits.push((Acao::Busca, rb));
    x = rb.left - 10.0;
    let nomes = [tr("Mapa"), tr("Híbrido"), tr("Satélite")];
    let larg: Vec<f32> = nomes.iter().map(|n| text_w(tf("seg"), n) + 24.0).collect();
    let total: f32 = larg.iter().sum::<f32>() + 6.0;
    let seg = rf(x - total, y0, x, y1);
    glass_button(seg, dark, false);
    bar_button(seg);
    let mut sx = seg.left + 3.0;
    for (i, n) in nomes.iter().enumerate() {
        let cel = rf(sx, y0 + 3.0, sx + larg[i], y1 - 3.0);
        let sel = a().tipo == i as i32;
        if sel {
            fill(cel, if dark { rgb(255, 255, 255, 0.16) } else { rgb(0, 0, 0, 0.09) }, (cel.bottom - cel.top) / 2.0);
        } else if a().hover == Some(Acao::Tipo(i as i32)) {
            fill(cel, if dark { rgb(255, 255, 255, 0.06) } else { rgb(0, 0, 0, 0.04) }, (cel.bottom - cel.top) / 2.0);
        }
        text(n, tf(if sel { "segsel" } else { "seg" }), cel, texto);
        a().hits.push((Acao::Tipo(i as i32), cel));
        sx += larg[i];
    }
    x = seg.left - 10.0;
    let rl = rf(x - 36.0, y0, x, y1);
    botao(Acao::Local, rl, dark);
    icon_local(pt(rl.left + 18.0, tb / 2.0), texto);
    x = rl.left - 8.0;
    let rr_ = rf(x - 36.0, y0, x, y1);
    botao(Acao::Rotas, rr_, dark);
    icon_rotas(pt(rr_.left + 18.0, tb / 2.0), texto);

    // o conteúdo: o WebView2 cobre isto; aqui só o carregando, o erro e a foto
    let corpo = rf(0.0, tb, sz.width, sz.height);
    if let Some(p) = a().foto_png.clone().filter(|_| a().foto_pedida) {
        if a().foto_bmp.is_none() {
            a().foto_bmp = load_bitmap(&p);
        }
        if let Some(b) = &a().foto_bmp {
            unsafe {
                app2d::rt().DrawBitmap(b, Some(&corpo), 1.0, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, None);
            }
        }
    } else if !a().erro.is_empty() {
        text(&a().erro.clone(), tf("msg"), inflate(corpo, -60.0), cinza);
    } else if !a().carregou {
        text(&tr("Carregando…"), tf("msg"), corpo, cinza);
    }
    end_paint();
}

fn em(x: f32, y: f32) -> Option<Acao> {
    // o controle segmentado inteiro está nos hits; as células vêm antes dele na ordem de clique
    let mut achou = None;
    for (k, r) in &a().hits {
        if in_rect(r, x, y) {
            achou = Some(*k);
            if matches!(k, Acao::Tipo(_)) {
                break;
            }
        }
    }
    achou
}

extern "system" fn proc_(h: HWND, m: u32, w_: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_PAINT => return wm_paint(h, paint),
            WM_ERASEBKGND => return LRESULT(1),
            WM_SIZE => {
                on_size(l);
                ajustar();
                if let Some(c) = a().controller.clone() {
                    let _ = c.SetIsVisible(w_.0 as u32 != SIZE_MINIMIZED);
                }
                return LRESULT(0);
            }
            WM_MOVE | WM_MOVING => {
                if let Some(c) = a().controller.clone() {
                    let _ = c.NotifyParentWindowPositionChanged();
                }
            }
            WM_DPICHANGED => {
                on_dpi(w_, l);
                ajustar();
                return LRESULT(0);
            }
            WM_SETTINGCHANGE => {
                tema_pagina();
                invalidate();
                return LRESULT(0);
            }
            WM_SETFOCUS => {
                if let Some(c) = a().controller.clone() {
                    let _ = c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                }
                return LRESULT(0);
            }
            WM_CTLCOLOREDIT => {
                let dc = HDC(w_.0 as *mut _);
                return field_colors(dc, if dark() { colorref(58, 58, 60) } else { colorref(249, 250, 251) });
            }
            WM_FIELDLOST => {
                let fh = app2d::s().field.h;
                if !fh.0.is_null() && GetFocus() != fh {
                    field_close();
                    invalidate();
                }
                return LRESULT(0);
            }
            WM_TIMER if w_.0 == 77 => {
                let _ = KillTimer(h, 77);
                foto_capturar();
                return LRESULT(0);
            }
            WM_FOTO => {
                foto_timer(10);
                return LRESULT(0);
            }
            WM_MOUSEMOVE => {
                let s_ = sc();
                let novo = em(get_x_lparam(l) as f32 / s_, get_y_lparam(l) as f32 / s_);
                if novo != a().hover {
                    a().hover = novo;
                    invalidate();
                }
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
                return LRESULT(0);
            }
            WM_MOUSELEAVE => {
                if a().hover.is_some() {
                    a().hover = None;
                    invalidate();
                }
                return LRESULT(0);
            }
            WM_LBUTTONDOWN => {
                if !app2d::s().field.h.0.is_null() {
                    field_close();
                }
                let s_ = sc();
                if let Some(x) = em(get_x_lparam(l) as f32 / s_, get_y_lparam(l) as f32 / s_) {
                    acao(x);
                }
                return LRESULT(0);
            }
            WM_KEYDOWN => {
                if atalho(w_.0 as u32) {
                    return LRESULT(0);
                }
            }
            WM_DESTROY => {
                if let Some(c) = a().controller.take() {
                    let _ = c.Close();
                }
                PostQuitMessage(0);
                return LRESULT(0);
            }
            _ => {}
        }
        DefWindowProcW(h, m, w_, l)
    }
}

fn main() {
    if !app2d::init() {
        std::process::exit(1);
    }
    let foto_png = app2d::foto_path().map(|_| std::env::temp_dir().join(format!("wacos-mapas-{}.png", std::process::id())));
    *A.get() = Some(App { foto_png, ..Default::default() });
    use DWRITE_TEXT_ALIGNMENT_CENTER as C;
    use DWRITE_TEXT_ALIGNMENT_LEADING as L;
    let t = &mut a().tf;
    t.insert("titulo", fmt_full(15.0, DWRITE_FONT_WEIGHT_BOLD, L, false, None));
    t.insert("busca", fmt_full(13.0, DWRITE_FONT_WEIGHT_NORMAL, L, false, None));
    t.insert("seg", fmt_full(13.0, DWRITE_FONT_WEIGHT_MEDIUM, C, false, None));
    t.insert("segsel", fmt_full(13.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, C, false, None));
    t.insert("msg", fmt_full(14.0, DWRITE_FONT_WEIGHT_MEDIUM, C, true, None));
    set_bar_wanted(52.0);
    let Some(h) = create_main("WacOSMapsJanela", &tr("Mapas"), proc_, 1180, 780) else { std::process::exit(1) };
    show(h, SW_SHOWNORMAL);
    criar_web(h);
    if app2d::modo_foto() {
        // sem o mapa em 40 s (sem internet, sem WebView2), a foto sai assim mesmo
        unsafe {
            SetTimer(h, 77, 40_000, None);
        }
    }
    let code = unsafe {
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        0
    };
    if let Some(p) = &a().foto_png {
        let _ = std::fs::remove_file(p);
    }
    std::process::exit(code);
}
