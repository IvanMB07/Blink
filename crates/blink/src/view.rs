//! Panel face (F2 session 2): GDI drawing of the approved sketch
//! (docs/mockups/popover.html) over fake data grouped by blink-core.
//! In F3 only the data source changes. Actions are drawn, not wired.

use std::cell::RefCell;

use blink_core::{
    calendar_dots, tasks_on, today_view, upcoming_view, Date, Hotkey, Priority, Task,
};
use windows::Win32::Foundation::{COLORREF, HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
    CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, Ellipse, EndPaint, FillRect,
    GetStockObject, InvalidateRect, LineTo, MoveToEx, RoundRect, SelectObject, SetBkMode,
    SetTextColor, DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE,
    DT_VCENTER, HDC, HFONT, NULL_BRUSH, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL,
    VK_ESCAPE, VK_MENU, VK_SHIFT, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, SetTimer};

use crate::{credentials, util};

const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16))
}
const BG: COLORREF = rgb(0x19, 0x1B, 0x20);
const SURFACE: COLORREF = rgb(0x22, 0x25, 0x2B);
const SURFACE2: COLORREF = rgb(0x25, 0x28, 0x30);
const BORDER: COLORREF = rgb(0x30, 0x34, 0x3C);
const TEXT: COLORREF = rgb(0xEC, 0xEE, 0xF2);
const MUTED: COLORREF = rgb(0x92, 0x98, 0xA3);
const ACCENT: COLORREF = rgb(0xFF, 0x7B, 0x1D);
const ACCENT_HOVER: COLORREF = rgb(0xFF, 0x8D, 0x3D);
const BORDER_HOVER: COLORREF = rgb(0x45, 0x4B, 0x57);
const HOVER: COLORREF = rgb(0x2E, 0x33, 0x3D);

const DAYS: [&str; 7] = [
    "lunes",
    "martes",
    "miércoles",
    "jueves",
    "viernes",
    "sábado",
    "domingo",
];
const MONTHS: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Today,
    Upcoming,
    Calendar,
}

#[derive(Clone, Copy, PartialEq)]
enum Control {
    Back,
    Gear,
    TokenField,
    Save,
    Replace,
    Delete,
    Cancel,
    Link,
    HotkeyField,
    Startup,
}

struct SettingsState {
    token_saved: bool,
    token_input: String,
    token_editing: bool,
    token_focus: bool,
    token_status: Option<&'static str>,
    hotkey: Hotkey,
    hotkey_capture: bool,
    hotkey_message: Option<&'static str>,
    startup_on: bool,
    startup_message: Option<&'static str>,
}

impl Default for SettingsState {
    fn default() -> Self {
        Self {
            token_saved: false,
            token_input: String::new(),
            token_editing: false,
            token_focus: false,
            token_status: None,
            hotkey: Hotkey::DEFAULT,
            hotkey_capture: false,
            hotkey_message: None,
            startup_on: false,
            startup_message: None,
        }
    }
}

struct State {
    tab: Tab,
    settings_open: bool,
    settings: SettingsState,
    hover_control: Option<Control>,
    hover_row: Option<usize>,
    scroll: i32,
    selected_day: Option<Date>,
    tasks: Vec<Task>,
    today: Date,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn today() -> Date {
    let st = unsafe { GetLocalTime() };
    Date::new(st.wYear as i32, st.wMonth as u32, st.wDay as u32)
}

fn fake_tasks(today: Date) -> Vec<Task> {
    let t = |id: &str, title: &str, offset: i64, mins: Option<u16>, p: Priority| Task {
        id: id.into(),
        title: title.into(),
        due: Some(today.add_days(offset)),
        due_minutes: mins,
        priority: p,
        completed: false,
    };
    vec![
        t(
            "1",
            "Entregar práctica de Riesgos",
            -2,
            None,
            Priority::High,
        ),
        t("2", "Revisar correo de Marian", -1, None, Priority::Normal),
        t(
            "3",
            "Actualizar CV para NTT DATA",
            -1,
            Some(17 * 60),
            Priority::Normal,
        ),
        t(
            "4",
            "Estudiar tema 4 de Seguridad",
            0,
            Some(10 * 60),
            Priority::High,
        ),
        t(
            "5",
            "Hacer tests del simulador",
            0,
            Some(12 * 60 + 30),
            Priority::Normal,
        ),
        t(
            "6",
            "Preparar presentación MARISMA",
            0,
            Some(18 * 60),
            Priority::Normal,
        ),
        t(
            "7",
            "Comprar microSD para la cámara",
            0,
            None,
            Priority::Normal,
        ),
        t("8", "Llamar a casa", 0, Some(21 * 60), Priority::Normal),
        t(
            "9",
            "Revisión nocturna en Luma",
            0,
            Some(23 * 60 + 30),
            Priority::Normal,
        ),
        t(
            "10",
            "Sesión 3 de Blink: ajustes",
            1,
            Some(11 * 60),
            Priority::Normal,
        ),
        t("11", "Gimnasio", 1, Some(19 * 60), Priority::Normal),
        t(
            "12",
            "Defensa ESIBuy y MARISMA",
            3,
            Some(9 * 60),
            Priority::High,
        ),
        t(
            "13",
            "Examen de Seguridad",
            3,
            Some(16 * 60),
            Priority::High,
        ),
        t(
            "14",
            "Reunión NTT DATA",
            7,
            Some(13 * 60 + 30),
            Priority::Normal,
        ),
        t(
            "15",
            "Examen Sistemas Inteligentes",
            14,
            None,
            Priority::High,
        ),
    ]
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let st = s.get_or_insert_with(|| {
            let today = today();
            State {
                tab: Tab::Today,
                settings_open: false,
                settings: SettingsState::default(),
                hover_control: None,
                hover_row: None,
                scroll: 0,
                selected_day: Some(today),
                tasks: fake_tasks(today),
                today,
            }
        });
        f(st)
    })
}

