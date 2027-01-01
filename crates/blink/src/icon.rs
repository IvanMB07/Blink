//! Tray icon creation from the embedded `assets/icon/blink.ico`.
//!
//! The file is embedded with `include_bytes!` and turned into an `HICON` with
//! `CreateIconFromResourceEx`: no build script, no resource compiler, and the
//! release stays a single `blink.exe`.

use windows::core::PCWSTR;
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, LoadIconW, HICON, IDI_APPLICATION, LR_DEFAULTCOLOR, SM_CXSMICON,
};

use crate::ico;

const ICO: &[u8] = include_bytes!("../../../assets/icon/blink.ico");

/// Icon sized for the notification area at the system DPI. Falls back to the
/// stock application icon if the embedded file cannot be decoded.
pub unsafe fn tray_icon() -> HICON {
    let px = GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem()).max(16);
    ico::pick(ICO, px as u32)
        .and_then(|e| {
            // 0x0003_0000 is the required "version" for icon resource bits.
            CreateIconFromResourceEx(e.data, true, 0x0003_0000, px, px, LR_DEFAULTCOLOR).ok()
        })
        .or_else(|| LoadIconW(None, PCWSTR(IDI_APPLICATION.0)).ok())
        .unwrap_or_default()
}
