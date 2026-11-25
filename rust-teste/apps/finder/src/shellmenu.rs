//! A parte do src\menu\context_menu.cpp que fala com o shell: o menu de contexto do Windows (IContextMenu) dos itens
//! ou do fundo da pasta, verbos sem menu ("copy", "delete", "properties"...) e o objeto de interface (IDataObject,
//! IDropTarget) de vários itens. Diferença do C++: lá o menu do Windows é relido e redesenhado no visual do macOS
//! (1 669 linhas); aqui ele aparece como o próprio menu do Windows (TrackPopupMenu), como o comum::ctxmenu deste teste.
#![allow(dead_code)]

use std::ffi::c_void;

use comum::windows::core::*;
use comum::windows::Win32::Foundation::*;
use comum::windows::Win32::System::Com::CoTaskMemFree;
use comum::windows::Win32::UI::Shell::Common::*;
use comum::windows::Win32::UI::Shell::*;
use comum::windows::Win32::UI::WindowsAndMessaging::*;
use comum::{from_w, pc, wz, Global};

const ID_FIRST: u32 = 1;
const ID_LAST: u32 = 0x7FFF;

#[derive(Clone, Default, Debug)]
pub struct Resultado {
    /// um comando foi escolhido
    pub chosen: bool,
    /// escolheu Renomear: a janela dona faz a edição no lugar
    pub rename: bool,
    /// verbo canônico ("copy", "delete"...) quando a extensão informa
    pub verb: String,
    pub hr: HRESULT,
}

/// o menu aberto agora (para repassar WM_INITMENUPOPUP/WM_DRAWITEM/WM_MEASUREITEM/WM_MENUCHAR: submenus como "Enviar
/// para" e "Abrir com" só se preenchem assim)
static ATUAL: Global<Option<IContextMenu>> = Global::new(None);

unsafe fn pidl(p: &str) -> Option<*mut ITEMIDLIST> {
    let w = wz(p);
    let mut id: *mut ITEMIDLIST = std::ptr::null_mut();
    SHParseDisplayName(pc(&w), None, &mut id, 0, None).ok()?;
    Some(id)
}