pub fn reset_on_show() {
    with_state(|st| {
        st.today = today();
        st.scroll = 0;
        st.hover_row = None;
        st.hover_control = None;
        if st.settings_open {
            st.settings.startup_on = crate::startup::is_enabled();
            st.settings.hotkey = crate::panel::active_hotkey();
            st.settings.hotkey_capture = false;
        }
    });
}

/// Opens the settings view inside the panel, keeping the current tab for
/// when the user goes back.
fn refresh_settings(st: &mut State) {
    st.settings_open = true;
    st.scroll = 0;
    st.hover_row = None;
    st.hover_control = None;
    st.settings.token_saved = credentials::has_token();
    st.settings.token_input.clear();
    st.settings.token_editing = false;
    st.settings.token_focus = false;
    st.settings.token_status = None;
    st.settings.hotkey = crate::panel::active_hotkey();
    st.settings.hotkey_capture = false;
    st.settings.hotkey_message = None;
    st.settings.startup_on = crate::startup::is_enabled();
    st.settings.startup_message = None;
}

pub fn open_settings() {
    with_state(refresh_settings);
}

struct Painter {
    dc: HDC,
    scale: f32,
}
impl Painter {
    fn s(&self, v: i32) -> i32 {
        (v as f32 * self.scale).round() as i32
    }
    /// Scales a logical-coordinate rectangle to device pixels.
    fn r(&self, r: RECT) -> RECT {
        rect(
            self.s(r.left),
            self.s(r.top),
            self.s(r.right),
            self.s(r.bottom),
        )
    }
    unsafe fn fill(&self, r: RECT, color: COLORREF) {
        let brush = CreateSolidBrush(color);
        FillRect(self.dc, &r, brush);
        let _ = DeleteObject(brush.into());
    }
    unsafe fn round(&self, r: RECT, radius: i32, fill: COLORREF, border: COLORREF) {
        let brush = CreateSolidBrush(fill);
        let pen = CreatePen(PS_SOLID, 1, border);
        let old_b = SelectObject(self.dc, brush.into());
        let old_p = SelectObject(self.dc, pen.into());
        let _ = RoundRect(self.dc, r.left, r.top, r.right, r.bottom, radius, radius);
        SelectObject(self.dc, old_b);
        SelectObject(self.dc, old_p);
        let _ = DeleteObject(brush.into());
        let _ = DeleteObject(pen.into());
    }
    unsafe fn circle(&self, cx: i32, cy: i32, rad: i32, fill: Option<COLORREF>, border: COLORREF) {
        let pen = CreatePen(PS_SOLID, self.s(1).max(1), border);
        let old_p = SelectObject(self.dc, pen.into());
        let (brush, old_b) = match fill {
            Some(c) => {
                let b = CreateSolidBrush(c);
                (Some(b), SelectObject(self.dc, b.into()))
            }
            None => (None, SelectObject(self.dc, GetStockObject(NULL_BRUSH))),
        };
        let _ = Ellipse(self.dc, cx - rad, cy - rad, cx + rad, cy + rad);
        SelectObject(self.dc, old_p);
        SelectObject(self.dc, old_b);
        let _ = DeleteObject(pen.into());
        if let Some(b) = brush {
            let _ = DeleteObject(b.into());
        }
    }
    unsafe fn line(&self, x1: i32, y1: i32, x2: i32, y2: i32, color: COLORREF, width: i32) {
        let pen = CreatePen(PS_SOLID, width, color);
        let old = SelectObject(self.dc, pen.into());
        let _ = MoveToEx(self.dc, x1, y1, None);
        let _ = LineTo(self.dc, x2, y2);
        SelectObject(self.dc, old);
        let _ = DeleteObject(pen.into());
    }
    unsafe fn text(
        &self,
        text: &str,
        mut r: RECT,
        color: COLORREF,
        size: i32,
        bold: bool,
        flags: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT,
    ) {
        let font: HFONT = CreateFontW(
            -self.s(size),
            0,
            0,
            0,
            if bold { 600 } else { 400 },
            0,
            0,
            0,
            windows::Win32::Graphics::Gdi::FONT_CHARSET(0),
            windows::Win32::Graphics::Gdi::FONT_OUTPUT_PRECISION(0),
            windows::Win32::Graphics::Gdi::FONT_CLIP_PRECISION(0),
            windows::Win32::Graphics::Gdi::FONT_QUALITY(0),
            0,
            windows::core::w!("Segoe UI"),
        );
        let old = SelectObject(self.dc, font.into());
        SetTextColor(self.dc, color);
        SetBkMode(self.dc, TRANSPARENT);
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        DrawTextW(
            self.dc,
            &mut wide,
            &mut r,
            flags | DT_SINGLELINE | DT_NOPREFIX,
        );
        SelectObject(self.dc, old);
        let _ = DeleteObject(font.into());
    }
}

fn rect(l: i32, t: i32, r: i32, b: i32) -> RECT {
    RECT {
        left: l,
        top: t,
        right: r,
        bottom: b,
    }
}

/// One drawable row: group header or task. Returns total content height.
enum Row<'a> {
    Header(String, bool), // text, overdue
    Task(&'a Task),
}

