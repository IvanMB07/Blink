//! Blink resident shell (Win32). F2 session 1: single instance, tray icon,
//! empty centred panel, global hotkey. See docs/DECISIONS.md D3, D8, D9.
//!
//! Idle cost is a blocking `GetMessageW` loop: no timers, no polling.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod api;
#[cfg(windows)]
mod cache;
#[cfg(windows)]
mod clock;
#[cfg(windows)]
mod config;
#[cfg(windows)]
mod credentials;
#[cfg(windows)]
mod ico;
#[cfg(windows)]
mod icon;
#[cfg(windows)]
mod panel;
#[cfg(windows)]
mod startup;
#[cfg(windows)]
mod sync;
#[cfg(windows)]
mod tray;
#[cfg(windows)]
mod util;
#[cfg(windows)]
mod view;

#[cfg(windows)]
fn main() {
    unsafe { run() }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Blink only runs on Windows.");
}

#[cfg(windows)]
unsafe fn run() {
    use windows::core::w;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    use windows::Win32::UI::HiDpi::{
        SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        DispatchMessageW, GetMessageW, TranslateMessage, MB_ICONERROR, MB_ICONWARNING, MSG,
    };

    // Single instance. `Local\` = per logon session. An Err here is in
    // practice ACCESS_DENIED on a mutex made by an elevated instance, which
    // also means "already running". The handle is kept until process exit.
    let _mutex = match CreateMutexW(None, false, w!("Local\\Blink.SingleInstance.v1")) {
        Ok(h) if GetLastError() != ERROR_ALREADY_EXISTS => h,
        _ => return,
    };

    // Must precede any window creation. Ignore failure (already set).
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

    let hwnd = match panel::create() {
        Ok(h) => h,
        Err(e) => {
            util::message_box(&format!("Blink no pudo iniciarse: {e}"), MB_ICONERROR);
            return;
        }
    };
    tray::add(hwnd);
    let hotkey = config::load_hotkey().unwrap_or(blink_core::Hotkey::DEFAULT);
    if panel::register_hotkey(hwnd, hotkey).is_err() {
        let fallback = blink_core::Hotkey::DEFAULT;
        if hotkey == fallback || panel::register_hotkey(hwnd, fallback).is_err() {
            util::message_box(
                &format!(
                    "No se pudo registrar {} (otra aplicación lo usa). \
                     Blink sigue disponible desde el icono de la bandeja.",
                    hotkey.label()
                ),
                MB_ICONWARNING,
            );
        }
    }

    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}
