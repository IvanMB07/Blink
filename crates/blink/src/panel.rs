//! The panel window: a borderless, non-movable, centred popover that also
//! owns the tray callback and the global hotkey (one window, one wndproc).
//!
//! All state is touched from the UI thread only.

use std::cell::Cell;
use std::mem::size_of;
use std::time::{Duration, Instant};

use blink_core::Hotkey;
use windows::core::{w, Error, Result, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE,
    DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT, VK_ESCAPE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetForegroundWindow, GetWindowThreadProcessId,
    IsWindowVisible, KillTimer, LoadCursorW, PostQuitMessage, RegisterClassExW,
    RegisterWindowMessageW, SetForegroundWindow, SetWindowPos, ShowWindow, HWND_TOPMOST, IDC_ARROW,
    SC_KEYMENU, SC_MOVE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WA_INACTIVE, WM_ACTIVATE,
    WM_CHAR, WM_CLOSE, WM_DESTROY, WM_DPICHANGED, WM_ERASEBKGND, WM_HOTKEY, WM_KEYDOWN,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONUP, WM_SYSCHAR,
    WM_SYSCOMMAND, WM_SYSKEYDOWN, WM_TIMER, WNDCLASSEXW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

use crate::sync;
use crate::tray::{self, MenuCmd};
use crate::view;

/// Logical size in px at 96 DPI (scaled by the primary monitor's DPI).
const PANEL_W: i32 = 360;
const PANEL_H: i32 = 560;
/// #191B20 as COLORREF (0x00BBGGRR).
const BG: COLORREF = COLORREF(0x0020_1B19);
/// Two ids alternate so a new hotkey is registered before the old one is
/// released: a failed attempt can never leave the app without a hotkey.
const HOTKEY_IDS: [i32; 2] = [1, 2];
/// A tray click that arrives this soon after the panel hid itself on
/// deactivation is the same click that closed it: do not reopen.
const REOPEN_GUARD: Duration = Duration::from_millis(500);

const CLASS_NAME: PCWSTR = w!("BlinkPanel");

thread_local! {
    static DEACTIVATED_AT: Cell<Option<Instant>> = const { Cell::new(None) };
    static TASKBAR_CREATED: Cell<u32> = const { Cell::new(0) };
    static ACTIVE_HOTKEY_ID: Cell<i32> = const { Cell::new(HOTKEY_IDS[0]) };
    static ACTIVE_HOTKEY: Cell<Hotkey> = const { Cell::new(Hotkey::DEFAULT) };
    static HOTKEY_REGISTERED: Cell<bool> = const { Cell::new(false) };
}

fn hotkey_mods(hotkey: &Hotkey) -> HOT_KEY_MODIFIERS {
    let mut mods = MOD_NOREPEAT;
    if hotkey.ctrl {
        mods |= MOD_CONTROL;
    }
    if hotkey.alt {
        mods |= MOD_ALT;
    }
    if hotkey.shift {
        mods |= MOD_SHIFT;
    }
    mods
}

pub unsafe fn create() -> Result<HWND> {
    TASKBAR_CREATED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
    let hinstance = GetModuleHandleW(None)?;
    let class = WNDCLASSEXW {
        cbSize: size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wndproc),
        hInstance: hinstance.into(),
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        hbrBackground: CreateSolidBrush(BG),
        lpszClassName: CLASS_NAME,
        ..Default::default()
    };
    if RegisterClassExW(&class) == 0 {
        return Err(Error::from_thread());
    }
    let r = target_rect();
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
        CLASS_NAME,
        w!("Blink"),
        WS_POPUP,
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top,
        None,
        None,
        Some(hinstance.into()),
        None,
    )?;
    style_window(hwnd);
    windows::Win32::UI::WindowsAndMessaging::SetTimer(
        Some(hwnd),
        view::TIMER_PERIODIC_SYNC,
        view::PERIODIC_SYNC_MS,
        None,
    );
    Ok(hwnd)
}

/// Rounded corners and the subtle #30343C border via DWM (Windows 11);
/// older systems simply keep the square frame drawn by the renderer.
unsafe fn style_window(hwnd: HWND) {
    let corner = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &corner as *const _ as *const core::ffi::c_void,
        size_of::<windows::Win32::Graphics::Dwm::DWM_WINDOW_CORNER_PREFERENCE>() as u32,
    );
    let border = COLORREF(0x003C_3430);
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_BORDER_COLOR,
        &border as *const _ as *const core::ffi::c_void,
        size_of::<COLORREF>() as u32,
    );
    let dark = 1u32;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_USE_IMMERSIVE_DARK_MODE,
        &dark as *const _ as *const core::ffi::c_void,
        size_of::<u32>() as u32,
    );
}