fn rows_for(st: &State) -> Vec<Row<'_>> {
    let mut rows = Vec::new();
    match st.tab {
        Tab::Today => {
            let v = today_view(&st.tasks, st.today);
            if !v.overdue.is_empty() {
                rows.push(Row::Header(
                    format!("ATRASADAS · {}", v.overdue.len()),
                    true,
                ));
                rows.extend(v.overdue.into_iter().map(Row::Task));
            }
            rows.push(Row::Header("HOY".into(), false));
            if v.today.is_empty() {
                rows.push(Row::Header("Nada para hoy. Día despejado.".into(), false));
            }
            rows.extend(v.today.into_iter().map(Row::Task));
        }
        Tab::Upcoming => {
            for (day, tasks) in upcoming_view(&st.tasks, st.today) {
                if day <= st.today {
                    continue;
                }
                let label = if day == st.today.add_days(1) {
                    format!("MAÑANA · {} {}", day.day, MONTHS[(day.month - 1) as usize])
                } else {
                    format!(
                        "{} {} {}",
                        DAYS[day.weekday_mon0() as usize].to_uppercase(),
                        day.day,
                        MONTHS[(day.month - 1) as usize].to_uppercase()
                    )
                };
                rows.push(Row::Header(label, false));
                rows.extend(tasks.into_iter().map(Row::Task));
            }
        }
        Tab::Calendar => {
            if let Some(day) = st.selected_day {
                rows.push(Row::Header(
                    format!(
                        "{} {} {}",
                        DAYS[day.weekday_mon0() as usize].to_uppercase(),
                        day.day,
                        MONTHS[(day.month - 1) as usize].to_uppercase()
                    ),
                    false,
                ));
                let tasks = tasks_on(&st.tasks, day);
                if tasks.is_empty() {
                    rows.push(Row::Header("Sin tareas este día.".into(), false));
                }
                rows.extend(tasks.into_iter().map(Row::Task));
            }
        }
    }
    rows
}

const HEADER_H: i32 = 96;
const ROW_H: i32 = 40;
const GROUP_H: i32 = 30;
const QUICK_H: i32 = 52;

