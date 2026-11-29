//! Porte de src\comum\temperatura.h: a unidade da temperatura (issues #247 e #264), ajustes.txt temperatura=auto|c|f.
//! Automático segue a região do Windows, como o Mac: sistema de medidas dos EUA (LOCALE_IMEASURE = 1) em Fahrenheit,
//! o resto em Celsius. A previsão continua vindo e ficando guardada em Celsius; só o número mostrado muda.

use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_IMEASURE, LOCALE_RETURN_NUMBER};

pub fn fahrenheit(ajuste: &str) -> bool {
    match ajuste {
        "f" => true,
        "c" => false,
        _ => unsafe {
            // LOCALE_RETURN_NUMBER: o número vem nos 2 primeiros u16 do buffer
            let mut b = [0u16; 2];
            if GetLocaleInfoEx(windows::core::PCWSTR::null(), LOCALE_IMEASURE | LOCALE_RETURN_NUMBER, Some(&mut b)) == 0 {
                return false;
            }
            (b[0] as u32 | (b[1] as u32) << 16) == 1
        },
    }
}

pub fn mostra(celsius: f32, f: bool) -> f32 {
    if f {
        celsius * 9.0 / 5.0 + 32.0
    } else {
        celsius
    }
}
