//! Ajustes > Papel de Parede > Wallpaper Engine Space: o site (wallpaperengine.space) dentro do Ajustes, num WebView2,
//! para ver e escolher os papéis de parede sem sair do WacOS. O site é um catálogo: cada papel é um item do Steam
//! Workshop, e o "Subscribe in the Steam app" de lá é um link steam://url/CommunityFilePage/<id>. Esse clique (e o link
//! do Steam Workshop) é pego aqui: o Steam abre a página do item para assinar e o pedido fica em papel_dinamico_espera,
//! que o Shell confere (papel_din.rs): quando o download termina, o papel vira o dinâmico sozinho.
//! O site é visitado como um navegador normal (o WebView2 é o Edge); nada é baixado por fora dele.
//! O WebView2 fica numa janela própria sem moldura, "dona" da janela do Ajustes (sempre por cima dela, some quando ela
//! minimiza), colada no retângulo da linha da página: a janela do Ajustes não tem superfície própria
//! (WS_EX_NOREDIRECTIONBITMAP) e uma janela filha pintaria nela e sumiria. Sai da página, ela fecha (o WebView2 ocupa
//! ~100 MB e não deve ficar aberto à toa).

use std::cell::RefCell;

use comum::windows::core::*;
use comum::windows::Win32::Foundation::*;
use comum::windows::Win32::Graphics::Gdi::{ClientToScreen, HBRUSH};
use comum::windows::Win32::UI::HiDpi::GetDpiForWindow;
use comum::windows::Win32::UI::WindowsAndMessaging::*;
use comum::*;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{CoreWebView2EnvironmentOptions, CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler, NavigationStartingEventHandler, NewWindowRequestedEventHandler};

use crate::modelo::*;
use crate::paginas::*;
use crate::{rebuild, set_setting, window};

pub const TITULO: &str = "Wallpaper Engine Space";
const INICIO: &str = "https://www.wallpaperengine.space/wallpaper";

#[derive(Default)]
struct Site {
    ctl: Option<ICoreWebView2Controller>,
    /// a janela do site (sobre a página) e o retângulo dela em coordenadas da área do Ajustes
    janela: HWND,
    cliente: RECT,
    criando: bool,
    aberta: bool,
    erro: bool,
}
thread_local! {
    static SITE: RefCell<Site> = RefCell::new(Site::default());
    /// o último item pedido ao Steam (mostrado na nota da página)
    static PEDIDO: RefCell<String> = const { RefCell::new(String::new()) };
}

/// a página: uma nota curta e o site embaixo, ocupando o resto da janela
pub fn pagina() -> Page {
    let mut p = Page::default();
    let pedido = PEDIDO.with(|x| x.borrow().clone());
    let nota = if SITE.with(|s| s.borrow().erro) {
        "Não foi possível abrir o site. O WebView2 do Windows precisa estar instalado."
    } else if !pedido.is_empty() {
        "O Steam abriu o papel de parede: clique em Assinar lá. Ele vira o seu papel de parede dinâmico sozinho quando o download terminar."
    } else {
        "Clique em Subscribe in the Steam app no papel que quiser. Vídeo, Web e Application funcionam no WacOS; Scene mostra só a prévia. É preciso ter o Wallpaper Engine na Steam."
    };
    p.groups.push(plain(note(nota)));
    let (_, altura) = crate::client_dip();
    let linha = custom((altura - 190.0).max(300.0), |c, rr| unsafe {
        // atrás do site (enquanto ele abre): o fundo do grupo
        fill_rr(c, rr, 10.0, c.group);
        posicionar(rr);
    });
    p.groups.push(plain(linha));
    p
}