fn point_in(r: RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

struct AccountGeom {
    field: Option<RECT>,
    save: Option<RECT>,
    saved_text: Option<RECT>,
    replace: Option<RECT>,
    delete: Option<RECT>,
    cancel: Option<RECT>,
    link: RECT,
    status: RECT,
}

struct SettingsGeom {
    back: RECT,
    account_label_y: i32,
    account: AccountGeom,
    atajo_label_y: i32,
    hotkey_field: RECT,
    hotkey_msg: RECT,
    inicio_label_y: i32,
    startup_row: RECT,
    startup_toggle: RECT,
    startup_msg: RECT,
}

fn settings_geom(lw: i32, s: &SettingsState) -> SettingsGeom {
    let left = 18;
    let right = (lw - 18).max(left + 1);
    let account_label_y = 58;
    let top = account_label_y + 20;
    let saved = s.token_saved && !s.token_editing;
    let account = if saved {
        let buttons_top = top + 24;
        let link_top = buttons_top + 28 + 8;
        AccountGeom {
            field: None,
            save: None,
            saved_text: Some(rect(left, top, right, top + 18)),
            replace: Some(rect(left, buttons_top, left + 78, buttons_top + 28)),
            delete: Some(rect(
                left + 86,
                buttons_top,
                left + 86 + 64,
                buttons_top + 28,
            )),
            cancel: None,
            link: rect(left, link_top, left + 190, link_top + 20),
            status: rect(left + 190, link_top, right, link_top + 20),
        }
    } else {
        let field = rect(left, top, right - 84, top + 36);
        let save = rect(right - 76, top, right, top + 36);
        let link_top = top + 36 + 8;
        let cancel = s
            .token_editing
            .then(|| rect(right - 62, link_top, right, link_top + 20));
        let status_right = if s.token_editing { right - 70 } else { right };
        AccountGeom {
            field: Some(field),
            save: Some(save),
            saved_text: None,
            replace: None,
            delete: None,
            cancel,
            link: rect(left, link_top, left + 190, link_top + 20),
            status: rect(
                left + 190,
                link_top,
                status_right.max(left + 190),
                link_top + 20,
            ),
        }
    };
    let row = account.save.or(account.delete).unwrap_or(RECT {
        bottom: top + 36,
        ..Default::default()
    });
    let account_bottom = row.bottom + 24;
    let atajo_label_y = account_bottom + 16;
    let hotkey_field = rect(left, atajo_label_y + 20, right, atajo_label_y + 56);
    let hotkey_msg = rect(left, atajo_label_y + 62, right, atajo_label_y + 78);
    let inicio_label_y = atajo_label_y + 92;
    let startup_row = rect(left, inicio_label_y + 20, right, inicio_label_y + 56);
    let startup_toggle = rect(
        right - 38,
        startup_row.top + 8,
        right,
        startup_row.top + 8 + 20,
    );
    let startup_msg = rect(left, inicio_label_y + 60, right, inicio_label_y + 76);
    SettingsGeom {
        back: rect(18, 10, 86, 44),
        account_label_y,
        account,
        atajo_label_y,
        hotkey_field,
        hotkey_msg,
        inicio_label_y,
        startup_row,
        startup_toggle,
        startup_msg,
    }
}

unsafe fn draw_section_label(p: &Painter, label: &str, lw: i32, y: i32) {
    p.text(
        label,
        p.r(rect(18, y, lw - 18, y + 14)),
        MUTED,
        11,
        true,
        DT_LEFT | DT_VCENTER,
    );
}

unsafe fn draw_input(
    p: &Painter,
    r: RECT,
    text: &str,
    placeholder: &str,
    focused: bool,
    hovered: bool,
) {
    let border = if focused {
        ACCENT
    } else if hovered {
        BORDER_HOVER
    } else {
        BORDER
    };
    let pr = p.r(r);
    p.round(pr, p.s(8), SURFACE2, border);
    let inner = rect(pr.left + p.s(12), pr.top, pr.right - p.s(10), pr.bottom);
    if text.is_empty() {
        p.text(placeholder, inner, MUTED, 13, false, DT_LEFT | DT_VCENTER);
    } else {
        p.text(
            text,
            inner,
            TEXT,
            13,
            false,
            DT_LEFT | DT_VCENTER | DT_END_ELLIPSIS,
        );
    }
}

unsafe fn draw_button(p: &Painter, r: RECT, label: &str, primary: bool, hovered: bool) {
    let fill = if primary {
        if hovered {
            ACCENT_HOVER
        } else {
            ACCENT
        }
    } else if hovered {
        HOVER
    } else {
        SURFACE2
    };
    let border = if primary { fill } else { BORDER };
    let text_color = if primary { BG } else { TEXT };
    let pr = p.r(r);
    p.round(pr, p.s(8), fill, border);
    p.text(label, pr, text_color, 13, primary, DT_CENTER | DT_VCENTER);
}

unsafe fn draw_settings(p: &Painter, st: &State, w: i32, h: i32) {
    p.fill(rect(0, 0, w, h), BG);
    let pad = p.s(18);
    let lw = (w as f32 / p.scale).round() as i32;
    let g = settings_geom(lw, &st.settings);
    let hover = st.hover_control;

    let back_color = if hover == Some(Control::Back) {
        TEXT
    } else {
        MUTED
    };
    let cy = p.s(27);
    let ax = pad + p.s(6);
    p.line(ax + p.s(8), cy, ax, cy, back_color, p.s(2).max(1));
    p.line(ax + p.s(5), cy - p.s(5), ax, cy, back_color, p.s(2).max(1));
    p.line(ax + p.s(5), cy + p.s(5), ax, cy, back_color, p.s(2).max(1));
    p.text(
        "Volver",
        p.r(rect(36, 14, 84, 40)),
        back_color,
        12,
        false,
        DT_LEFT | DT_VCENTER,
    );
    p.text(
        "Ajustes",
        p.r(rect(92, 14, lw - 18, 40)),
        TEXT,
        19,
        true,
        DT_LEFT,
    );
    p.line(pad, p.s(50), w - pad, p.s(50), BORDER, 1);

    draw_section_label(p, "CUENTA", lw, g.account_label_y);
    let a = &g.account;
    let saved = st.settings.token_saved && !st.settings.token_editing;
    if saved {
        if let Some(r) = a.saved_text {
            p.text(
                "Token guardado",
                p.r(r),
                TEXT,
                13,
                false,
                DT_LEFT | DT_VCENTER,
            );
        }
        if let Some(r) = a.replace {
            draw_button(p, r, "Sustituir", false, hover == Some(Control::Replace));
        }
        if let Some(r) = a.delete {
            draw_button(p, r, "Borrar", false, hover == Some(Control::Delete));
        }
    } else if let (Some(field), Some(save)) = (a.field, a.save) {
        let masked: String = st
            .settings
            .token_input
            .chars()
            .map(|_| '\u{2022}')
            .collect();
        let placeholder = if st.settings.token_editing {
            "Pega el nuevo token"
        } else {
            "Pega tu token"
        };
        draw_input(
            p,
            field,
            &masked,
            placeholder,
            st.settings.token_focus,
            hover == Some(Control::TokenField),
        );
        draw_button(p, save, "Guardar", true, hover == Some(Control::Save));
    }
    let link_color = if hover == Some(Control::Link) {
        TEXT
    } else {
        MUTED
    };
    p.text(
        "Dónde consigo mi token",
        p.r(a.link),
        link_color,
        12,
        false,
        DT_LEFT | DT_VCENTER,
    );
    if let Some(cancel) = a.cancel {
        let color = if hover == Some(Control::Cancel) {
            TEXT
        } else {
            MUTED
        };
        p.text(
            "Cancelar",
            p.r(cancel),
            color,
            12,
            false,
            DT_RIGHT | DT_VCENTER,
        );
    }
    if let Some(msg) = st.settings.token_status {
        p.text(msg, p.r(a.status), ACCENT, 12, false, DT_RIGHT | DT_VCENTER);
    }
    draw_section_label(p, "ATAJO", lw, g.atajo_label_y);
    if st.settings.hotkey_capture {
        draw_input(p, g.hotkey_field, "", "Pulsa una combinación…", true, false);
    } else {
        let label = st.settings.hotkey.label();
        draw_input(
            p,
            g.hotkey_field,
            &label,
            "",
            false,
            hover == Some(Control::HotkeyField),
        );
    }
    if let Some(msg) = st.settings.hotkey_message {
        p.text(
            msg,
            p.r(g.hotkey_msg),
            ACCENT,
            12,
            false,
            DT_LEFT | DT_VCENTER,
        );
    }
    draw_section_label(p, "INICIO", lw, g.inicio_label_y);
    if hover == Some(Control::Startup) {
        p.round(
            p.r(rect(12, g.startup_row.top, lw - 12, g.startup_row.bottom)),
            p.s(8),
            SURFACE,
            SURFACE,
        );
    }
    let row = p.r(g.startup_row);
    p.text(
        "Arrancar con Windows",
        rect(row.left, row.top, row.right - p.s(50), row.bottom),
        TEXT,
        13,
        false,
        DT_LEFT | DT_VCENTER,
    );
    let toggle = g.startup_toggle;
    let track = if st.settings.startup_on {
        ACCENT
    } else {
        BORDER
    };
    p.round(p.r(toggle), p.s(10), track, track);
    let cy = (toggle.top + toggle.bottom) / 2;
    let cx = if st.settings.startup_on {
        toggle.right - 10
    } else {
        toggle.left + 10
    };
    p.circle(p.s(cx), p.s(cy), p.s(7), Some(TEXT), TEXT);
    if let Some(msg) = st.settings.startup_message {
        p.text(
            msg,
            p.r(g.startup_msg),
            ACCENT,
            12,
            false,
            DT_LEFT | DT_VCENTER,
        );
    }
}

unsafe fn draw(p: &Painter, st: &State, w: i32, h: i32) {
    p.fill(rect(0, 0, w, h), BG);
    let pad = p.s(18);
    if st.settings_open {
        draw_settings(p, st, w, h);
        return;
    }
    // Header: title, date, settings icon, tabs.
    p.text(
        "Blink",
        rect(pad, p.s(14), w - pad, p.s(40)),
        TEXT,
        19,
        true,
        DT_LEFT,
    );
    let date = format!(
        "{} {} de {}",
        DAYS[st.today.weekday_mon0() as usize],
        st.today.day,
        MONTHS[(st.today.month - 1) as usize]
    );
    p.text(
        &date,
        rect(pad, p.s(16), w - pad - p.s(30), p.s(40)),
        MUTED,
        12,
        false,
        DT_RIGHT,
    );
    let gear_color = if st.hover_control == Some(Control::Gear) {
        TEXT
    } else {
        MUTED
    };
    let gx = w - pad - p.s(10);
    let gy = p.s(27);
    for (i, off) in [-5, 0, 5].iter().enumerate() {
        let line_y = gy + p.s(*off);
        p.line(gx - p.s(7), line_y, gx + p.s(7), line_y, gear_color, 1);
        let knob_x = gx + p.s([-2, 3, -1][i]);
        p.circle(knob_x, line_y, p.s(2), Some(gear_color), gear_color);
    }
    let tabs = [
        (Tab::Today, "Hoy"),
        (Tab::Upcoming, "Próximo"),
        (Tab::Calendar, "Calendario"),
    ];
    let tab_w = (w - pad * 2) / 3;
    for (i, (tab, label)) in tabs.iter().enumerate() {
        let x = pad + tab_w * i as i32;
        let active = st.tab == *tab;
        p.text(
            label,
            rect(x, p.s(52), x + tab_w, p.s(78)),
            if active { ACCENT } else { MUTED },
            13,
            active,
            DT_CENTER,
        );
        if active {
            p.fill(
                rect(x + tab_w / 4, p.s(80), x + tab_w * 3 / 4, p.s(82)),
                ACCENT,
            );
        }
    }
    p.line(pad, p.s(88), w - pad, p.s(88), BORDER, 1);

    let mut y = p.s(HEADER_H) - st.scroll;
    if st.tab == Tab::Calendar {
        y = draw_calendar(p, st, w, y);
    }
    let rows = rows_for(st);
    let mut task_index = 0usize;
    for row in &rows {
        match row {
            Row::Header(label, overdue) => {
                if *overdue {
                    p.fill(rect(pad, y + p.s(8), pad + p.s(3), y + p.s(22)), ACCENT);
                    p.text(
                        label,
                        rect(pad + p.s(10), y, w - pad, y + p.s(GROUP_H)),
                        ACCENT,
                        11,
                        true,
                        DT_LEFT | DT_VCENTER,
                    );
                } else {
                    p.text(
                        label,
                        rect(pad, y, w - pad, y + p.s(GROUP_H)),
                        MUTED,
                        11,
                        true,
                        DT_LEFT | DT_VCENTER,
                    );
                }
                y += p.s(GROUP_H);
            }
            Row::Task(task) => {
                let top = y;
                let bottom = y + p.s(ROW_H);
                if st.hover_row == Some(task_index) {
                    p.round(
                        rect(
                            pad - p.s(6),
                            top + p.s(2),
                            w - pad + p.s(6),
                            bottom - p.s(2),
                        ),
                        p.s(8),
                        SURFACE,
                        SURFACE,
                    );
                }
                let cy = (top + bottom) / 2;
                p.circle(pad + p.s(9), cy, p.s(8), None, MUTED);
                if task.priority.shows_dot() {
                    p.circle(w - pad - p.s(6), cy, p.s(3), Some(ACCENT), ACCENT);
                }
                let mut right = w - pad - p.s(16);
                if let Some(mins) = task.due_minutes {
                    let time = format!("{:02}:{:02}", mins / 60, mins % 60);
                    p.text(
                        &time,
                        rect(right - p.s(44), top, right, bottom),
                        MUTED,
                        12,
                        false,
                        DT_RIGHT | DT_VCENTER,
                    );
                    right -= p.s(50);
                }
                if st.hover_row == Some(task_index) {
                    // Postpone (clock) and open-in-Todoist (arrow) glyphs, drawn only.
                    let cx = right - p.s(14);
                    p.circle(cx, cy, p.s(7), None, MUTED);
                    p.line(cx, cy, cx, cy - p.s(4), MUTED, 1);
                    p.line(cx, cy, cx + p.s(3), cy, MUTED, 1);
                    let ax = right - p.s(38);
                    p.line(ax - p.s(4), cy + p.s(4), ax + p.s(4), cy - p.s(4), MUTED, 1);
                    p.line(ax, cy - p.s(4), ax + p.s(4), cy - p.s(4), MUTED, 1);
                    p.line(ax + p.s(4), cy - p.s(4), ax + p.s(4), cy, MUTED, 1);
                    right -= p.s(56);
                }
                p.text(
                    &task.title,
                    rect(pad + p.s(28), top, right, bottom),
                    TEXT,
                    13,
                    false,
                    DT_LEFT | DT_VCENTER | DT_END_ELLIPSIS,
                );
                y = bottom;
                task_index += 1;
            }
        }
    }
    // Quick-add (drawn only in F2).
    let qy = h - p.s(QUICK_H);
    p.fill(rect(0, qy, w, h), BG);
    p.line(pad, qy, w - pad, qy, BORDER, 1);
    p.round(
        rect(pad, qy + p.s(10), w - pad, h - p.s(10)),
        p.s(8),
        SURFACE2,
        BORDER,
    );
    p.text(
        "+  Añadir tarea…",
        rect(pad + p.s(12), qy + p.s(10), w - pad, h - p.s(10)),
        MUTED,
        13,
        false,
        DT_LEFT | DT_VCENTER,
    );
}

unsafe fn draw_calendar(p: &Painter, st: &State, w: i32, mut y: i32) -> i32 {
    let pad = p.s(18);
    let (year, month) = (st.today.year, st.today.month);
    let first = Date::new(year, month, 1);
    let lead = first.weekday_mon0() as i32;
    let days_in_month = Date::new(
        year + (month == 12) as i32,
        if month == 12 { 1 } else { month + 1 },
        1,
    )
    .add_days(-1)
    .day as i32;
    let dots = calendar_dots(&st.tasks, year, month);
    let cell = (w - pad * 2) / 7;
    for (i, d) in ["L", "M", "X", "J", "V", "S", "D"].iter().enumerate() {
        let x = pad + cell * i as i32;
        p.text(
            d,
            rect(x, y, x + cell, y + p.s(22)),
            MUTED,
            11,
            true,
            DT_CENTER | DT_VCENTER,
        );
    }
    y += p.s(24);
    for day in 1..=days_in_month {
        let idx = lead + day - 1;
        let x = pad + cell * (idx % 7);
        let cy = y + p.s(20) * (idx / 7) + p.s(10);
        let cx = x + cell / 2;
        let date = Date::new(year, month, day as u32);
        if date == st.today {
            p.circle(cx, cy, p.s(13), Some(ACCENT), ACCENT);
            p.text(
                &day.to_string(),
                rect(x, cy - p.s(10), x + cell, cy + p.s(10)),
                rgb(0x19, 0x1B, 0x20),
                12,
                true,
                DT_CENTER | DT_VCENTER,
            );
        } else {
            if st.selected_day == Some(date) {
                p.circle(cx, cy, p.s(13), None, ACCENT);
            }
            p.text(
                &day.to_string(),
                rect(x, cy - p.s(10), x + cell, cy + p.s(10)),
                TEXT,
                12,
                false,
                DT_CENTER | DT_VCENTER,
            );
        }
        if dots.contains(&(day as u32)) && date != st.today {
            p.circle(cx, cy + p.s(11), p.s(2), Some(ACCENT), ACCENT);
        }
    }
    let weeks = (lead + days_in_month + 6) / 7;
    y + p.s(20) * weeks + p.s(14)
}

pub unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut client = RECT::default();
    let _ = GetClientRect(hwnd, &mut client);
    let (w, h) = (client.right, client.bottom);
    let mem = CreateCompatibleDC(Some(hdc));
    let bmp = CreateCompatibleBitmap(hdc, w, h);
    let old = SelectObject(mem, bmp.into());
    let dpi = GetDpiForWindow(hwnd);
    let p = Painter {
        dc: mem,
        scale: dpi as f32 / 96.0,
    };
    with_state(|st| draw(&p, st, w, h));
    let _ = BitBlt(hdc, 0, 0, w, h, Some(mem), 0, 0, SRCCOPY);
    SelectObject(mem, old);
    let _ = DeleteObject(bmp.into());
    let _ = DeleteDC(mem);
    let _ = EndPaint(hwnd, &ps);
}