/// IShellFolder::GetUIObjectOf de vários itens da mesma pasta
pub fn get_ui_object<T: Interface>(owner: HWND, paths: &[String]) -> Result<T> {
    if paths.is_empty() {
        return Err(E_INVALIDARG.into());
    }
    unsafe {
        let mut abs = Vec::new();
        let mut res: Result<T> = Err(E_FAIL.into());
        for p in paths {
            match pidl(p) {
                Some(id) => abs.push(id),
                None => {
                    for a in &abs {
                        CoTaskMemFree(Some(*a as *const c_void));
                    }
                    return Err(E_FAIL.into());
                }
            }
        }
        let mut child: *mut ITEMIDLIST = std::ptr::null_mut();
        if let Ok(parent) = SHBindToParent::<IShellFolder>(abs[0], Some(&mut child as *mut _ as *mut *mut ITEMIDLIST)) {
            let kids: Vec<*const ITEMIDLIST> = abs.iter().map(|a| ILFindLastID(*a) as *const ITEMIDLIST).collect();
            res = parent.GetUIObjectOf::<_, T>(owner, &kids, None);
        }
        for a in &abs {
            CoTaskMemFree(Some(*a as *const c_void));
        }
        res
    }
}
unsafe fn background_menu(owner: HWND, folder: &str) -> Result<IContextMenu> {
    let id = pidl(folder).ok_or(Error::from(E_FAIL))?;
    let sf: Result<IShellFolder> = SHBindToObject(None, id, None);
    CoTaskMemFree(Some(id as *const c_void));
    sf?.CreateViewObject(owner)
}
unsafe fn load(owner: HWND, folder: &str, paths: &[String], flags: u32) -> Option<(IContextMenu, HMENU)> {
    let cm: IContextMenu = if paths.is_empty() { background_menu(owner, folder).ok()? } else { get_ui_object(owner, paths).ok()? };
    let m = CreatePopupMenu().ok()?;
    if cm.QueryContextMenu(m, 0, ID_FIRST, ID_LAST, flags).is_err() {
        let _ = DestroyMenu(m);
        return None;
    }
    Some((cm, m))
}
fn verb_of(cm: &IContextMenu, cmd: u32) -> String {
    if !(ID_FIRST..=ID_LAST).contains(&cmd) {
        return String::new();
    }
    let mut v = [0u16; 256];
    unsafe {
        if cm.GetCommandString((cmd - ID_FIRST) as usize, GCS_VERBW, None, PSTR(v.as_mut_ptr() as *mut u8), 255).is_ok() {
            return from_w(&v).to_lowercase();
        }
    }
    String::new()
}
/// Executa um verbo canônico sem mostrar menu.
pub fn invoke_verb(owner: HWND, folder: &str, paths: &[String], verb: &str) -> HRESULT {
    unsafe {
        let Some((cm, m)) = load(owner, folder, paths, CMF_NORMAL | CMF_CANRENAME) else { return E_FAIL };
        let va = std::ffi::CString::new(verb).unwrap_or_default();
        let vw = wz(verb);
        let dir = wz(folder);
        let ici = CMINVOKECOMMANDINFOEX {
            cbSize: std::mem::size_of::<CMINVOKECOMMANDINFOEX>() as u32,
            fMask: crate::CMIC_MASK_UNICODE,
            hwnd: owner,
            lpVerb: PCSTR(va.as_ptr() as *const u8),
            lpVerbW: pc(&vw),
            lpDirectoryW: pc(&dir),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        let hr = match cm.InvokeCommand(&ici as *const _ as *const CMINVOKECOMMANDINFO) {
            Ok(()) => S_OK,
            Err(e) => e.code(),
        };
        let _ = DestroyMenu(m);
        hr
    }
}
/// Menu dos itens `paths` (da mesma pasta) ou, vazio, do fundo de `folder`. full = Shift (verbos estendidos).
pub fn show(owner: HWND, p: POINT, folder: &str, paths: &[String], full: bool) -> Resultado {
    let mut r = Resultado::default();
    unsafe {
        let flags = CMF_NORMAL | CMF_CANRENAME | if full { CMF_EXTENDEDVERBS } else { 0 };
        let Some((cm, m)) = load(owner, folder, paths, flags) else { return r };
        *ATUAL.get() = Some(cm.clone());
        let _ = SetForegroundWindow(owner);
        let cmd = TrackPopupMenuEx(m, (TPM_RETURNCMD | TPM_RIGHTBUTTON).0, p.x, p.y, owner, None).0 as u32;
        *ATUAL.get() = None;
        if cmd >= ID_FIRST && cmd <= ID_LAST {
            r.chosen = true;
            r.verb = verb_of(&cm, cmd);
            if r.verb == "rename" {
                r.rename = true; // a janela renomeia no lugar
            } else {
                let dir = wz(folder);
                let ici = CMINVOKECOMMANDINFOEX {
                    cbSize: std::mem::size_of::<CMINVOKECOMMANDINFOEX>() as u32,
                    fMask: crate::CMIC_MASK_UNICODE | CMIC_MASK_PTINVOKE,
                    hwnd: owner,
                    lpVerb: PCSTR((cmd - ID_FIRST) as usize as *const u8),
                    lpVerbW: PCWSTR((cmd - ID_FIRST) as usize as *const u16),
                    lpDirectoryW: pc(&dir),
                    nShow: SW_SHOWNORMAL.0,
                    ptInvoke: p,
                    ..Default::default()
                };
                r.hr = match cm.InvokeCommand(&ici as *const _ as *const CMINVOKECOMMANDINFO) {
                    Ok(()) => S_OK,
                    Err(e) => e.code(),
                };
            }
        }
        let _ = DestroyMenu(m);
    }
    r
}
/// repassa as mensagens de desenho dos submenus do Windows para o menu aberto
pub fn forward_owner_msg(m: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    let cm = ATUAL.get().clone()?;
    unsafe {
        if let Ok(c3) = cm.cast::<IContextMenu3>() {
            let mut r = LRESULT(0);
            if c3.HandleMenuMsg2(m, w, l, Some(&mut r)).is_ok() {
                return Some(r);
            }
        } else if let Ok(c2) = cm.cast::<IContextMenu2>() {
            if c2.HandleMenuMsg(m, w, l).is_ok() {
                return Some(LRESULT(0));
            }
        }
    }
    None
}
/// Abre os menus do Windows uma vez numa thread, para o primeiro clique direito não esperar as extensões carregarem.
pub fn warmup_async(folder: String, file: String) {
    std::thread::spawn(move || unsafe {
        let _ = comum::windows::Win32::System::Com::CoInitializeEx(None, comum::windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        if let Some((_, m)) = load(HWND::default(), &folder, &[], CMF_NORMAL) {
            let _ = DestroyMenu(m);
        }
        if !file.is_empty() {
            if let Some((_, m)) = load(HWND::default(), &folder, &[file], CMF_NORMAL) {
                let _ = DestroyMenu(m);
            }
        }
    });
}