pub unsafe fn register_hotkey(hwnd: HWND, hotkey: Hotkey) -> Result<()> {
    RegisterHotKey(Some(hwnd), HOTKEY_IDS[0], hotkey_mods(&hotkey), hotkey.vk)?;
    ACTIVE_HOTKEY_ID.set(HOTKEY_IDS[0]);
    ACTIVE_HOTKEY.set(hotkey);
    HOTKEY_REGISTERED.set(true);
    Ok(())
}

pub fn active_hotkey() -> Hotkey {
    ACTIVE_HOTKEY.get()
}

/// Registers `hotkey` under the spare id while the current one still works;
/// only on success is the old one released. Returns false on conflict.
pub unsafe fn try_change_hotkey(hwnd: HWND, hotkey: Hotkey) -> bool {
    if HOTKEY_REGISTERED.get() && ACTIVE_HOTKEY.get() == hotkey {
        return true;
    }
    let old_id = ACTIVE_HOTKEY_ID.get();
    let new_id = HOTKEY_IDS
        .iter()
        .copied()
        .find(|id| *id != old_id)
        .unwrap_or(HOTKEY_IDS[1]);
    if RegisterHotKey(Some(hwnd), new_id, hotkey_mods(&hotkey), hotkey.vk).is_err() {
        return false;
    }
    if HOTKEY_REGISTERED.get() {
        let _ = UnregisterHotKey(Some(hwnd), old_id);
    }
    ACTIVE_HOTKEY_ID.set(new_id);
    ACTIVE_HOTKEY.set(hotkey);
    HOTKEY_REGISTERED.set(true);
    true
}

/// Panel rectangle: centred in the primary monitor's work area, sized by its
/// effective DPI and clamped to the work area.
unsafe fn target_rect() -> RECT {
    let mon = MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY);
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !GetMonitorInfoW(mon, &mut mi).as_bool() {
        mi.rcWork = RECT {
            left: 0,
            top: 0,
            right: 1280,
            bottom: 720,
        };
    }
    let (mut dx, mut dy) = (96u32, 96u32);
    if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_err() || dx == 0 {
        dx = 96;
    }
    let work = mi.rcWork;
    let (ww, wh) = (work.right - work.left, work.bottom - work.top);
    let scale = |v: i32| (i64::from(v) * i64::from(dx) + 48) as i32 / 96;
    let w = scale(PANEL_W).min(ww);
    let h = scale(PANEL_H).min(wh);
    let left = work.left + (ww - w) / 2;
    let top = work.top + (wh - h) / 2;
    RECT {
        left,
        top,
        right: left + w,
        bottom: top + h,
    }
}

unsafe fn place_and_show(
    hwnd: HWND,
    flags: windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS,
) {
    let r = target_rect();
    let _ = SetWindowPos(
        hwnd,
        Some(HWND_TOPMOST),
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top,
        flags,
    );
}

