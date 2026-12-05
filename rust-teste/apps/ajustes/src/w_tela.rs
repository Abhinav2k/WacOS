//! Telas: o que vinha do Configurações do Windows (Sistema > Tela): escala (DisplayConfig, os pedidos -3/-4 que o
//! próprio Configurações usa), HDR (cor avançada), Night Shift (Luz noturna, o estado no CloudStore) e rotação.
#![allow(dead_code)]

use comum::windows::core::*;
use comum::windows::Win32::Devices::Display::*;
use comum::windows::Win32::Foundation::*;
use comum::windows::Win32::Graphics::Gdi::*;
use comum::windows::Win32::System::Registry::HKEY_CURRENT_USER;
use comum::*;

use crate::modelo::*;
use crate::paginas::*;
use crate::w_comum as wc;
use crate::{rebuild, set_setting, setting};

/// o caminho da tela principal: (adaptador, fonte) e (adaptador, alvo)
fn principal() -> Option<(LUID, u32, LUID, u32)> {
    unsafe {
        let (mut np, mut nm) = (0u32, 0u32);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm).is_err() {
            return None;
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize];
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), None).is_err() {
            return None;
        }
        paths.truncate(np as usize);
        // a principal é a que está em (0,0); sem modo, a primeira
        let mut melhor = None;
        for p in &paths {
            let mi = p.sourceInfo.Anonymous.modeInfoIdx as usize;
            let em_zero = modes.get(mi).map(|m| m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE && m.Anonymous.sourceMode.position.x == 0 && m.Anonymous.sourceMode.position.y == 0).unwrap_or(false);
            let v = (p.sourceInfo.adapterId, p.sourceInfo.id, p.targetInfo.adapterId, p.targetInfo.id);
            if em_zero {
                return Some(v);
            }
            if melhor.is_none() {
                melhor = Some(v);
            }
        }
        melhor
    }
}

// ---- escala
pub const ESCALAS: [i32; 12] = [100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500];
#[repr(C)]
struct DpiGet {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    min_rel: i32,
    cur_rel: i32,
    max_rel: i32,
}
#[repr(C)]
struct DpiSet {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    rel: i32,
}
/// (índice atual, índice recomendado, índice máximo) em ESCALAS
pub fn escala() -> Option<(usize, usize, usize)> {
    let (ad, id, _, _) = principal()?;
    unsafe {
        let mut g = DpiGet { header: DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(-3), size: std::mem::size_of::<DpiGet>() as u32, adapterId: ad, id }, min_rel: 0, cur_rel: 0, max_rel: 0 };
        if DisplayConfigGetDeviceInfo(&mut g.header) != 0 {
            return None;
        }
        let rec = g.min_rel.unsigned_abs() as i32;
        let cur = (rec + g.cur_rel).clamp(0, ESCALAS.len() as i32 - 1);
        let max = (rec + g.max_rel).clamp(0, ESCALAS.len() as i32 - 1);
        Some((cur as usize, rec as usize, max as usize))
    }
}
pub fn set_escala(idx: usize) -> bool {
    let Some((ad, id, _, _)) = principal() else { return false };
    let Some((_, rec, max)) = escala() else { return false };
    let idx = idx.min(max);
    unsafe {
        let s = DpiSet { header: DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(-4), size: std::mem::size_of::<DpiSet>() as u32, adapterId: ad, id }, rel: idx as i32 - rec as i32 };
        DisplayConfigSetDeviceInfo(&s.header) == 0
    }
}

// ---- HDR
/// (aceita HDR, ligado)
pub fn hdr() -> Option<(bool, bool)> {
    let (_, _, ad, id) = principal()?;
    unsafe {
        let mut g = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO { header: DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO, size: std::mem::size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>() as u32, adapterId: ad, id }, ..Default::default() };
        if DisplayConfigGetDeviceInfo(&mut g.header) != 0 {
            return None;
        }
        let v = g.Anonymous.value;
        Some((v & 1 != 0 && v & 8 == 0, v & 2 != 0))
    }
}
pub fn set_hdr(on: bool) -> bool {
    let Some((_, _, ad, id)) = principal() else { return false };
    unsafe {
        let mut s = DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE { header: DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_SET_ADVANCED_COLOR_STATE, size: std::mem::size_of::<DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE>() as u32, adapterId: ad, id }, ..Default::default() };
        s.Anonymous.value = on as u32;
        DisplayConfigSetDeviceInfo(&s.header) == 0
    }
}

// ---- Night Shift (Luz noturna do Windows)
pub const NL_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\CloudStore\\Store\\DefaultAccount\\Current\\default$windows.data.bluelightreduction.bluelightreductionstate\\windows.data.bluelightreduction.bluelightreductionstate";
pub fn luz_noturna() -> Option<bool> {
    let d = wc::binary(HKEY_CURRENT_USER, NL_KEY, "Data")?;
    if d.len() < 24 || d[0] != 0x43 || d[1] != 0x42 {
        return None;
    }
    Some(d[18] == 0x15)
}
/// o mesmo que o Configurações grava: o tamanho do bloco interno (byte 18) passa de 0x13 para 0x15 com o campo
/// "10 00" no índice 23, e o carimbo de hora (bytes 10 a 14, varint de 5 bytes) muda para o Windows reler
pub fn set_luz_noturna(on: bool) -> bool {
    let Some(mut d) = wc::binary(HKEY_CURRENT_USER, NL_KEY, "Data") else { return false };
    if d.len() < 24 || d[0] != 0x43 || d[1] != 0x42 || (d[18] != 0x13 && d[18] != 0x15) {
        return false;
    }
    let ligada = d[18] == 0x15;
    if on && !ligada {
        d[18] = 0x15;
        d.splice(23..23, [0x10u8, 0x00]);
    } else if !on && ligada {
        if d[23] != 0x10 || d[24] != 0x00 {
            return false;
        }
        d[18] = 0x13;
        d.drain(23..25);
    }
    // carimbo: segundos desde 1970 em varint (7 bits por byte, o último sem o bit alto), 5 bytes
    if d[9] == 0x06 {
        let mut t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|x| x.as_secs()).unwrap_or(0);
        for k in 0..5 {
            let b = (t & 0x7F) as u8;
            t >>= 7;
            d[10 + k] = if k < 4 { b | 0x80 } else { b };
        }
    }
    wc::set_binary(HKEY_CURRENT_USER, NL_KEY, "Data", &d)
}