/// a página mudou (a do site entrou ou saiu): fora dela, o WebView2 fecha
pub fn pagina_mudou(titulo: &str) {
    if titulo == TITULO {
        SITE.with(|s| s.borrow_mut().aberta = true);
        return;
    }
    let (ctl, j) = SITE.with(|s| {
        let mut s = s.borrow_mut();
        s.aberta = false;
        s.criando = false;
        (s.ctl.take(), std::mem::take(&mut s.janela))
    });
    unsafe {
        if let Some(c) = ctl {
            let _ = c.Close();
        }
        if !j.0.is_null() {
            let _ = DestroyWindow(j);
        }
    }
}
const T_SEGUE: usize = 1;
unsafe extern "system" fn janela_proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_TIMER if wp.0 == T_SEGUE => {
            seguir();
            LRESULT(0)
        }
        WM_SIZE => {
            if let Some(c) = SITE.with(|s| s.borrow().ctl.clone()) {
                let mut r = RECT::default();
                let _ = GetClientRect(h, &mut r);
                let _ = c.SetBounds(r);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, wp, l),
    }
}
/// a janela do site acompanha a página (a janela do Ajustes andou, mudou de tamanho ou rolou)
unsafe fn seguir() {
    let (j, cli) = SITE.with(|s| {
        let s = s.borrow();
        (s.janela, s.cliente)
    });
    if j.0.is_null() {
        return;
    }
    let dono = window();
    let mut a = POINT { x: cli.left, y: cli.top };
    let _ = ClientToScreen(dono, &mut a);
    let (w, h) = (cli.right - cli.left, cli.bottom - cli.top);
    let mut atual = RECT::default();
    let _ = GetWindowRect(j, &mut atual);
    if atual.left != a.x || atual.top != a.y || atual.right - atual.left != w || atual.bottom - atual.top != h || !IsWindowVisible(j).as_bool() {
        let _ = SetWindowPos(j, None, a.x, a.y, w.max(1), h.max(1), SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

unsafe fn posicionar(rr: RectF) {
    let h = window();
    let k = GetDpiForWindow(h).max(96) as f32 / 96.0;
    let r = RECT { left: (rr.left * k).round() as i32, top: (rr.top * k).round() as i32, right: (rr.right * k).round() as i32, bottom: (rr.bottom * k).round() as i32 };
    let (j, criando) = SITE.with(|s| {
        let mut s = s.borrow_mut();
        s.aberta = true;
        s.cliente = r;
        (s.janela, s.criando)
    });
    if !j.0.is_null() {
        seguir();
    } else if !criando {
        criar(h);
    }
}

fn criar(dono: HWND) {
    SITE.with(|s| s.borrow_mut().criando = true);
    let h = unsafe {
        use comum::windows::Win32::Graphics::Dwm::*;
        use comum::windows::Win32::System::LibraryLoader::GetModuleHandleW;
        let hi = GetModuleHandleW(None).map(|m| HINSTANCE(m.0)).unwrap_or_default();
        let nome = wz("WacOSSitePapeis");
        static CLASSE: std::sync::Once = std::sync::Once::new();
        CLASSE.call_once(|| {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(janela_proc), hInstance: hi, lpszClassName: pc(&nome), hbrBackground: HBRUSH(comum::windows::Win32::Graphics::Gdi::GetStockObject(comum::windows::Win32::Graphics::Gdi::BLACK_BRUSH).0), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() });
        });
        let h = CreateWindowExW(WS_EX_TOOLWINDOW, pc(&nome), w!("Wallpaper Engine Space"), WS_POPUP, 0, 0, 10, 10, dono, None, hi, None).unwrap_or_default();
        // cantos arredondados como o grupo da página
        let canto = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &canto as *const _ as *const _, 4);
        SetTimer(h, T_SEGUE, 60, None);
        h
    };
    SITE.with(|s| s.borrow_mut().janela = h);
    unsafe {
        seguir();
    }
    let pasta = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("WacOS").join("Ajustes-web");
    let _ = std::fs::create_dir_all(&pasta);
    let opts = CoreWebView2EnvironmentOptions::default();
    unsafe {
        opts.set_language(comum::idioma::INFO[comum::idioma::current()].locale.to_string());
    }
    let hw = h.0 as isize;
    let pronto = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |res, env| {
        let h = HWND(hw as *mut _);
        let Some(env) = env.filter(|_| res.is_ok()) else {
            erro();
            return Ok(());
        };
        let feito = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |res, c| {
            let Some(c) = c.filter(|_| res.is_ok()) else {
                erro();
                return Ok(());
            };
            // saiu da página enquanto abria: fecha
            if !SITE.with(|s| s.borrow().aberta) {
                unsafe {
                    let _ = c.Close();
                }
                SITE.with(|s| s.borrow_mut().criando = false);
                return Ok(());
            }
            unsafe { configurar(&c)? };
            // SetBounds repinta na hora: nada emprestado enquanto isso
            SITE.with(|s| {
                let mut s = s.borrow_mut();
                s.ctl = Some(c.clone());
                s.criando = false;
            });
            unsafe {
                let mut r = RECT::default();
                let _ = GetClientRect(h, &mut r);
                let _ = c.SetBounds(r);
            }
            Ok(())
        }));
        unsafe { env.CreateCoreWebView2Controller(h, &feito) }
    }));
    let r = unsafe { CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), pc(&wz(&pasta.to_string_lossy())), &ICoreWebView2EnvironmentOptions::from(opts), &pronto) };
    if r.is_err() {
        erro();
    }
}
fn erro() {
    SITE.with(|s| {
        let mut s = s.borrow_mut();
        s.erro = true;
        s.criando = false;
    });
    rebuild();
}

