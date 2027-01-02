//! Small Win32 helpers.

use windows::core::PCWSTR;
use windows::Win32::Foundation::HGLOBAL;
use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MESSAGEBOX_STYLE, SW_SHOWNORMAL};

/// UTF-16, NUL-terminated.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Copies `s` into a fixed buffer, truncating and always NUL-terminating.
pub fn copy_wide(dst: &mut [u16], s: &str) {
    let mut n = 0;
    for (i, c) in s
        .encode_utf16()
        .take(dst.len().saturating_sub(1))
        .enumerate()
    {
        dst[i] = c;
        n = i + 1;
    }
    if let Some(slot) = dst.get_mut(n) {
        *slot = 0;
    }
}

pub fn message_box(text: &str, style: MESSAGEBOX_STYLE) {
    let (t, c) = (wide(text), wide("Blink"));
    unsafe {
        MessageBoxW(None, PCWSTR(t.as_ptr()), PCWSTR(c.as_ptr()), style);
    }
}

/// Opens an http(s) URL in the user's default browser.
pub fn open_url(url: &str) {
    let url = wide(url);
    unsafe {
        let _ = ShellExecuteW(
            None,
            windows::core::w!("open"),
            PCWSTR(url.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
}

/// Text currently on the clipboard, if any. Used by custom-drawn inputs.
pub unsafe fn clipboard_text() -> Option<String> {
    const CF_UNICODETEXT: u32 = 13;
    if OpenClipboard(None).is_err() {
        return None;
    }
    let result = (|| {
        let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
        let ptr = GlobalLock(HGLOBAL(handle.0)) as *const u16;
        if ptr.is_null() {
            return None;
        }
        let mut len = 0usize;
        while *ptr.add(len) != 0 {
            len += 1;
        }
        let text = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
        let _ = GlobalUnlock(HGLOBAL(handle.0));
        Some(text)
    })();
    let _ = CloseClipboard();
    result
}
