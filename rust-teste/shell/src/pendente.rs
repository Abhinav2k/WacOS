//! Módulos do Shell ainda não portados: só a interface que os portados usam, sem efeito. Cada um sai daqui quando o
//! porte dele entra (ver PORTE.md).
#![allow(dead_code, unused_variables)]

pub mod mesa {
    use comum::windows::Win32::Foundation::HWND;
    /// a cor média da faixa de cima (ou de baixo) do papel de parede que a mesa desenhou
    pub fn top_color(faixa: i32, baixo: bool) -> Option<(f32, f32, f32)> {
        None
    }
    pub fn is_desk_class(cls: &str) -> bool {
        cls == "Progman" || cls == "WorkerW" || cls == "ShellMesa"
    }
    pub fn standalone() -> bool {
        false
    }
    pub fn need_explorer(aumid: &str) {}
    pub fn hwnd() -> HWND {
        HWND::default()
    }
    /// Win+tecla pelo Shell (Win+D: mostrar a mesa)
    pub fn win_key(k: u16) {}
}
pub mod palco {
    /// Organizador Visual ligado
    pub fn on() -> bool {
        crate::shell::setting("organizador", "0") == "1"
    }
    pub fn toggle() {}
}
pub mod progresso {
    use comum::windows::Win32::Foundation::HWND;
    pub fn owns(h: HWND) -> bool {
        false
    }
}
pub mod genio {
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
    use comum::windows::Win32::Foundation::HWND;
    pub fn owns(h: HWND) -> bool {
        false
    }
}
pub mod missioncontrol {
    pub fn toggle() {}
    pub fn toggle_app(id: &str, nome: &str) {}
    pub fn is_open() -> bool {
        false
    }
}
pub mod pilhas {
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
    pub fn icons_changed() {}
}
pub mod launchpad {
    pub fn icons_changed() {}
    pub fn is_open() -> bool {
        false
    }
    pub fn toggle() {}
}
pub mod notificacoes {
    /// notificação do Windows (só o necessário para o badge do Dock)
    #[derive(Clone, Default)]
    pub struct Brief {
        pub aumid: String,
        pub app: String,
        pub time: i64,
    }
    pub fn recentes() -> Vec<Brief> {
        Vec::new()
    }
    pub fn icons_changed() {}
    pub fn is_open() -> bool {
        false
    }
    pub fn banner_visible() -> bool {
        false
    }
    pub fn toggle() {}
}
pub mod som {
    use comum::windows::Win32::Foundation::RECT;
    pub fn is_open() -> bool {
        false
    }
    pub fn hud_lit() -> bool {
        false
    }
    pub fn toggle(icone: RECT) {}
}
pub mod spotlight {
    pub fn is_open() -> bool {
        false
    }
    pub fn toggle() {}
}
pub mod siri {
    pub fn aberta() -> bool {
        false
    }
    /// um serviço de IA escolhido nos Ajustes
    pub fn pronta() -> bool {
        !crate::shell::setting("siri_servico", "").is_empty()
    }
    pub fn abrir(voz: bool) {}
}
pub mod ilha {
    /// microfone (1) / câmera (2) em uso
    pub fn privacidade() -> i32 {
        crate::tray::privacy_bits()
    }
    pub fn privacidade_mudou() {}
    /// aviso de brilho (0..100) na Ilha
    pub fn brilho(pct: i32) {}
}
pub mod sobre {
    pub fn show() {}
}
pub mod alertas {
    pub fn confirm(titulo: &str, texto: &str, botao: &str, ok: Box<dyn FnOnce()>, icone: &str) {}
}
pub mod bloqueio {
    pub fn lock() {}
    pub fn active() -> bool {
        false
    }
}