fn invalidate(hwnd: HWND) {
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

pub fn on_mouse_leave(hwnd: HWND) {
    let changed = with_state(|st| {
        let had = st.hover_row.is_some() || st.hover_control.is_some();
        st.hover_row = None;
        st.hover_control = None;
        had
    });
    if changed {
        invalidate(hwnd);
    }
}

unsafe fn track_leave(hwnd: HWND) {
    let mut tme = TRACKMOUSEEVENT {
        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
        dwFlags: TME_LEAVE,
        hwndTrack: hwnd,
        dwHoverTime: 0,
    };
    let _ = TrackMouseEvent(&mut tme);
}

/// Hit-testing mirrors draw(): returns true if the state changed.
pub fn on_mouse_move(hwnd: HWND, x: i32, y: i32) {
    unsafe { track_leave(hwnd) };
    let dpi = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    let s = |v: i32| (v as f32 * dpi).round() as i32;
    let mut client = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut client);
    }
    let w = client.right;
    let lx = (x as f32 / dpi).round() as i32;
    let ly = (y as f32 / dpi).round() as i32;
    let lw = (w as f32 / dpi).round() as i32;
    let changed = with_state(|st| {
        if st.settings_open {
            let g = settings_geom(lw, &st.settings);
            let control = settings_control(&g, lx, ly);
            let changed = st.hover_control != control;
            st.hover_control = control;
            st.hover_row = None;
            return changed;
        }
        let control = if x >= w - s(18) - s(26) && x <= w - s(18) && y >= s(10) && y <= s(44) {
            Some(Control::Gear)
        } else {
            None
        };
        let mut yy = s(HEADER_H) - st.scroll;
        if st.tab == Tab::Calendar {
            yy += s(24 + 20 * 6 + 14);
        }
        let mut idx = 0usize;
        let mut hover = None;
        for row in rows_for(st) {
            match row {
                Row::Header(..) => yy += s(GROUP_H),
                Row::Task(_) => {
                    if y >= yy && y < yy + s(ROW_H) {
                        hover = Some(idx);
                    }
                    yy += s(ROW_H);
                    idx += 1;
                }
            }
        }
        let changed = st.hover_row != hover || st.hover_control != control;
        st.hover_row = hover;
        st.hover_control = control;
        changed
    });
    if changed {
        invalidate(hwnd);
    }
}

