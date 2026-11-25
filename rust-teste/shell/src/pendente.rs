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
pub mod central {
    pub fn is_open() -> bool {
        false
    }
    pub fn toggle() {}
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