unsafe fn show(hwnd: HWND) {
    DEACTIVATED_AT.set(None);
    place_and_show(hwnd, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    activate(hwnd);
    view::reset_on_show(hwnd);
}

unsafe fn hide(hwnd: HWND) {
    view::on_hide();
    view::release_render();
    let _ = ShowWindow(hwnd, SW_HIDE);
}

unsafe fn toggle(hwnd: HWND) {
    if IsWindowVisible(hwnd).as_bool() {
        hide(hwnd);
    } else {
        show(hwnd);
    }
}

/// Takes foreground so that losing activation (outside click) and `Esc`
/// work. Falls back to attaching to the foreground thread's input queue if
/// the foreground lock refuses the plain call.
unsafe fn activate(hwnd: HWND) {
    if SetForegroundWindow(hwnd).as_bool() && GetForegroundWindow() == hwnd {
        return;
    }
    let fg_thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
    let me = GetCurrentThreadId();
    if fg_thread != 0 && fg_thread != me {
        let _ = AttachThreadInput(me, fg_thread, true);
        let _ = SetForegroundWindow(hwnd);
        let _ = AttachThreadInput(me, fg_thread, false);
    }
}

unsafe fn on_tray(hwnd: HWND, lparam: LPARAM) {
    match lparam.0 as u32 {
        WM_LBUTTONUP => {
            let just_closed = DEACTIVATED_AT
                .get()
                .is_some_and(|t| t.elapsed() < REOPEN_GUARD);
            if !just_closed {
                toggle(hwnd);
            }
        }
        WM_RBUTTONUP => match tray::show_menu(hwnd) {
            Some(MenuCmd::Open) => show(hwnd),
            Some(MenuCmd::Settings) => {
                show(hwnd);
                view::open_settings();
            }
            Some(MenuCmd::Refresh) => view::refresh_now(hwnd),
            Some(MenuCmd::Quit) => {
                let _ = DestroyWindow(hwnd);
            }
            None => {}
        },
        _ => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_HOTKEY if wparam.0 as i32 == ACTIVE_HOTKEY_ID.get() => {
            if !view::is_capturing_hotkey() {
                toggle(hwnd);
            }
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == view::TIMER_HOTKEY_CAPTURE => {
            if !view::poll_hotkey_capture(hwnd) {
                let _ = KillTimer(Some(hwnd), view::TIMER_HOTKEY_CAPTURE);
            }
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == view::TIMER_PERIODIC_SYNC => {
            view::periodic_sync(hwnd);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == view::TIMER_FEEDBACK => {
            view::feedback_timer(hwnd);
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == view::TIMER_CARET => {
            view::caret_timer(hwnd);
            LRESULT(0)
        }
        sync::WM_SYNC_EVENT => {
            view::on_sync_event(hwnd);
            LRESULT(0)
        }
        tray::WM_TRAY => {
            on_tray(hwnd, lparam);
            LRESULT(0)
        }
        WM_PAINT => {
            view::paint(hwnd);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_MOUSEMOVE => {
            view::on_mouse_move(
                hwnd,
                (lparam.0 & 0xFFFF) as i16 as i32,
                (lparam.0 >> 16) as i16 as i32,
            );
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            view::on_mouse_leave(hwnd);
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            view::on_click(
                hwnd,
                (lparam.0 & 0xFFFF) as i16 as i32,
                (lparam.0 >> 16) as i16 as i32,
            );
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            view::on_wheel(hwnd, (wparam.0 >> 16) as i16 as i32);
            LRESULT(0)
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            if view::on_keydown(hwnd, wparam.0 as u16) {
                LRESULT(0)
            } else if wparam.0 as u16 == VK_ESCAPE.0 {
                hide(hwnd);
                LRESULT(0)
            } else {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
        }
        WM_CHAR => {
            view::on_char(hwnd, wparam.0 as u32);
            LRESULT(0)
        }
        WM_SYSCHAR => LRESULT(0),
        WM_ACTIVATE => {
            if (wparam.0 & 0xFFFF) as u32 == WA_INACTIVE && IsWindowVisible(hwnd).as_bool() {
                DEACTIVATED_AT.set(Some(Instant::now()));
                hide(hwnd);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        // Resident: Alt+F4 / close hides; only the tray's "Salir" quits.
        WM_CLOSE => {
            hide(hwnd);
            LRESULT(0)
        }
        // No dragging via the system menu, no Alt-key menu mode or beep.
        WM_SYSCOMMAND if matches!((wparam.0 & 0xFFF0) as u32, SC_MOVE | SC_KEYMENU) => LRESULT(0),
        WM_DPICHANGED => {
            if IsWindowVisible(hwnd).as_bool() {
                place_and_show(hwnd, SWP_NOACTIVATE);
            }
            LRESULT(0)
        }
        m if m != 0 && m == TASKBAR_CREATED.get() => {
            // Explorer restarted: the tray icon is gone, add it again.
            tray::add(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            if HOTKEY_REGISTERED.get() {
                let _ = UnregisterHotKey(Some(hwnd), ACTIVE_HOTKEY_ID.get());
            }
            let _ = KillTimer(Some(hwnd), view::TIMER_PERIODIC_SYNC);
            let _ = KillTimer(Some(hwnd), view::TIMER_FEEDBACK);
            let _ = KillTimer(Some(hwnd), view::TIMER_CARET);
            view::release_render();
            tray::remove(hwnd);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
