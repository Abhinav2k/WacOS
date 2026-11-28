//! Porte de src\comum\fonte_cjk.h: a reserva de fontes para coreano, japonês e chinês em todo formato de texto.

use windows::core::{Interface, PCWSTR};
use windows::Win32::Graphics::DirectWrite::*;

use crate::{pc, wz, Global};

static FALLBACK: Global<Option<Option<IDWriteFontFallback>>> = Global::new(None);

fn prefs() -> (String, String) {
    let m = crate::ajustes::ler_padrao();
    let lang: String = m.get("idioma").map(|s| s.chars().take(2).collect()).unwrap_or_default();
    let font = m.get("fonte_cjk").cloned().unwrap_or_default();
    (lang, font)
}

unsafe fn criar(f: &IDWriteFactory) -> Option<IDWriteFontFallback> {
    let f2: IDWriteFactory2 = f.cast().ok()?;
    let b = f2.CreateFontFallbackBuilder().ok()?;
    let (lang, font) = prefs();
    let (ko, ja, zh) = (lang == "ko", lang == "ja", lang == "zh");
    let chain = |v: &[&str], mine: bool| -> Vec<Vec<u16>> {
        let mut out: Vec<Vec<u16>> = Vec::new();
        if mine && !font.is_empty() {
            out.push(wz(&font));
        }
        out.extend(v.iter().map(|s| wz(s)));
        out
    };
    let kr = chain(&["Apple SD Gothic Neo", "Pretendard", "Pretendard Variable", "Noto Sans KR", "Malgun Gothic"], ko || (!ja && !zh));
    let jp = chain(&["Hiragino Sans", "Hiragino Kaku Gothic ProN", "Noto Sans JP", "Yu Gothic UI", "Meiryo UI"], ja);
    let cn = chain(&["PingFang SC", "Noto Sans SC", "Microsoft YaHei UI"], zh);
    let ptrs = |v: &Vec<Vec<u16>>| -> Vec<*const u16> { v.iter().map(|x| x.as_ptr()).collect() };
    let r = |a: u32, b: u32| DWRITE_UNICODE_RANGE { first: a, last: b };
    let hangul = [r(0x1100, 0x11FF), r(0x3130, 0x318F), r(0xA960, 0xA97F), r(0xAC00, 0xD7AF), r(0xD7B0, 0xD7FF), r(0xFFA0, 0xFFDC)];
    let kana = [r(0x3040, 0x30FF), r(0x31F0, 0x31FF), r(0xFF66, 0xFF9F)];
    let han = [r(0x3000, 0x303F), r(0x3400, 0x4DBF), r(0x4E00, 0x9FFF), r(0xF900, 0xFAFF), r(0xFF00, 0xFF65), r(0xFFE0, 0xFFEF)];
    // sem idioma no mapeamento (issue #234): o DirectWrite só usa um mapeamento com idioma quando o texto tem esse mesmo
    // idioma, e os formatos de texto são criados com "pt-br"/"": as listas daqui eram ignoradas em quase todas as janelas.
    // A escolha do idioma já foi feita acima (qual lista vai para o han).
    let _ = b.AddMapping(&hangul, &ptrs(&kr), None, PCWSTR::null(), PCWSTR::null(), 1.0);
    let _ = b.AddMapping(&kana, &ptrs(&jp), None, PCWSTR::null(), PCWSTR::null(), 1.0);
    if ko {
        let _ = b.AddMapping(&han, &ptrs(&kr), None, PCWSTR::null(), PCWSTR::null(), 1.0);
    } else if ja {
        let _ = b.AddMapping(&han, &ptrs(&jp), None, PCWSTR::null(), PCWSTR::null(), 1.0);
    } else if zh {
        let _ = b.AddMapping(&han, &ptrs(&cn), None, PCWSTR::null(), PCWSTR::null(), 1.0);
    }
    if let Ok(sys) = f2.GetSystemFontFallback() {
        let _ = b.AddMappings(&sys);
    }
    b.CreateFontFallback().ok()
}

pub fn apply(f: &IDWriteFactory, tf: &IDWriteTextFormat) {
    unsafe {
        let fb = FALLBACK.get().get_or_insert_with(|| criar(f));
        if let Some(fb) = fb {
            if let Ok(t1) = tf.cast::<IDWriteTextFormat1>() {
                let _ = t1.SetFontFallback(&*fb);
            }
        }
    }
}

/// factory->CreateTextFormat(...) com a reserva CJK
pub fn format(f: &IDWriteFactory, family: &str, weight: DWRITE_FONT_WEIGHT, style: DWRITE_FONT_STYLE, size: f32, locale: &str) -> Option<IDWriteTextFormat> {
    let fam = wz(family);
    let loc = wz(locale);
    unsafe {
        let tf = f.CreateTextFormat(pc(&fam), None, weight, style, DWRITE_FONT_STRETCH_NORMAL, size, pc(&loc)).ok()?;
        apply(f, &tf);
        Some(tf)
    }
}
