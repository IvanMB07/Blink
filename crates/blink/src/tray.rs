//! Notification-area icon and its context menu.
//!
//! Legacy callback mode (no `NOTIFYICON_VERSION_4`): `lParam` carries the
//! mouse message itself. Simple and unambiguous; keyboard activation of the
//! icon can be added in F6 with version 4.

use std::cell::Cell;
use std::mem::size_of;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, PostMessageW, SetForegroundWindow,
    TrackPopupMenu, HICON, MF_SEPARATOR, MF_STRING, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP,
    WM_NULL,
};

use crate::{icon, util};

pub const WM_TRAY: u32 = WM_APP + 1;
const TRAY_UID: u32 = 1;

const ID_OPEN: usize = 1001;
const ID_SETTINGS: usize = 1002;
const ID_QUIT: usize = 1003;
const ID_REFRESH: usize = 1004;

pub enum MenuCmd {
    Open,
    Settings,
    Refresh,
    Quit,
}

thread_local! {
    static ICON: Cell<Option<HICON>> = const { Cell::new(None) };
}

fn nid(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_UID,
        ..Default::default()
    }
}

/// Adds the icon. Also used to re-add it after Explorer restarts.
pub unsafe fn add(hwnd: HWND) -> bool {
    let hicon = ICON.get().unwrap_or_else(|| {
        let i = icon::tray_icon();
        ICON.set(Some(i));
        i
    });
    let mut d = nid(hwnd);
    d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    d.uCallbackMessage = WM_TRAY;
    d.hIcon = hicon;
    util::copy_wide(&mut d.szTip, "Blink");
    Shell_NotifyIconW(NIM_ADD, &d).as_bool()
}

pub unsafe fn remove(hwnd: HWND) {
    let d = nid(hwnd);
    let _ = Shell_NotifyIconW(NIM_DELETE, &d);
}

/// Shows the context menu at the cursor and returns the chosen command.
pub unsafe fn show_menu(hwnd: HWND) -> Option<MenuCmd> {
    let menu = CreatePopupMenu().ok()?;
    let _ = AppendMenuW(menu, MF_STRING, ID_OPEN, w!("Abrir"));
    let _ = AppendMenuW(menu, MF_STRING, ID_SETTINGS, w!("Ajustes"));
    let _ = AppendMenuW(menu, MF_STRING, ID_REFRESH, w!("Actualizar"));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let _ = AppendMenuW(menu, MF_STRING, ID_QUIT, w!("Salir"));

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    // Documented quirk: the owner must be foreground or the menu does not
    // dismiss on an outside click; WM_NULL afterwards finishes the dance.
    let _ = SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_RETURNCMD,
        pt.x,
        pt.y,
        None,
        hwnd,
        None,
    );
    let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);

    match cmd.0 as usize {
        ID_OPEN => Some(MenuCmd::Open),
        ID_SETTINGS => Some(MenuCmd::Settings),
        ID_REFRESH => Some(MenuCmd::Refresh),
        ID_QUIT => Some(MenuCmd::Quit),
        _ => None,
    }
}