/// o id do Steam Workshop num link (steam://url/CommunityFilePage/<id> ou filedetails/?id=<id>)
fn id_do_link(u: &str) -> Option<String> {
    let low = u.to_lowercase();
    let eh_steam = low.starts_with("steam://") || low.contains("steamcommunity.com/sharedfiles/filedetails") || low.contains("steamcommunity.com/workshop/filedetails");
    if !eh_steam {
        return None;
    }
    for marca in ["communityfilepage/", "?id=", "&id="] {
        if let Some(i) = low.find(marca) {
            let d: String = u[i + marca.len()..].chars().take_while(|c| c.is_ascii_digit()).collect();
            if d.len() >= 6 {
                return Some(d);
            }
        }
    }
    None
}
/// um papel escolhido no site: o Steam abre o item (para assinar) e o Shell espera o download
fn pedir(id: &str) {
    if comum::tem_arg("--teste-site") {
        // teste: não abre o Steam de verdade; o id vai para um arquivo
        let _ = std::fs::write("C:\\Users\\Public\\site-papeis-pedido.txt", id);
        PEDIDO.with(|p| *p.borrow_mut() = id.to_string());
        rebuild();
        return;
    }
    let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    set_setting("papel_dinamico_espera", &format!("{id}:{agora}"));
    let _ = comum::shell_open(&format!("steam://url/CommunityFilePage/{id}"), None);
    PEDIDO.with(|p| *p.borrow_mut() = id.to_string());
    rebuild();
}
fn uri_de(f: impl FnOnce(&mut PWSTR) -> Result<()>) -> Option<String> {
    let mut u = PWSTR::null();
    f(&mut u).ok()?;
    Some(webview2_com::take_pwstr(u))
}

unsafe fn configurar(c: &ICoreWebView2Controller) -> Result<()> {
    let w = c.CoreWebView2()?;
    if let Ok(s) = w.Settings() {
        let _ = s.SetIsStatusBarEnabled(false);
        let _ = s.SetAreDevToolsEnabled(false);
        let _ = s.SetIsZoomControlEnabled(false);
    }
    let mut tok = Default::default();
    // o "Subscribe in the Steam app" (steam://) e o link do Workshop: pegos aqui, não navegam
    let _ = w.add_NavigationStarting(
        &NavigationStartingEventHandler::create(Box::new(|_, args| {
            let Some(args) = args else { return Ok(()) };
            let Some(u) = uri_de(|p| unsafe { args.Uri(p) }) else { return Ok(()) };
            if let Some(id) = id_do_link(&u) {
                unsafe {
                    let _ = args.SetCancel(true);
                }
                pedir(&id);
            }
            Ok(())
        })),
        &mut tok,
    );
    // links que abririam outra janela: o do Steam vira pedido; os do site abrem aqui mesmo
    let w2 = w.clone();
    let _ = w.add_NewWindowRequested(
        &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let Some(u) = uri_de(|p| unsafe { args.Uri(p) }) else { return Ok(()) };
            unsafe {
                let _ = args.SetHandled(true);
            }
            if let Some(id) = id_do_link(&u) {
                pedir(&id);
            } else if u.contains("wallpaperengine.space") {
                unsafe {
                    let _ = w2.Navigate(pc(&wz(&u)));
                }
            } else {
                let _ = comum::shell_open(&u, None);
            }
            Ok(())
        })),
        &mut tok,
    );
    if comum::tem_arg("--teste-site") {
        // teste: a página de um papel e um clique no "Subscribe in the Steam app" depois que ela carregar
        let w3 = w.clone();
        let mut tok2 = Default::default();
        let _ = w.add_NavigationCompleted(
            &webview2_com::NavigationCompletedEventHandler::create(Box::new(move |_, _| {
                let js = wz("setTimeout(()=>{const a=document.querySelector('a[href^=\"steam://\"]'); if(a) a.click();}, 1500)");
                unsafe {
                    let _ = w3.ExecuteScript(pc(&js), None);
                }
                Ok(())
            })),
            &mut tok2,
        );
        let _ = w.Navigate(pc(&wz("https://www.wallpaperengine.space/wallpaper/luo-tianyi-christmas-snow")));
    } else {
        let _ = w.Navigate(pc(&wz(INICIO)));
    }
    let _ = c.SetIsVisible(true);
    Ok(())
}

#[cfg(test)]
mod testes {
    #[test]
    fn acha_o_id_nos_links_do_steam() {
        assert_eq!(super::id_do_link("steam://url/CommunityFilePage/3655429099").as_deref(), Some("3655429099"));
        assert_eq!(super::id_do_link("https://steamcommunity.com/sharedfiles/filedetails/?id=3655429099").as_deref(), Some("3655429099"));
        assert_eq!(super::id_do_link("https://www.wallpaperengine.space/wallpaper/x?id=123456"), None);
    }
}