pub fn on_click(hwnd: HWND, x: i32, y: i32) {
    let dpi = unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0;
    let s = |v: i32| (v as f32 * dpi).round() as i32;
    let mut client = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut client);
    }
    let w = client.right;
    let lx = (x as f32 / dpi).round() as i32;
    let ly = (y as f32 / dpi).round() as i32;
    let lw = (w as f32 / dpi).round() as i32;
    let mut start_capture = false;
    with_state(|st| {
        if st.settings_open {
            let g = settings_geom(lw, &st.settings);
            let ctrl = settings_control(&g, lx, ly);
            if ctrl != Some(Control::HotkeyField) {
                st.settings.hotkey_capture = false;
            }
            match ctrl {
                Some(Control::Back) => {
                    st.settings_open = false;
                    st.settings.token_input.clear();
                    st.settings.token_editing = false;
                    st.settings.token_focus = false;
                    st.settings.token_status = None;
                    st.settings.hotkey_capture = false;
                    st.settings.hotkey_message = None;
                    st.hover_control = None;
                }
                Some(Control::TokenField) => {
                    st.settings.token_focus = true;
                }
                Some(Control::Save) => {
                    let token = st.settings.token_input.trim().to_string();
                    if !token.is_empty() {
                        if credentials::save_token(&token) {
                            st.settings.token_saved = true;
                            st.settings.token_editing = false;
                            st.settings.token_focus = false;
                            st.settings.token_input.clear();
                            st.settings.token_status = Some("Guardado");
                        } else {
                            st.settings.token_status = Some("No se pudo guardar");
                        }
                    }
                }
                Some(Control::Replace) => {
                    st.settings.token_editing = true;
                    st.settings.token_input.clear();
                    st.settings.token_focus = true;
                    st.settings.token_status = None;
                }
                Some(Control::Delete) => {
                    let _ = credentials::delete_token();
                    st.settings.token_saved = credentials::has_token();
                    st.settings.token_input.clear();
                    if st.settings.token_saved {
                        st.settings.token_status = Some("No se pudo borrar");
                    } else {
                        st.settings.token_editing = false;
                        st.settings.token_focus = false;
                        st.settings.token_status = Some("Token borrado");
                    }
                }
                Some(Control::Cancel) => {
                    st.settings.token_editing = false;
                    st.settings.token_input.clear();
                    st.settings.token_focus = false;
                    st.settings.token_status = None;
                }
                Some(Control::Link) => {
                    st.settings.token_focus = false;
                    credentials::open_token_page();
                }
                Some(Control::HotkeyField) => {
                    st.settings.token_focus = false;
                    st.settings.hotkey_capture = true;
                    st.settings.hotkey_message = None;
                    start_capture = true;
                }
                Some(Control::Startup) => {
                    st.settings.token_focus = false;
                    let target = !st.settings.startup_on;
                    let ok = crate::startup::set_enabled(target);
                    st.settings.startup_on = crate::startup::is_enabled();
                    st.settings.startup_message =
                        if ok { None } else { Some("No se pudo cambiar") };
                }
                _ => {
                    st.settings.token_focus = false;
                }
            }
            return;
        }
        if x >= w - s(18) - s(26) && x <= w - s(18) && y >= s(10) && y <= s(44) {
            refresh_settings(st);
            return;
        }
        // Tabs.
        if y >= s(48) && y <= s(84) {
            let pad = s(18);
            let tab_w = (w - pad * 2) / 3;
            let i = ((x - pad) / tab_w.max(1)).clamp(0, 2);
            st.tab = [Tab::Today, Tab::Upcoming, Tab::Calendar][i as usize];
            st.scroll = 0;
            st.hover_row = None;
            return;
        }
        // Calendar day.
        if st.tab == Tab::Calendar {
            let pad = s(18);
            let cell = (w - pad * 2) / 7;
            let grid_top = s(HEADER_H) + s(24) - st.scroll;
            let col = (x - pad) / cell.max(1);
            let row = (y - grid_top) / s(20).max(1);
            if (0..7).contains(&col) && row >= 0 {
                let first = Date::new(st.today.year, st.today.month, 1);
                let day = row * 7 + col - first.weekday_mon0() as i32 + 1;
                if (1..=31).contains(&day) {
                    let date = Date::new(st.today.year, st.today.month, day as u32);
                    if date.month == st.today.month {
                        st.selected_day = Some(date);
                    }
                }
            }
        }
    });
    if start_capture {
        prime_key_states();
        unsafe {
            SetTimer(Some(hwnd), TIMER_HOTKEY_CAPTURE, 25, None);
        }
    }
    invalidate(hwnd);
}

