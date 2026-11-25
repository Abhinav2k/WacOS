//! dock.cpp (provisório)
#![allow(dead_code)]
use comum::windows::Win32::Foundation::*;
use comum::windows::Win32::Graphics::Gdi::HMONITOR;
pub fn hwnd() -> HWND { HWND::default() }
pub fn posicao() -> i32 { 0 }
pub fn monitor_handle() -> HMONITOR { HMONITOR::default() }
pub fn vidro() -> Option<RECT> { None }
pub fn reserved_height() -> i32 { 0 }
pub fn apply_theme() {}
pub fn update() {}
pub fn icons_changed() {}
pub fn app_icon_target(_h: HWND) -> RECT { RECT::default() }