// ---- rotação
fn dm_atual() -> (Vec<u16>, DEVMODEW) {
    let mut nome = Vec::new();
    unsafe {
        let mut dd = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        let mut k = 0;
        while EnumDisplayDevicesW(PCWSTR::null(), k, &mut dd, 0).as_bool() {
            k += 1;
            if dd.StateFlags & DISPLAY_DEVICE_PRIMARY_DEVICE != 0 {
                nome = dd.DeviceName.to_vec();
                break;
            }
        }
        let mut dm = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
        let p = if nome.is_empty() { PCWSTR::null() } else { PCWSTR(nome.as_ptr()) };
        let _ = EnumDisplaySettingsW(p, ENUM_CURRENT_SETTINGS, &mut dm);
        (nome, dm)
    }
}
/// 0 normal, 1 90°, 2 180°, 3 270°
pub fn rotacao() -> i32 {
    let (_, dm) = dm_atual();
    unsafe { dm.Anonymous1.Anonymous2.dmDisplayOrientation.0 as i32 }
}
pub fn set_rotacao(r: i32) -> bool {
    let (nome, mut dm) = dm_atual();
    unsafe {
        let cur = dm.Anonymous1.Anonymous2.dmDisplayOrientation.0 as i32;
        if cur == r {
            return true;
        }
        if (cur % 2) != (r % 2) {
            std::mem::swap(&mut dm.dmPelsWidth, &mut dm.dmPelsHeight);
        }
        dm.Anonymous1.Anonymous2.dmDisplayOrientation = DEVMODE_DISPLAY_ORIENTATION(r as u32);
        dm.dmFields = DM_DISPLAYORIENTATION | DM_PELSWIDTH | DM_PELSHEIGHT;
        let p = if nome.is_empty() { PCWSTR::null() } else { PCWSTR(nome.as_ptr()) };
        ChangeDisplaySettingsExW(p, Some(&dm), None, CDS_UPDATEREGISTRY, None) == DISP_CHANGE_SUCCESSFUL
    }
}

/// as linhas novas da página Telas (embaixo da resolução e do brilho)
pub fn linhas() -> Vec<Group> {
    let mut gs = Vec::new();
    let mut rows = Vec::new();
    if let Some((_, rec, max)) = escala() {
        let opts: Vec<String> = ESCALAS[..=max].iter().enumerate().map(|(i, v)| if i == rec { cf!(tr("%d%% (recomendado)"), *v) } else { format!("{v}%") }).collect();
        rows.push(popup_v("Escala", opts, || escala().map(|x| x.0 as i32).unwrap_or(0), |i| {
            set_escala(i.max(0) as usize);
            rebuild();
        }));
    }
    rows.push(popup("Rotação", &["Padrão", "90°", "180°", "270°"], rotacao, |i| {
        let antes = rotacao();
        if i == antes || !wc::confirma("Girar a tela?", "A imagem da tela vai girar. Se não der para usar a tela assim, espere ou aperte Enter: a rotação anterior volta.") {
            rebuild();
            return;
        }
        if set_rotacao(i) && !wc::confirma("Manter esta rotação?", "Escolha Sim para manter a tela girada. Não (ou Enter) volta a rotação anterior.") {
            set_rotacao(antes);
        }
        rebuild();
    }));
    gs.push(g0(rows));
    let mut cor = Vec::new();
    if let Some((aceita, _)) = hdr() {
        if aceita {
            cor.push(toggle("Alto Alcance Dinâmico (HDR)", || hdr().map(|x| x.1).unwrap_or(false), |on| {
                set_hdr(on);
                rebuild();
            }, "Mostra mais brilho e cores em vídeos, jogos e apps com HDR."));
        }
    }
    if luz_noturna().is_some() {
        cor.push(toggle("Night Shift", || luz_noturna().unwrap_or(false), |on| {
            set_luz_noturna(on);
            rebuild();
        }, "Cores mais quentes na tela para diminuir a luz azul à noite."));
        cor.push(wc::so_windows("Agendar e intensidade do Night Shift", "ms-settings:nightlight", ""));
    }
    if !cor.is_empty() {
        gs.push(g(cor, "Cor", ""));
    }
    gs.push(g(vec![
        wc::so_windows("Várias telas e organização", "ms-settings:display", "Duplicar, estender ou organizar as telas"),
        wc::so_windows("Gráficos", "ms-settings:display-advancedgraphics", "Placa de vídeo por app, HDR automático, otimizações para jogos em janela"),
        wc::so_windows("Perfil de cor", "ms-settings:display-advanced", "Informações da tela e perfil de cor"),
    ], "Avançado", ""));
    let _ = (setting, set_setting);
    gs
}