fn settings_control(g: &SettingsGeom, lx: i32, ly: i32) -> Option<Control> {
    let a = &g.account;
    if point_in(g.back, lx, ly) {
        Some(Control::Back)
    } else if a.field.is_some_and(|r| point_in(r, lx, ly)) {
        Some(Control::TokenField)
    } else if a.save.is_some_and(|r| point_in(r, lx, ly)) {
        Some(Control::Save)
    } else if a.replace.is_some_and(|r| point_in(r, lx, ly)) {
        Some(Control::Replace)
    } else if a.delete.is_some_and(|r| point_in(r, lx, ly)) {
        Some(Control::Delete)
    } else if a.cancel.is_some_and(|r| point_in(r, lx, ly)) {
        Some(Control::Cancel)
    } else if point_in(a.link, lx, ly) {
        Some(Control::Link)
    } else if point_in(g.hotkey_field, lx, ly) {
        Some(Control::HotkeyField)
    } else if point_in(g.startup_row, lx, ly) {
        Some(Control::Startup)
    } else {
        None
    }
}

pub fn on_wheel(hwnd: HWND, delta: i32) {
    with_state(|st| {
        st.scroll = (st.scroll - delta / 2).max(0);
    });
    invalidate(hwnd);
}

pub const TIMER_HOTKEY_CAPTURE: usize = 1;

