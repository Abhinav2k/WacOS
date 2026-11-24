//! Menu de contexto (src\menu\context_menu.h). ESTE TESTE usa o menu do próprio Windows (TrackPopupMenu) com
//! a mesma interface (Item, Dot, ShowItems...): o menu desenhado no estilo macOS (1 765 linhas em C++) ainda não
//! foi portado. O resto do app não muda quando ele for.

use windows::core::PCWSTR;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::{pc, wz, Global};

#[derive(Clone, Default, Debug)]
pub struct Dot {
    pub id: i32,
    pub rgb: u32,
    pub on: bool,
}

pub const SWATCH_AUTO: u32 = 0xFE000000;

#[derive(Clone, Default, Debug)]
pub struct Item {
    pub label: String,
    pub id: i32,
    pub checked: bool,
    pub disabled: bool,
    pub separator: bool,
    pub shortcut: String,
    pub sub: Vec<Item>,
    pub icon: u16,
    pub dots: Vec<Dot>,
    pub swatch: u32,
    pub img_px: Vec<u8>,
    pub img: u32,
}

impl Item {
    pub fn new(label: impl Into<String>, id: i32) -> Self {
        Item { label: label.into(), id, ..Default::default() }
    }
    pub fn sep() -> Self {
        Item { separator: true, ..Default::default() }
    }
    pub fn checked(mut self, c: bool) -> Self {
        self.checked = c;
        self
    }
    pub fn disabled(mut self, d: bool) -> Self {
        self.disabled = d;
        self
    }
    pub fn shortcut(mut self, s: impl Into<String>) -> Self {
        self.shortcut = s.into();
        self
    }
    pub fn sub(mut self, s: Vec<Item>) -> Self {
        self.sub = s;
        self
    }
    pub fn icon(mut self, i: u16) -> Self {
        self.icon = i;
        self
    }
}

#[derive(Clone, Copy, Default)]
pub struct Glass {
    pub liquid: bool,
    pub golden: bool,
    pub leopard: bool,
}

#[derive(Clone, Default, Debug)]
pub struct Resultado {
    pub chosen: bool,
    pub rename: bool,
    pub verb: String,
    pub hr: i32,
    pub extra: i32,
}

static ABERTO: Global<bool> = Global::new(false);

pub fn init() {}
pub fn set_glass(_g: Glass) {}
pub fn plain_next() {}
pub fn above_next() {}
pub fn is_open() -> bool {
    *ABERTO.get()
}
pub fn close() {
    unsafe {
        let _ = EndMenu();
    }
}
pub fn forward_owner_msg(_m: u32, _w: WPARAM, _l: LPARAM) -> Option<LRESULT> {
    None
}

unsafe fn montar(m: HMENU, items: &[Item]) {
    for it in items {
        if it.separator {
            let _ = AppendMenuW(m, MF_SEPARATOR, 0, PCWSTR::null());
            continue;
        }
        if !it.dots.is_empty() {
            for d in &it.dots {
                let t = wz(&format!("● #{:06X}", d.rgb & 0xFFFFFF));
                let f = MF_STRING | if d.on { MF_CHECKED } else { MF_UNCHECKED };
                let _ = AppendMenuW(m, f, d.id as usize, pc(&t));
            }
            continue;
        }
        let mut txt = it.label.replace('&', "&&");
        if !it.shortcut.is_empty() {
            txt.push('\t');
            txt.push_str(&it.shortcut);
        }
        let t = wz(&txt);
        let mut f = MF_STRING;
        if it.checked {
            f |= MF_CHECKED;
        }
        if it.disabled {
            f |= MF_GRAYED;
        }
        if !it.sub.is_empty() {
            if let Ok(s) = CreatePopupMenu() {
                montar(s, &it.sub);
                let _ = AppendMenuW(m, f | MF_POPUP, s.0 as usize, pc(&t));
            }
        } else {
            let _ = AppendMenuW(m, f, it.id as usize, pc(&t));
        }
    }
}

/// Menu com itens do próprio app. Devolve o id escolhido ou 0.
pub fn show_items(owner: HWND, p: POINT, items: &[Item]) -> i32 {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return 0 };
        montar(m, items);
        *ABERTO.get() = true;
        let _ = SetForegroundWindow(owner);
        let r = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, owner, None);
        *ABERTO.get() = false;
        let _ = DestroyMenu(m);
        r.0
    }
}
