//! Módulos do Shell ainda não portados: só a interface que os portados usam, sem efeito. Cada um sai daqui quando o
//! porte dele entra (ver PORTE.md).
#![allow(dead_code, unused_variables)]

pub mod palco {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn stop() {}
    pub fn recupera() {}
    pub fn sync() {}
    pub fn estacionada(h: HWND) -> bool {
        false
    }

    /// Organizador Visual ligado
    pub fn on() -> bool {
        crate::shell::setting("organizador", "0") == "1"
    }
    pub fn toggle() {}
}
pub mod progresso {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn create(hi: HINSTANCE) -> bool {
        true
    }
    pub fn stop() {}

    use comum::windows::Win32::Foundation::HWND;
    pub fn owns(h: HWND) -> bool {
        false
    }
}
pub mod genio {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn create(hi: HINSTANCE) -> bool {
        true
    }
    pub fn stop() {}
    pub fn on_min_rect(h: HWND, r: &mut RECT) -> bool {
        false
    }

    use comum::windows::Win32::Foundation::{HWND, RECT};
    pub fn restore(h: HWND, de: RECT) -> bool {
        false
    }
    pub fn busy(h: HWND) -> bool {
        false
    }
    /// 0 parado, 1 minimizando, 2 restaurando
    pub fn phase(h: HWND) -> i32 {
        0
    }
}
pub mod revelar {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn start() {}
    pub fn stop() {}
    pub fn foreground(h: HWND) {}

    use comum::windows::Win32::Foundation::HWND;
    pub fn owns(h: HWND) -> bool {
        false
    }
}
pub mod missioncontrol {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn create(hi: HINSTANCE) -> bool {
        true
    }
    pub fn warm() {}

    pub fn toggle() {}
    pub fn toggle_app(id: &str, nome: &str) {}
    pub fn is_open() -> bool {
        false
    }
}
pub mod pilhas {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    use comum::windows::Win32::Foundation::POINT;
    /// os primeiros arquivos de Downloads na ordem escolhida (a pilha no Dock)
    pub fn recentes(max: usize) -> Vec<String> {
        crate::dock::latest_downloads(max)
    }
    pub fn show(p: POINT) {}
    pub fn show_apps(p: POINT) {}
    pub fn menu(p: POINT) {}
    pub fn is_open() -> bool {
        false
    }
}
pub mod atalhos {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    use comum::windows::Win32::Foundation::HWND;
    #[derive(Clone, Default)]
    pub struct Item {
        pub title: String,
        pub path: String,
        pub args: String,
        pub dir: String,
        pub recent: bool,
    }
    #[derive(Clone, Default)]
    pub struct Media {
        pub has: bool,
        pub playing: bool,
        pub can_next: bool,
        pub can_prev: bool,
        pub title: String,
        pub artist: String,
    }
    pub fn tasks(exe: &str) -> Vec<Item> {
        Vec::new()
    }
    pub fn recent(aumid: &str, exe: &str, max: usize) -> Vec<Item> {
        Vec::new()
    }
    pub fn aumid_of(h: HWND) -> String {
        String::new()
    }
    pub fn run(it: &Item) {}
    pub fn media_of(exe: &str, aumid: &str) -> Media {
        Media::default()
    }
    pub fn media_command(exe: &str, aumid: &str, cmd: i32) {}
}
pub mod seletor {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn create(hi: HINSTANCE) -> bool {
        true
    }
    pub fn step(dir: i32) {}
    pub fn key(vk: u32) {}
    pub fn release() {}

    pub fn icons_changed() {}
}
pub mod voz {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn ouvindo() -> bool {
        false
    }
    pub fn ouvir(h: comum::windows::Win32::Foundation::HWND) {}
    pub fn parar() {}
}
pub mod quicklook {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn close() {}

    pub fn toggle(path: &str) {}
}
pub mod som {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn create(hi: HINSTANCE) -> bool {
        true
    }
    /// tecla de volume/mudo (fino: Shift+Alt, quartos de passo)
    pub fn key(vk: u32, fino: bool) {}