fn key_down(vk: u16) -> bool {
    (unsafe { GetKeyState(vk as i32) }) < 0
}

/// Key is down now or was pressed since the previous poll (low bit).
fn async_pressed(vk: u16) -> bool {
    ((unsafe { GetAsyncKeyState(vk as i32) } as u16) & 0x8001) != 0
}

fn capture_keys() -> impl Iterator<Item = u16> {
    (u16::from(b'A')..=u16::from(b'Z'))
        .chain(u16::from(b'0')..=u16::from(b'9'))
        .chain(0x70u16..=0x87u16)
}

/// Clears pending "pressed since last read" flags before capture starts.
fn prime_key_states() {
    for vk in [VK_CONTROL, VK_MENU, VK_SHIFT]
        .iter()
        .map(|k| k.0)
        .chain(capture_keys())
    {
        let _ = unsafe { GetAsyncKeyState(vk as i32) };
    }
}

pub fn is_capturing_hotkey() -> bool {
    with_state(|st| st.settings_open && st.settings.hotkey_capture)
}

/// Detects the combo while capture is active. Uses async key state because
/// Windows swallows keys owned by another app's global hotkey before they
/// reach our window. Returns false when the capture is over.
pub fn poll_hotkey_capture(hwnd: HWND) -> bool {
    if !is_capturing_hotkey() {
        return false;
    }
    let ctrl = async_pressed(VK_CONTROL.0);
    let alt = async_pressed(VK_MENU.0);
    let shift = async_pressed(VK_SHIFT.0);
    let mut pressed = None;
    for vk in capture_keys() {
        if async_pressed(vk) && pressed.is_none() {
            pressed = Some(vk);
        }
    }
    let Some(vk) = pressed else {
        return true;
    };
    let Some(hotkey) = Hotkey::new(ctrl, alt, shift, u32::from(vk)) else {
        return true;
    };
    let registered = unsafe { crate::panel::try_change_hotkey(hwnd, hotkey) };
    with_state(|st| {
        st.settings.hotkey_capture = false;
        if registered {
            st.settings.hotkey = hotkey;
            st.settings.hotkey_message = if crate::config::save_hotkey(&hotkey) {
                None
            } else {
                Some("No se pudo guardar el atajo")
            };
        } else {
            st.settings.hotkey_message = Some("Ese atajo ya está en uso");
        }
    });
    invalidate(hwnd);
    false
}

/// Keyboard handling before the default Esc-hides behaviour. Returns true
/// if the key was consumed.
pub fn on_keydown(hwnd: HWND, vk: u16) -> bool {
    if is_capturing_hotkey() {
        if vk == VK_ESCAPE.0 {
            with_state(|st| st.settings.hotkey_capture = false);
            invalidate(hwnd);
        }
        // Combos are detected by poll_hotkey_capture so swallowed ones count.
        return true;
    }
    let ctrl = key_down(VK_CONTROL.0);
    if !ctrl || vk != VK_V.0 {
        return false;
    }
    let mut handled = false;
    let changed = with_state(|st| {
        if !st.settings_open || !st.settings.token_focus {
            return false;
        }
        handled = true;
        if let Some(text) = unsafe { util::clipboard_text() } {
            let mut changed = false;
            for ch in text
                .chars()
                .filter(|c| !c.is_control() && !c.is_whitespace())
            {
                if st.settings.token_input.len() < 512 {
                    st.settings.token_input.push(ch);
                    changed = true;
                }
            }
            return changed;
        }
        false
    });
    if changed {
        invalidate(hwnd);
    }
    handled
}

/// Character input for the custom-drawn token field.
pub fn on_char(hwnd: HWND, ch: u32) {
    let changed = with_state(|st| {
        if !st.settings_open || !st.settings.token_focus {
            return false;
        }
        if ch == 8 {
            return st.settings.token_input.pop().is_some();
        }
        let Some(c) = char::from_u32(ch) else {
            return false;
        };
        if c.is_control() || st.settings.token_input.len() >= 512 {
            return false;
        }
        st.settings.token_input.push(c);
        true
    });
    if changed {
        invalidate(hwnd);
    }
}