    use comum::windows::Win32::Foundation::RECT;
    pub fn is_open() -> bool {
        false
    }
    pub fn hud_lit() -> bool {
        false
    }
    pub fn toggle(icone: RECT) {}
}
pub mod siri {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn aberta() -> bool {
        false
    }
    /// um serviço de IA escolhido nos Ajustes
    pub fn pronta() -> bool {
        !crate::shell::setting("siri_servico", "").is_empty()
    }
    pub fn abrir(voz: bool) {}
    pub fn perguntar(q: &str) {}
}
pub mod sobre {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn create(hi: HINSTANCE) -> bool {
        true
    }

    pub fn show() {}
}
pub mod alertas {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn create(hi: HINSTANCE) -> bool {
        true
    }
    pub fn stop() {}

    pub fn confirm(titulo: &str, texto: &str, botao: &str, ok: Box<dyn FnOnce()>, icone: &str) {}
}
pub mod bloqueio {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn stop() {}
    /// saiu/caiu com a tela travada: o Windows bloqueia de verdade
    pub fn fallback() {}
    pub fn watchdog(args: &[String]) -> bool {
        false
    }

    pub fn lock() {}
    pub fn active() -> bool {
        false
    }
}
pub mod tela_cheia {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    /// app em tela cheia no monitor principal ou Windows em "não incomodar" (main.cpp NaoIncomodar)
    pub fn nao_incomodar() -> bool {
        crate::principal::nao_incomodar(Default::default())
    }
}
pub mod widgets {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn create(hi: HINSTANCE) -> bool {
        true
    }
    pub fn settings_changed() {}

    use comum::windows::Win32::Foundation::POINT;
    /// "Editar Widgets…" da mesa
    pub fn edit_menu(p: POINT) {}
}
pub mod jogo {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn start() {}
    pub fn reload() {}
    pub fn foreground(h: HWND) {}

    /// um jogo em tela cheia aberto agora
    pub fn ativo() -> bool {
        false
    }
    use comum::windows::Win32::UI::Accessibility::WINEVENTPROC;
    /// gancho de EVENT_OBJECT_LOCATIONCHANGE que sai durante o modo jogo
    pub fn gancho_posicao(f: unsafe extern "system" fn(comum::windows::Win32::UI::Accessibility::HWINEVENTHOOK, u32, comum::windows::Win32::Foundation::HWND, i32, i32, u32, u32), flags: u32) {
        let _: WINEVENTPROC = Some(f);
    }
}
pub mod menus {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn start() {}
    pub fn stop() {}
}
pub mod dialogs {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn start() {}
    pub fn stop() {}
}
pub mod janelas {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn start() {}
    pub fn stop() {}
    pub fn manter_ao_reiniciar() {}
}
pub mod encaixe {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn start() {}
    pub fn stop() {}
    /// Win+←/→: metade da tela
    pub fn half(h: HWND, direita: bool) {}
}
pub mod memoria {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn start() {}
    pub fn stop() {}
}
pub mod barras {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn stop() {}
}
pub mod sombras {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn start() {}
    pub fn stop() {}
}
pub mod ponteiro {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn start() {}
    pub fn stop() {}
    pub fn tema_leopard(on: bool) {}
}
pub mod dashboard {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn toggle() {}
}
pub mod espacos {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn toggle() {}
}
pub mod tempo {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn enter() {}
}
pub mod atualizacao {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn start(msg: HWND) {}
    pub fn handle(m: u32) -> bool {
        false
    }
}
pub mod instalados {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn start() {}
}
pub mod indice {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn start() {}
}
pub mod cantos {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn start() {}
}
pub mod brilho {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn start() {}
}
pub mod notarapida {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn create(hi: HINSTANCE) -> bool {
        true
    }
}
pub mod pastas {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn start() {}
    pub fn stop() {}
}
pub mod limites {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn start() {}
    pub fn stop() {}
    /// maximizada por cima da barra/do Dock (issue #24)
    pub fn maximizada(h: HWND) {}
}
pub mod boot {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    pub fn show(hi: HINSTANCE) {}
    pub fn progress(f: f32) {}
    pub fn done() {}
}
pub mod migrar {
    #[allow(unused_imports)]
    use comum::windows::Win32::Foundation::*;
    /// nome velho (SequoiaShell.exe): o WacOSShell.exe ao lado assume
    pub fn trocar_pelo_novo() -> bool {
        false
    }
    pub fn registro() {}
}
