//! Panel face and settings, drawn with Direct2D + DirectWrite (antialiased,
//! DPI-scaled) over real Todoist data cached locally. One window, one state
//! machine; network work is dispatched to `sync` background threads.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::time::{Duration, Instant};

use blink_core::{calendar_dots, tasks_on, today_view, upcoming_view, Date, Hotkey, Task};
use windows::core::{w, Interface};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_IGNORE, D2D1_COLOR_F, D2D1_PIXEL_FORMAT, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1DCRenderTarget, ID2D1Factory, ID2D1RenderTarget,
    D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    D2D1_DRAW_TEXT_OPTIONS_NONE, D2D1_ELLIPSE, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_FEATURE_LEVEL_DEFAULT, D2D1_RENDER_TARGET_PROPERTIES, D2D1_RENDER_TARGET_TYPE_SOFTWARE,
    D2D1_ROUNDED_RECT, D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_MEASURING_MODE_NATURAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, HDC, PAINTSTRUCT};
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICBitmapDecoder,
    IWICBitmapFrameDecode, IWICFormatConverter, IWICImagingFactory, IWICStream,
    WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom, WICDecodeMetadataCacheOnDemand,
};
use windows::Win32::System::Com::CoCreateInstance;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_BACK,
    VK_CONTROL, VK_ESCAPE, VK_MENU, VK_RETURN, VK_SHIFT, VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, KillTimer, SetTimer};
use windows_numerics::Vector2;

use crate::api::ApiError;
use crate::cache::{self, CacheData};
use crate::ico;
use crate::sync::{self, Event};
use crate::{clock, credentials, util};

const PAD: i32 = 18;
const HEADER_H: i32 = 96;
const BANNER_SPACE: i32 = 38;
const QUICK_H: i32 = 54;
const GROUP_H: i32 = 28;
const ROW_H: i32 = 40;
const ROW_H_WHEN: i32 = 46;
const STALE_SECS: i64 = 60;

const DAYS: [&str; 7] = [
    "lunes",
    "martes",
    "miércoles",
    "jueves",
    "viernes",
    "sábado",
    "domingo",
];
const DAYS_SHORT: [&str; 7] = ["Lun", "Mar", "Mié", "Jue", "Vie", "Sáb", "Dom"];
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
const MONTHS_SHORT: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
];
const MONTHS_CAP: [&str; 12] = [
    "Enero",
    "Febrero",
    "Marzo",
    "Abril",
    "Mayo",
    "Junio",
    "Julio",
    "Agosto",
    "Septiembre",
    "Octubre",
    "Noviembre",
    "Diciembre",
];

#[derive(Clone, Copy, PartialEq, Eq)]
struct Color(u8, u8, u8);

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color(r, g, b)
}

fn fade_color(c: Color, progress: f32) -> Color {
    let t = progress.clamp(0.0, 1.0);
    Color(
        (c.0 as f32 + (BG.0 as f32 - c.0 as f32) * t).round() as u8,
        (c.1 as f32 + (BG.1 as f32 - c.1 as f32) * t).round() as u8,
        (c.2 as f32 + (BG.2 as f32 - c.2 as f32) * t).round() as u8,
    )
}

const BG: Color = rgb(0x19, 0x1B, 0x20);
const SURFACE: Color = rgb(0x22, 0x25, 0x2B);
const SURFACE2: Color = rgb(0x25, 0x28, 0x30);
const BORDER: Color = rgb(0x30, 0x34, 0x3C);
const TEXT: Color = rgb(0xEC, 0xEE, 0xF2);
const MUTED: Color = rgb(0x92, 0x98, 0xA3);
const ACCENT: Color = rgb(0xFF, 0x7B, 0x1D);
const ACCENT_HOVER: Color = rgb(0xFF, 0x8D, 0x3D);
const BORDER_HOVER: Color = rgb(0x45, 0x4B, 0x57);
const HOVER: Color = rgb(0x2E, 0x33, 0x3D);

const T_LEFT: u32 = 0;
const T_CENTER: u32 = 1;
const T_RIGHT: u32 = 2;
const T_ELLIPSIS: u32 = 4;
const T_MASK: u32 = 3;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Today,
    Upcoming,
    Calendar,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Control {
    Refresh,
    TokenField,
    Save,
    Replace,
    Delete,
    Cancel,
    Link,
    HotkeyField,
    Startup,
    Connect,
    BannerRetry,
    BannerSettings,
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

#[derive(Clone, Copy)]
struct Banner {
    text: &'static str,
    settings: bool,
    retry: bool,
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
    connected: bool,
    syncing: bool,
    last_sync: Option<i64>,
    sync_token: Option<String>,
    error: Option<Banner>,
    pending_sync: bool,
    generation: u64,
    quick_input: String,
    quick_focus: bool,
    quick_pending: bool,
    quick_confirmation: Option<String>,
    quick_confirmation_until: Option<Instant>,
    caret_visible: bool,
    pending_complete: HashSet<String>,
    pending_postpone: HashSet<String>,
    complete_flash: Option<String>,
    complete_flash_until: Option<Instant>,
    postpone_flash: Option<String>,
    postpone_flash_until: Option<Instant>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    static RENDERER: RefCell<Renderer> = const { RefCell::new(Renderer::new()) };
    static CTRL_BACKSPACE_CONSUMED: Cell<bool> = const { Cell::new(false) };
}

struct Renderer {
    factory: Option<ID2D1Factory>,
    dwrite: Option<IDWriteFactory>,
    target: Option<ID2D1DCRenderTarget>,
    app_icon: Option<ID2D1Bitmap>,
}

impl Renderer {
    const fn new() -> Self {
        Self {
            factory: None,
            dwrite: None,
            target: None,
            app_icon: None,
        }
    }

    /// A DC render target rasterises in software straight onto the window's
    /// paint DC: it keeps Direct2D/DirectWrite antialiasing without loading
    /// the D3D11 driver stack, so the resident app stays a few MB.
    unsafe fn ensure(&mut self) {
        if self.factory.is_none() {
            self.factory =
                D2D1CreateFactory::<ID2D1Factory>(D2D1_FACTORY_TYPE_SINGLE_THREADED, None).ok();
        }
        if self.dwrite.is_none() {
            self.dwrite = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED).ok();
        }
        if self.target.is_some() && self.app_icon.is_some() {
            return;
        }
        let Some(factory) = self.factory.as_ref() else {
            return;
        };
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_IGNORE,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            usage: Default::default(),
            minLevel: D2D1_FEATURE_LEVEL_DEFAULT,
        };
        if self.target.is_none() {
            if let Ok(target) = factory.CreateDCRenderTarget(&props) {
                target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE);
                self.target = Some(target);
            }
        }
        if self.app_icon.is_none() {
            let ico_bytes = include_bytes!("../../../assets/icon/blink.ico");
            if let (Some(entry), Some(target)) = (ico::pick(ico_bytes, 32), self.target.as_ref()) {
                if let Ok(bitmap) = Self::load_app_icon_from_ico(target, entry.data) {
                    self.app_icon = Some(bitmap);
                }
            }
        }
    }

    /// Loads app icon from ICO entry bytes (PNG or BMP) into a D2D1Bitmap.
    /// Uses WIC (Windows Imaging Component) to decode the image.
    unsafe fn load_app_icon_from_ico(
        target: &ID2D1DCRenderTarget,
        ico_entry_data: &[u8],
    ) -> Result<ID2D1Bitmap, windows::core::Error> {
        // Create WIC imaging factory
        let wic_factory: IWICImagingFactory = CoCreateInstance(
            &CLSID_WICImagingFactory,
            None,
            windows::Win32::System::Com::CLSCTX_INPROC_SERVER,
        )?;

        // Create stream from memory
        let stream: IWICStream = wic_factory.CreateStream()?;
        stream.InitializeFromMemory(ico_entry_data)?;

        // Create decoder (auto-detect PNG or BMP)
        let decoder: IWICBitmapDecoder = wic_factory.CreateDecoderFromStream(
            &stream,
            std::ptr::null(),
            WICDecodeMetadataCacheOnDemand,
        )?;

        // Get first frame
        let frame: IWICBitmapFrameDecode = decoder.GetFrame(0)?;

        // Convert to 32bpp PBGRA (premultiplied alpha) for D2D
        let converter: IWICFormatConverter = wic_factory.CreateFormatConverter()?;
        converter.Initialize(
            &frame,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;

        // Create D2D bitmap from WIC bitmap
        target
            .cast::<ID2D1RenderTarget>()?
            .CreateBitmapFromWicBitmap(&converter, None)
    }
}

pub fn release_render() {
    RENDERER.with(|r| {
        let mut renderer = r.borrow_mut();
        renderer.target = None;
        renderer.app_icon = None;
    });
}

fn today() -> Date {
    let st = unsafe { GetLocalTime() };
    Date::new(st.wYear as i32, st.wMonth as u32, st.wDay as u32)
}

fn fresh_state() -> State {
    let today = today();
    let connected = credentials::has_token();
    let cached = cache::load();
    let (tasks, sync_token, last_sync) = match cached {
        Some(c) => (c.tasks, Some(c.sync_token), c.last_sync),
        None => (Vec::new(), None, None),
    };
    State {
        tab: Tab::Today,
        settings_open: false,
        settings: SettingsState {
            token_saved: connected,
            ..Default::default()
        },
        hover_control: None,
        hover_row: None,
        scroll: 0,
        selected_day: Some(today),
        tasks,
        today,
        connected,
        syncing: false,
        last_sync,
        sync_token,
        error: None,
        pending_sync: false,
        generation: 0,
        quick_input: String::new(),
        quick_focus: false,
        quick_pending: false,
        quick_confirmation: None,
        quick_confirmation_until: None,
        caret_visible: false,
        pending_complete: HashSet::new(),
        pending_postpone: HashSet::new(),
        complete_flash: None,
        complete_flash_until: None,
        postpone_flash: None,
        postpone_flash_until: None,
    }
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let st = s.get_or_insert_with(fresh_state);
        f(st)
    })
}

pub fn reset_on_show(hwnd: HWND) {
    let stale = with_state(|st| {
        let new_today = today();
        if st.today != new_today && st.selected_day == Some(st.today) {
            st.selected_day = Some(new_today);
        }
        st.today = new_today;
        st.settings_open = false;
        st.scroll = 0;
        st.hover_row = None;
        st.hover_control = None;
        st.quick_focus = false;
        st.caret_visible = false;
        st.quick_confirmation = None;
        st.connected = credentials::has_token();
        st.settings.token_saved = st.connected;
        st.connected
            && !st.syncing
            && (st.error.is_some()
                || st
                    .last_sync
                    .map(|t| clock::now_unix() - t >= STALE_SECS)
                    .unwrap_or(true))
    });
    if stale {
        let (generation, token, tasks) =
            with_state(|st| (st.generation, st.sync_token.clone(), st.tasks.clone()));
        trigger_sync(hwnd, generation, token, tasks);
    }
    invalidate(hwnd);
}

pub fn periodic_sync(hwnd: HWND) {
    let (should, generation, token, tasks) = with_state(|st| {
        (
            st.connected && !st.syncing,
            st.generation,
            st.sync_token.clone(),
            st.tasks.clone(),
        )
    });
    if should {
        trigger_sync(hwnd, generation, token, tasks);
    }
    feedback_timer(hwnd);
}

pub fn feedback_timer(hwnd: HWND) {
    let mut sync_after = false;
    let mut active = false;
    let mut remove_complete = None;
    with_state(|st| {
        let now = Instant::now();
        if st.complete_flash_until.is_some_and(|until| now >= until) {
            let id = st.complete_flash.take();
            st.complete_flash_until = None;
            if let Some(id) = id {
                if let Some(task) = st.tasks.iter().find(|task| task.id == id) {
                    if !task.recurring {
                        remove_complete = Some(id);
                    }
                }
            }
            sync_after = true;
        }
        if st.postpone_flash_until.is_some_and(|until| now >= until) {
            st.postpone_flash = None;
            st.postpone_flash_until = None;
        }
        if st
            .quick_confirmation_until
            .is_some_and(|until| now >= until)
        {
            st.quick_confirmation = None;
            st.quick_confirmation_until = None;
        }
        active = st.complete_flash.is_some()
            || st.postpone_flash.is_some()
            || st.quick_confirmation.is_some();
    });
    if let Some(id) = remove_complete {
        with_state(|st| {
            st.tasks.retain(|task| task.id != id);
            persist_cache(st);
        });
    }
    if sync_after {
        let (generation, token, tasks) =
            with_state(|st| (st.generation, st.sync_token.clone(), st.tasks.clone()));
        trigger_sync(hwnd, generation, token, tasks);
    }
    if !active {
        unsafe {
            let _ = KillTimer(Some(hwnd), TIMER_FEEDBACK);
        }
    }
    invalidate(hwnd);
}

pub fn caret_timer(hwnd: HWND) {
    let active = with_state(|st| {
        let active = st.quick_focus || (st.settings_open && st.settings.token_focus);
        if active {
            st.caret_visible = !st.caret_visible;
        } else {
            st.caret_visible = false;
        }
        active
    });
    if !active {
        unsafe {
            let _ = KillTimer(Some(hwnd), TIMER_CARET);
        }
    }
    invalidate(hwnd);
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
    st.quick_focus = false;
}

pub fn open_settings() {
    with_state(refresh_settings);
}

struct Painter<'a> {
    rt: &'a ID2D1DCRenderTarget,
    dwrite: &'a IDWriteFactory,
    scale: f32,
}

impl<'a> Painter<'a> {
    fn p(&self, v: i32) -> f32 {
        v as f32 * self.scale
    }

    fn color(c: Color) -> D2D1_COLOR_F {
        D2D1_COLOR_F {
            r: c.0 as f32 / 255.0,
            g: c.1 as f32 / 255.0,
            b: c.2 as f32 / 255.0,
            a: 1.0,
        }
    }

    fn brush(&self, c: Color) -> Option<windows::Win32::Graphics::Direct2D::ID2D1SolidColorBrush> {
        let cf = Self::color(c);
        unsafe { self.rt.CreateSolidColorBrush(&cf, None).ok() }
    }

    fn dr(&self, r: RECT) -> D2D_RECT_F {
        D2D_RECT_F {
            left: self.p(r.left),
            top: self.p(r.top),
            right: self.p(r.right),
            bottom: self.p(r.bottom),
        }
    }

    fn fill(&self, r: RECT, color: Color) {
        if let Some(b) = self.brush(color) {
            let dr = self.dr(r);
            unsafe {
                self.rt.FillRectangle(&dr, &b);
            }
        }
    }

    fn round(&self, r: RECT, radius: i32, fill: Color, border: Color) {
        let rr = D2D1_ROUNDED_RECT {
            rect: self.dr(r),
            radiusX: self.p(radius),
            radiusY: self.p(radius),
        };
        unsafe {
            if let Some(b) = self.brush(fill) {
                self.rt.FillRoundedRectangle(&rr, &b);
            }
            if fill != border {
                if let Some(pen) = self.brush(border) {
                    self.rt.DrawRoundedRectangle(&rr, &pen, self.scale, None);
                }
            }
        }
    }

    fn stroke_round(&self, r: RECT, radius: i32, border: Color) {
        let rr = D2D1_ROUNDED_RECT {
            rect: self.dr(r),
            radiusX: self.p(radius),
            radiusY: self.p(radius),
        };
        if let Some(pen) = self.brush(border) {
            unsafe {
                self.rt.DrawRoundedRectangle(&rr, &pen, self.scale, None);
            }
        }
    }

    fn circle(&self, cx: i32, cy: i32, rad: i32, fill: Option<Color>, border: Color) {
        let ellipse = D2D1_ELLIPSE {
            point: Vector2::new(self.p(cx), self.p(cy)),
            radiusX: self.p(rad),
            radiusY: self.p(rad),
        };
        unsafe {
            if let Some(c) = fill {
                if let Some(b) = self.brush(c) {
                    self.rt.FillEllipse(&ellipse, &b);
                }
            } else if let Some(pen) = self.brush(border) {
                self.rt
                    .DrawEllipse(&ellipse, &pen, self.scale.max(1.0), None);
            }
        }
    }

    fn line(&self, x1: i32, y1: i32, x2: i32, y2: i32, color: Color, width: i32) {
        if let Some(b) = self.brush(color) {
            unsafe {
                self.rt.DrawLine(
                    Vector2::new(self.p(x1), self.p(y1)),
                    Vector2::new(self.p(x2), self.p(y2)),
                    &b,
                    self.p(width.max(1)),
                    None,
                );
            }
        }
    }

    fn text_format(
        &self,
        size: i32,
        bold: bool,
        flags: u32,
    ) -> Option<windows::Win32::Graphics::DirectWrite::IDWriteTextFormat> {
        let align = match flags & T_MASK {
            T_CENTER => DWRITE_TEXT_ALIGNMENT_CENTER,
            T_RIGHT => DWRITE_TEXT_ALIGNMENT_TRAILING,
            _ => DWRITE_TEXT_ALIGNMENT_LEADING,
        };
        let weight = if bold {
            DWRITE_FONT_WEIGHT_SEMI_BOLD
        } else {
            DWRITE_FONT_WEIGHT_NORMAL
        };
        let format = unsafe {
            self.dwrite
                .CreateTextFormat(
                    w!("Segoe UI"),
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    self.p(size),
                    w!("es-ES"),
                )
                .ok()?
        };
        unsafe {
            let _ = format.SetTextAlignment(align);
            let _ = format.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER);
            let _ = format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            if flags & T_ELLIPSIS != 0 {
                if let Ok(sign) = self.dwrite.CreateEllipsisTrimmingSign(&format) {
                    let trimming = DWRITE_TRIMMING {
                        granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                        delimiter: 0,
                        delimiterCount: 0,
                    };
                    let _ = format.SetTrimming(&trimming, &sign);
                }
            }
        }
        Some(format)
    }

    fn text(&self, text: &str, r: RECT, color: Color, size: i32, bold: bool, flags: u32) {
        if text.is_empty() {
            return;
        }
        let Some(format) = self.text_format(size, bold, flags) else {
            return;
        };
        let Some(brush) = self.brush(color) else {
            return;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        let dr = self.dr(r);
        unsafe {
            self.rt.DrawText(
                &wide,
                &format,
                &dr,
                &brush,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
    }

    fn text_width(&self, text: &str, size: i32, bold: bool) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let Some(format) = self.text_format(size, bold, T_LEFT) else {
            return 0.0;
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        let Ok(layout) = (unsafe {
            self.dwrite
                .CreateTextLayout(&wide, &format, 10_000.0, 100.0)
        }) else {
            return 0.0;
        };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        if unsafe { layout.GetMetrics(&mut metrics) }.is_ok() {
            metrics.widthIncludingTrailingWhitespace / self.scale
        } else {
            0.0
        }
    }

    fn push_clip(&self, r: RECT) {
        let dr = self.dr(r);
        unsafe {
            self.rt
                .PushAxisAlignedClip(&dr, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }

    fn pop_clip(&self) {
        unsafe {
            self.rt.PopAxisAlignedClip();
        }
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

fn point_in(r: RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

fn content_top(st: &State) -> i32 {
    HEADER_H + if st.error.is_some() { BANNER_SPACE } else { 0 }
}

fn bottom_limit(st: &State, lh: i32) -> i32 {
    if st.connected {
        lh - QUICK_H
    } else {
        lh
    }
}

fn day_label(day: Date) -> String {
    format!(
        "{}, {} {}",
        DAYS_SHORT[day.weekday_mon0() as usize],
        day.day,
        MONTHS_SHORT[(day.month - 1) as usize]
    )
}

fn format_sync_age(last_sync: Option<i64>, today: Date, syncing: bool) -> String {
    if syncing {
        return "Sincronizando…".to_string();
    }
    let Some(unix) = last_sync else {
        return "Sin sincronizar".to_string();
    };
    let (date, minutes) = clock::unix_to_local(unix);
    let time = clock::format_minutes(minutes);
    if date == today {
        format!("Actualizado {time}")
    } else {
        format!(
            "Actualizado {} {} · {time}",
            date.day,
            MONTHS_SHORT[(date.month - 1) as usize]
        )
    }
}

enum Row<'a> {
    Header(String),
    Hint(String),
    Task(&'a Task, Option<String>),
}

struct RowFeedback<'a> {
    pending_complete: &'a HashSet<String>,
    pending_postpone: &'a HashSet<String>,
    complete_flash: Option<&'a str>,
    postpone_flash: Option<&'a str>,
    complete_flash_progress: f32,
}

fn row_height(row: &Row) -> i32 {
    match row {
        Row::Header(_) => GROUP_H,
        Row::Hint(_) => GROUP_H,
        Row::Task(_, Some(_)) => ROW_H_WHEN,
        Row::Task(_, None) => ROW_H,
    }
}

fn overdue_when(task: &Task, today: Date) -> Option<String> {
    let due = task.due?;
    let day = if due == today.add_days(-1) {
        "Ayer".to_string()
    } else {
        format!("{} {}", due.day, MONTHS_SHORT[(due.month - 1) as usize])
    };
    Some(match task.due_minutes {
        Some(m) => format!("{day}, {}", clock::format_minutes(m)),
        None => day,
    })
}

fn rows_for(st: &State) -> Vec<Row<'_>> {
    let mut rows = Vec::new();
    match st.tab {
        Tab::Today => {
            let v = today_view(&st.tasks, st.today);
            if !v.overdue.is_empty() {
                rows.push(Row::Header(format!("Atrasadas · {}", v.overdue.len())));
                for task in v.overdue {
                    rows.push(Row::Task(task, overdue_when(task, st.today)));
                }
            }
            if !v.today.is_empty() {
                rows.push(Row::Header(format!("Hoy · {}", v.today.len())));
                for task in v.today {
                    rows.push(Row::Task(task, task.due_minutes.map(clock::format_minutes)));
                }
            }
        }
        Tab::Upcoming => {
            for (day, tasks) in upcoming_view(&st.tasks, st.today) {
                let label = if day == st.today.add_days(1) {
                    format!("Mañana · {}", day_label(day))
                } else {
                    day_label(day)
                };
                rows.push(Row::Header(label));
                for task in tasks {
                    rows.push(Row::Task(task, task.due_minutes.map(clock::format_minutes)));
                }
            }
        }
        Tab::Calendar => {
            if let Some(day) = st.selected_day {
                let label = if day == st.today {
                    format!(
                        "Hoy, {} {}",
                        day.day,
                        MONTHS_SHORT[(day.month - 1) as usize]
                    )
                } else {
                    day_label(day)
                };
                rows.push(Row::Header(label));
                let tasks = tasks_on(&st.tasks, day);
                if tasks.is_empty() {
                    rows.push(Row::Hint("Sin tareas este día.".into()));
                } else {
                    for task in tasks {
                        rows.push(Row::Task(task, task.due_minutes.map(clock::format_minutes)));
                    }
                }
            }
        }
    }
    rows
}

struct CalGeom {
    month_y: i32,
    dow_y: i32,
    grid_top: i32,
    row_h: i32,
    cell_w: i32,
    lead: i32,
    days: i32,
    bottom: i32,
}

fn cal_geom(lw: i32, today: Date, top: i32) -> CalGeom {
    let first = Date::new(today.year, today.month, 1);
    let lead = first.weekday_mon0() as i32;
    let days = Date::new(
        today.year + (today.month == 12) as i32,
        if today.month == 12 {
            1
        } else {
            today.month + 1
        },
        1,
    )
    .add_days(-1)
    .day as i32;
    let weeks = (lead + days + 6) / 7;
    let row_h = 34;
    let grid_top = top + 46;
    CalGeom {
        month_y: top,
        dow_y: top + 24,
        grid_top,
        row_h,
        cell_w: (lw - PAD * 2) / 7,
        lead,
        days,
        bottom: grid_top + weeks * row_h + 10,
    }
}

struct BannerGeom {
    rect: RECT,
    retry: Option<RECT>,
    settings: Option<RECT>,
}

fn banner_geom(lw: i32, banner: Banner) -> BannerGeom {
    let r = rect(PAD, 94, lw - PAD, 126);
    let mut right = r.right - 10;
    let retry = banner.retry.then(|| {
        let rr = rect(right - 62, r.top + 4, right, r.bottom - 4);
        right -= 68;
        rr
    });
    let settings = banner
        .settings
        .then(|| rect(right - 50, r.top + 4, right, r.bottom - 4));
    BannerGeom {
        rect: r,
        retry,
        settings,
    }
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
    let left = PAD;
    let right = (lw - PAD).max(left + 1);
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

fn settings_control(g: &SettingsGeom, lx: i32, ly: i32) -> Option<Control> {
    let a = &g.account;
    if a.field.is_some_and(|r| point_in(r, lx, ly)) {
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

fn connect_button(lw: i32, lh: i32) -> RECT {
    let base_y = (HEADER_H + lh) / 2;
    rect(lw / 2 - 75, base_y + 26, lw / 2 + 75, base_y + 60)
}

unsafe fn draw_input(
    p: &Painter,
    r: RECT,
    text: &str,
    placeholder: &str,
    focused: bool,
    hovered: bool,
    caret_visible: bool,
) {
    let border = if focused {
        ACCENT
    } else if hovered {
        BORDER_HOVER
    } else {
        BORDER
    };
    p.round(r, 8, SURFACE2, border);
    let inner = rect(r.left + 12, r.top, r.right - 10, r.bottom);
    let label = if text.is_empty() { placeholder } else { text };
    let color = if text.is_empty() { MUTED } else { TEXT };
    p.text(label, inner, color, 13, false, T_LEFT | T_ELLIPSIS);
    if focused && caret_visible {
        let w = p.text_width(text, 13, false);
        let caret_x = (r.left as f32 + 12.0 + w + 1.0).min(r.right as f32 - 10.0) as i32;
        let cy = (r.top + r.bottom) / 2;
        p.line(caret_x, cy - 8, caret_x, cy + 8, ACCENT, 1);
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
    p.round(r, 8, fill, border);
    p.text(label, r, text_color, 13, primary, T_CENTER);
}

unsafe fn draw_section_label(p: &Painter, label: &str, lw: i32, y: i32) {
    p.text(
        label,
        rect(PAD, y, lw - PAD, y + 14),
        MUTED,
        11,
        true,
        T_LEFT,
    );
}

unsafe fn draw_settings(p: &Painter, st: &State, lw: i32, lh: i32) {
    p.fill(rect(0, 0, lw, lh), BG);
    let g = settings_geom(lw, &st.settings);
    let hover = st.hover_control;

    p.text(
        "Ajustes",
        rect(PAD, 10, lw - PAD, 40),
        TEXT,
        19,
        true,
        T_LEFT,
    );
    p.line(PAD, 50, lw - PAD, 50, BORDER, 1);

    draw_section_label(p, "CUENTA", lw, g.account_label_y);
    let a = &g.account;
    let saved = st.settings.token_saved && !st.settings.token_editing;
    if saved {
        if let Some(r) = a.saved_text {
            p.text("Token guardado", r, TEXT, 13, false, T_LEFT);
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
            st.caret_visible,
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
        a.link,
        link_color,
        12,
        false,
        T_LEFT,
    );
    if let Some(cancel) = a.cancel {
        let color = if hover == Some(Control::Cancel) {
            TEXT
        } else {
            MUTED
        };
        p.text("Cancelar", cancel, color, 12, false, T_RIGHT);
    }
    if let Some(msg) = st.settings.token_status {
        p.text(msg, a.status, ACCENT, 12, false, T_RIGHT);
    }
    draw_section_label(p, "ATAJO", lw, g.atajo_label_y);
    if st.settings.hotkey_capture {
        draw_input(
            p,
            g.hotkey_field,
            "",
            "Pulsa una combinación…",
            true,
            false,
            st.caret_visible,
        );
    } else {
        let label = st.settings.hotkey.label();
        draw_input(
            p,
            g.hotkey_field,
            &label,
            "",
            false,
            hover == Some(Control::HotkeyField),
            st.caret_visible,
        );
    }
    if let Some(msg) = st.settings.hotkey_message {
        p.text(msg, g.hotkey_msg, ACCENT, 12, false, T_LEFT);
    }
    draw_section_label(p, "INICIO", lw, g.inicio_label_y);
    if hover == Some(Control::Startup) {
        p.round(
            rect(12, g.startup_row.top, lw - 12, g.startup_row.bottom),
            8,
            SURFACE,
            SURFACE,
        );
    }
    let row = g.startup_row;
    p.text(
        "Arrancar con Windows",
        rect(row.left, row.top, row.right - 50, row.bottom),
        TEXT,
        13,
        false,
        T_LEFT,
    );
    let toggle = g.startup_toggle;
    let track = if st.settings.startup_on {
        ACCENT
    } else {
        BORDER
    };
    p.round(toggle, 10, track, track);
    let cy = (toggle.top + toggle.bottom) / 2;
    let cx = if st.settings.startup_on {
        toggle.right - 10
    } else {
        toggle.left + 10
    };
    p.circle(cx, cy, 7, Some(TEXT), TEXT);
    if let Some(msg) = st.settings.startup_message {
        p.text(msg, g.startup_msg, ACCENT, 12, false, T_LEFT);
    }
}

unsafe fn draw_empty_state(p: &Painter, lw: i32, lh: i32, title: &str, subtitle: &str) {
    let base_y = (HEADER_H + lh) / 2;
    p.text(
        "✓",
        rect(0, base_y - 84, lw, base_y - 42),
        ACCENT,
        34,
        true,
        T_CENTER,
    );
    p.text(
        title,
        rect(0, base_y - 30, lw, base_y - 6),
        TEXT,
        14,
        true,
        T_CENTER,
    );
    p.text(
        subtitle,
        rect(0, base_y - 2, lw, base_y + 20),
        MUTED,
        12,
        false,
        T_CENTER,
    );
}

unsafe fn draw_banner(p: &Painter, lw: i32, banner: Banner, hover: Option<Control>) {
    let g = banner_geom(lw, banner);
    p.round(g.rect, 8, SURFACE, BORDER);
    let mut text_right = g.rect.right - 10;
    if let Some(r) = g.settings {
        p.text(
            "Ajustes",
            r,
            if hover == Some(Control::BannerSettings) {
                ACCENT_HOVER
            } else {
                ACCENT
            },
            11,
            true,
            T_RIGHT,
        );
        text_right = text_right.min(r.left - 8);
    }
    if let Some(r) = g.retry {
        p.text(
            "Reintentar",
            r,
            if hover == Some(Control::BannerRetry) {
                ACCENT_HOVER
            } else {
                ACCENT
            },
            11,
            true,
            T_RIGHT,
        );
        text_right = text_right.min(r.left - 8);
    }
    p.text(
        banner.text,
        rect(g.rect.left + 10, g.rect.top, text_right, g.rect.bottom),
        TEXT,
        11,
        false,
        T_LEFT | T_ELLIPSIS,
    );
}

unsafe fn draw_calendar(p: &Painter, st: &State, lw: i32, top: i32) -> i32 {
    let g = cal_geom(lw, st.today, top);
    let title = format!(
        "{} {}",
        MONTHS_CAP[(st.today.month - 1) as usize],
        st.today.year
    );
    p.text(
        &title,
        rect(PAD, g.month_y, lw - PAD, g.month_y + 22),
        TEXT,
        13,
        true,
        T_CENTER,
    );
    for (i, d) in ["L", "M", "X", "J", "V", "S", "D"].iter().enumerate() {
        let x = PAD + g.cell_w * i as i32;
        p.text(
            d,
            rect(x, g.dow_y, x + g.cell_w, g.dow_y + 18),
            MUTED,
            11,
            true,
            T_CENTER,
        );
    }
    let dots = calendar_dots(&st.tasks, st.today.year, st.today.month);
    for day in 1..=g.days {
        let idx = g.lead + day - 1;
        let x = PAD + g.cell_w * (idx % 7);
        let row_top = g.grid_top + g.row_h * (idx / 7);
        let cx = x + g.cell_w / 2;
        let cy = row_top + g.row_h / 2;
        let date = Date::new(st.today.year, st.today.month, day as u32);
        if date == st.today {
            p.circle(cx, cy, 12, Some(ACCENT), ACCENT);
            p.text(
                &day.to_string(),
                rect(x, cy - 10, x + g.cell_w, cy + 10),
                BG,
                12,
                true,
                T_CENTER,
            );
        } else {
            if st.selected_day == Some(date) {
                p.circle(cx, cy, 12, None, ACCENT);
            }
            p.text(
                &day.to_string(),
                rect(x, cy - 10, x + g.cell_w, cy + 10),
                TEXT,
                12,
                false,
                T_CENTER,
            );
        }
        if dots.contains(&(day as u32)) && date != st.today {
            p.circle(cx, cy + 16, 2, Some(ACCENT), ACCENT);
        }
    }
    g.bottom
}

unsafe fn draw_row(
    p: &Painter,
    lw: i32,
    row: &Row<'_>,
    y: i32,
    hovered: bool,
    feedback: &RowFeedback<'_>,
) {
    match row {
        Row::Header(label) => {
            p.round(rect(PAD, y + 7, PAD + 3, y + 21), 1, ACCENT, ACCENT);
            p.text(
                label,
                rect(PAD + 10, y, lw - PAD, y + GROUP_H),
                TEXT,
                11,
                true,
                T_LEFT,
            );
        }
        Row::Hint(label) => {
            p.text(
                label,
                rect(PAD + 10, y, lw - PAD, y + GROUP_H),
                MUTED,
                11,
                false,
                T_LEFT,
            );
        }
        Row::Task(task, when) => {
            let h = if when.is_some() { ROW_H_WHEN } else { ROW_H };
            let top = y;
            let bottom = y + h;
            if hovered {
                p.round(
                    rect(PAD - 6, top + 2, lw - PAD + 6, bottom - 2),
                    10,
                    SURFACE,
                    SURFACE,
                );
            }
            let check_cx = PAD + 9;
            let check_cy = top + h / 2;
            let pending = feedback.pending_complete.contains(&task.id)
                || feedback.pending_postpone.contains(&task.id);
            let is_complete_flash = feedback.complete_flash == Some(task.id.as_str());
            let is_postpone_flash = feedback.postpone_flash == Some(task.id.as_str());
            let row_fade = |c: Color| fade_color(c, feedback.complete_flash_progress);
            let check_fill = if is_complete_flash {
                row_fade(ACCENT)
            } else {
                ACCENT
            };
            let check_border = if is_complete_flash {
                row_fade(ACCENT)
            } else {
                ACCENT
            };
            let check_mark = if is_complete_flash {
                row_fade(TEXT)
            } else {
                BG
            };
            if pending {
                let cx = PAD + 9;
                let cy = top + h / 2;
                p.circle(cx, cy, 8, Some(MUTED), ACCENT);
            } else if is_complete_flash {
                // Complete flash: filled orange circle with white checkmark
                p.circle(check_cx, check_cy, 8, Some(check_fill), check_border);
                // White checkmark
                p.line(
                    check_cx - 3,
                    check_cy,
                    check_cx - 1,
                    check_cy + 2,
                    check_mark,
                    2,
                );
                p.line(
                    check_cx - 1,
                    check_cy + 2,
                    check_cx + 3,
                    check_cy - 2,
                    check_mark,
                    2,
                );
            } else if is_postpone_flash {
                // Postpone flash: orange clock icon with "mañana" text
                p.circle(check_cx, check_cy, 8, Some(ACCENT), ACCENT);
                // Small clock indicator
                p.circle(check_cx, check_cy, 5, None, BG);
                p.line(check_cx, check_cy - 5, check_cx, check_cy, BG, 1);
                p.line(check_cx, check_cy, check_cx + 3, check_cy + 1, BG, 1);
            } else {
                p.circle(check_cx, check_cy, 8, None, MUTED);
            }
            let title_cy = if when.is_some() {
                top + 17
            } else {
                top + h / 2
            };
            // Reserve space on the right: priority dot (if high) + hover actions area
            let has_priority_dot = task.priority.shows_dot();
            let priority_dot_x = lw - PAD - 10;
            let mut text_right = if has_priority_dot {
                priority_dot_x - 8
            } else {
                lw - PAD - 6
            };
            // Draw priority dot (always visible for high priority, not just when not hovered)
            if has_priority_dot {
                p.circle(
                    priority_dot_x,
                    title_cy,
                    4,
                    Some(if is_complete_flash {
                        row_fade(ACCENT)
                    } else {
                        ACCENT
                    }),
                    if is_complete_flash {
                        row_fade(ACCENT)
                    } else {
                        ACCENT
                    },
                );
            }
            if hovered {
                p.line(lw - PAD - 70, top + 9, lw - PAD - 70, bottom - 9, BORDER, 1);
                let post_cx = lw - PAD - 54;
                let open_cx = lw - PAD - 28;
                p.circle(post_cx, title_cy, 7, None, MUTED);
                p.line(post_cx, title_cy, post_cx, title_cy - 4, MUTED, 1);
                p.line(post_cx, title_cy, post_cx + 3, title_cy, MUTED, 1);
                let ax = open_cx;
                p.line(ax - 4, title_cy + 4, ax + 4, title_cy - 4, MUTED, 1);
                p.line(ax, title_cy - 4, ax + 4, title_cy - 4, MUTED, 1);
                p.line(ax + 4, title_cy - 4, ax + 4, title_cy, MUTED, 1);
                text_right = lw - PAD - 74;
            }
            let title_rect = if when.is_some() {
                rect(PAD + 26, top + 5, text_right, top + 27)
            } else {
                rect(PAD + 26, top, text_right, bottom)
            };
            p.text(
                &task.title,
                title_rect,
                if is_complete_flash {
                    row_fade(TEXT)
                } else {
                    TEXT
                },
                13,
                false,
                T_LEFT | T_ELLIPSIS,
            );
            if let Some(when) = when {
                p.text(
                    when,
                    rect(PAD + 26, top + 25, text_right, top + 41),
                    if is_complete_flash {
                        row_fade(MUTED)
                    } else {
                        MUTED
                    },
                    11,
                    false,
                    T_LEFT | T_ELLIPSIS,
                );
            }
            // Postpone flash text: "Pospuesta a mañana" under title
            if is_postpone_flash {
                let flash_rect = if when.is_some() {
                    rect(PAD + 26, top + 25, text_right, top + 41)
                } else {
                    rect(PAD + 26, top + 20, text_right, top + 36)
                };
                p.text(
                    "Pospuesta a mañana",
                    flash_rect,
                    ACCENT,
                    11,
                    false,
                    T_LEFT | T_ELLIPSIS,
                );
            }
        }
    }
}

unsafe fn draw(p: &Painter, st: &State, lw: i32, lh: i32) {
    p.fill(rect(0, 0, lw, lh), BG);
    if st.settings_open {
        draw_settings(p, st, lw, lh);
        p.stroke_round(rect(0, 0, lw, lh), 16, BORDER);
        return;
    }
    // Header: app icon (left), date (center), refresh (right).
    // App icon: loaded from embedded ICO (assets/icon/blink.ico), 28px logical.
    let icon_size = 28;
    let icon_x = PAD;
    let icon_y = 14;
    // Try to draw the loaded app icon bitmap
    let app_icon = RENDERER.with(|r| r.borrow().app_icon.clone());
    if let Some(icon) = app_icon {
        let dr = D2D_RECT_F {
            left: icon_x as f32,
            top: icon_y as f32,
            right: (icon_x + icon_size) as f32,
            bottom: (icon_y + icon_size) as f32,
        };
        unsafe {
            p.rt.DrawBitmap(
                &icon,
                Some(&dr),
                1.0,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
        }
    }
    // Date centered in header.
    let date = format!(
        "{} {} de {}",
        DAYS[st.today.weekday_mon0() as usize],
        st.today.day,
        MONTHS[(st.today.month - 1) as usize]
    );
    p.text(
        &date,
        rect(PAD + icon_size + 10, 10, lw - PAD - 62, 34),
        TEXT,
        13,
        true,
        T_CENTER | T_ELLIPSIS,
    );
    // Sync age under date, centered, muted, smaller.
    let sync_text = format_sync_age(st.last_sync, st.today, st.syncing);
    p.text(
        &sync_text,
        rect(PAD + icon_size + 10, 30, lw - PAD - 62, 46),
        MUTED,
        10,
        false,
        T_CENTER | T_ELLIPSIS,
    );
    // Refresh button at right margin (18px).
    let refresh_color = if st.hover_control == Some(Control::Refresh) {
        TEXT
    } else if st.syncing {
        ACCENT
    } else {
        MUTED
    };
    let refresh_x = lw - PAD - 24; // 24px wide, aligned to 18px margin
    p.text(
        "⟳",
        rect(refresh_x, 7, refresh_x + 24, 35),
        refresh_color,
        17,
        false,
        T_CENTER,
    );
    let tabs = [
        (Tab::Today, "Hoy"),
        (Tab::Upcoming, "Próximo"),
        (Tab::Calendar, "Calendario"),
    ];
    let tab_w = (lw - PAD * 2) / 3;
    for (i, (tab, label)) in tabs.iter().enumerate() {
        let x = PAD + tab_w * i as i32;
        let active = st.tab == *tab;
        p.text(
            label,
            rect(x, 52, x + tab_w, 78),
            if active { ACCENT } else { MUTED },
            13,
            active,
            T_CENTER,
        );
        if active {
            p.round(
                rect(x + tab_w / 4, 80, x + tab_w * 3 / 4, 82),
                1,
                ACCENT,
                ACCENT,
            );
        }
    }
    p.line(PAD, 88, lw - PAD, 88, BORDER, 1);

    if let Some(banner) = st.error {
        draw_banner(p, lw, banner, st.hover_control);
    }

    if !st.connected {
        let base_y = (HEADER_H + lh) / 2;
        p.text(
            "—",
            rect(0, base_y - 84, lw, base_y - 40),
            ACCENT,
            32,
            true,
            T_CENTER,
        );
        p.text(
            "Conecta tu cuenta",
            rect(0, base_y - 34, lw, base_y - 10),
            TEXT,
            14,
            true,
            T_CENTER,
        );
        p.text(
            "Añade tu token en Ajustes para ver tus tareas.",
            rect(PAD, base_y - 6, lw - PAD, base_y + 16),
            MUTED,
            12,
            false,
            T_CENTER,
        );
        let btn = connect_button(lw, lh);
        draw_button(
            p,
            btn,
            "Abrir Ajustes",
            true,
            st.hover_control == Some(Control::Connect),
        );
        return;
    }

    let top = content_top(st);
    let bottom = bottom_limit(st, lh);
    let loading = st.tasks.is_empty() && st.last_sync.is_none();
    if loading {
        if st.error.is_some() {
            draw_empty_state(
                p,
                lw,
                lh,
                "Sin datos todavía",
                "Reintenta cuando haya conexión.",
            );
        } else {
            p.text(
                "⟳",
                rect(0, (top + bottom) / 2 - 36, lw, (top + bottom) / 2 - 8),
                MUTED,
                22,
                false,
                T_CENTER,
            );
            p.text(
                "Cargando tareas…",
                rect(0, (top + bottom) / 2 - 2, lw, (top + bottom) / 2 + 22),
                MUTED,
                12,
                false,
                T_CENTER,
            );
        }
    } else if st.tab == Tab::Today
        && st
            .tasks
            .iter()
            .all(|t| t.completed || t.due.is_none() || t.due > Some(st.today))
    {
        draw_empty_state(p, lw, lh, "Nada para hoy.", "Disfruta el parpadeo.");
    } else if st.tab == Tab::Upcoming && upcoming_view(&st.tasks, st.today).is_empty() {
        draw_empty_state(
            p,
            lw,
            lh,
            "Sin tareas próximas.",
            "Todo despejado por delante.",
        );
    } else {
        p.push_clip(rect(0, top, lw, bottom));
        let mut y = top - st.scroll;
        if st.tab == Tab::Calendar {
            y = draw_calendar(p, st, lw, y);
        }
        let rows = rows_for(st);
        let pending_complete = &st.pending_complete;
        let pending_postpone = &st.pending_postpone;
        let complete_flash = st.complete_flash.as_deref();
        let postpone_flash = st.postpone_flash.as_deref();
        let complete_flash_progress = st.complete_flash_until.map_or(0.0, |until| {
            let remaining = until
                .saturating_duration_since(Instant::now())
                .as_secs_f32();
            1.0 - (remaining / 0.65).clamp(0.0, 1.0)
        });
        let mut task_index = 0usize;
        for row in &rows {
            let hovered = matches!(row, Row::Task(..)) && st.hover_row == Some(task_index);
            let feedback = RowFeedback {
                pending_complete,
                pending_postpone,
                complete_flash,
                postpone_flash,
                complete_flash_progress,
            };
            draw_row(p, lw, row, y, hovered, &feedback);
            if matches!(row, Row::Task(..)) {
                task_index += 1;
            }
            y += row_height(row);
        }
        p.pop_clip();
    }

    // Quick-add input.
    let qy = lh - QUICK_H;
    p.fill(rect(0, qy, lw, lh), BG);
    p.line(PAD, qy, lw - PAD, qy, BORDER, 1);
    let qr = rect(PAD, qy + 9, lw - PAD, lh - 9);
    let border = if st.quick_focus { ACCENT } else { BORDER };
    p.round(qr, 10, SURFACE2, border);
    let plus_cx = qr.left + 19;
    let plus_cy = (qr.top + qr.bottom) / 2;
    let plus_color = if st.quick_focus { ACCENT } else { MUTED };
    p.line(plus_cx - 5, plus_cy, plus_cx + 5, plus_cy, plus_color, 1);
    p.line(plus_cx, plus_cy - 5, plus_cx, plus_cy + 5, plus_color, 1);
    let qtext = rect(qr.left + 32, qr.top, qr.right - 10, qr.bottom);
    if st.quick_input.is_empty() {
        p.text("Añadir una tarea…", qtext, MUTED, 13, false, T_LEFT);
    } else {
        p.text(&st.quick_input, qtext, TEXT, 13, false, T_LEFT | T_ELLIPSIS);
    }
    if st.quick_focus && st.caret_visible {
        let w = p.text_width(&st.quick_input, 13, false);
        let caret_x = (qtext.left as f32 + w + 1.0).min(qr.right as f32 - 2.0) as i32;
        let cy = (qr.top + qr.bottom) / 2;
        p.line(caret_x, cy - 9, caret_x, cy + 9, ACCENT, 1);
    }
    if let Some(msg) = &st.quick_confirmation {
        p.text(
            msg,
            rect(PAD, qy - 18, lw - PAD, qy - 2),
            ACCENT,
            11,
            false,
            T_CENTER,
        );
    }
    if st.postpone_flash.is_some() {
        p.text(
            "Pospuesta a mañana",
            rect(PAD, qy - 36, lw - PAD, qy - 20),
            ACCENT,
            11,
            false,
            T_CENTER,
        );
    }
}

pub unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    render(hwnd, hdc);
    let _ = EndPaint(hwnd, &ps);
}

unsafe fn render(hwnd: HWND, hdc: HDC) {
    let mut client = RECT::default();
    let _ = GetClientRect(hwnd, &mut client);
    let (w, h) = (client.right, client.bottom);
    if w <= 0 || h <= 0 {
        return;
    }
    let dpi = GetDpiForWindow(hwnd).max(96);
    let target_and_factory = RENDERER.with(|r| {
        let mut r = r.borrow_mut();
        r.ensure();
        match (&r.target, &r.dwrite) {
            (Some(t), Some(d)) => Some((t.clone(), d.clone())),
            _ => None,
        }
    });
    let Some((target, dwrite)) = target_and_factory else {
        return;
    };
    let bind_rect = RECT {
        left: 0,
        top: 0,
        right: w,
        bottom: h,
    };
    if target.BindDC(hdc, &bind_rect).is_err() {
        return;
    }
    let scale = dpi as f32 / 96.0;
    let lw = (w as f32 / scale).round() as i32;
    let lh = (h as f32 / scale).round() as i32;
    let painter = Painter {
        rt: &target,
        dwrite: &dwrite,
        scale,
    };
    target.BeginDraw();
    target.Clear(Some(&Painter::color(BG)));
    with_state(|st| draw(&painter, st, lw, lh));
    let result = target.EndDraw(None, None);
    if result.is_err() {
        RENDERER.with(|r| {
            r.borrow_mut().target = None;
        });
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

fn invalidate(hwnd: HWND) {
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}

/// Called when the panel hides: drop keyboard focus/capture state so the
/// next open starts clean. Rendering resources are released separately.
pub fn on_hide() {
    with_state(|st| {
        st.quick_focus = false;
        st.caret_visible = false;
        st.hover_row = None;
        st.hover_control = None;
        if st.settings_open {
            st.settings.token_focus = false;
            st.settings.token_input.clear();
            st.settings.token_editing = false;
            st.settings.hotkey_capture = false;
        }
    });
}

fn persist_cache(st: &State) {
    let _ = cache::save(&CacheData {
        sync_token: st.sync_token.clone().unwrap_or_default(),
        tasks: st.tasks.clone(),
        last_sync: st.last_sync,
    });
}

pub fn refresh_now(hwnd: HWND) {
    let (generation, token, tasks) =
        with_state(|st| (st.generation, st.sync_token.clone(), st.tasks.clone()));
    trigger_sync(hwnd, generation, token, tasks);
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

pub fn on_mouse_move(hwnd: HWND, x: i32, y: i32) {
    unsafe { track_leave(hwnd) };
    let mut client = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut client);
    }
    let dpi_val = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0;
    let lw = (client.right as f32 / dpi_val).round() as i32;
    let lh = (client.bottom as f32 / dpi_val).round() as i32;
    let lx = (x as f32 / dpi_val).round() as i32;
    let ly = (y as f32 / dpi_val).round() as i32;
    let changed = with_state(|st| {
        if st.settings_open {
            let g = settings_geom(lw, &st.settings);
            let control = settings_control(&g, lx, ly);
            let changed = st.hover_control != control;
            st.hover_control = control;
            st.hover_row = None;
            return changed;
        }
        let mut control = None;
        if point_in(rect(lw - 66, 8, lw - 30, 40), lx, ly) {
            control = Some(Control::Refresh);
        } else if let Some(banner) = st.error {
            let bg = banner_geom(lw, banner);
            if bg.retry.is_some_and(|r| point_in(r, lx, ly)) {
                control = Some(Control::BannerRetry);
            } else if bg.settings.is_some_and(|r| point_in(r, lx, ly)) {
                control = Some(Control::BannerSettings);
            }
        }
        if control.is_none() && !st.connected {
            if point_in(connect_button(lw, lh), lx, ly) {
                control = Some(Control::Connect);
            }
            let changed = st.hover_row.is_some() || st.hover_control != control;
            st.hover_control = control;
            st.hover_row = None;
            return changed;
        }
        let top = content_top(st);
        let bottom = bottom_limit(st, lh);
        let mut hover = None;
        if lx >= 0 && lx < lw && ly >= top && ly < bottom {
            let mut yy = top - st.scroll;
            if st.tab == Tab::Calendar {
                let g = cal_geom(lw, st.today, yy);
                yy = g.bottom;
            }
            let mut idx = 0usize;
            for row in rows_for(st) {
                let h = row_height(&row);
                if ly >= yy && ly < yy + h && matches!(row, Row::Task(..)) {
                    hover = Some(idx);
                }
                if matches!(row, Row::Task(..)) {
                    idx += 1;
                }
                yy += h;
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

fn set_banner_for_error(st: &mut State, err: ApiError) {
    st.error = Some(Banner {
        text: err.message(),
        settings: matches!(err, ApiError::Unauthorized),
        retry: true,
    });
}

fn trigger_sync(hwnd: HWND, generation: u64, token: Option<String>, tasks: Vec<blink_core::Task>) {
    if !sync::spawn_sync(hwnd, generation, token, tasks) {
        with_state(|st| {
            st.pending_sync = true;
            st.syncing = true;
        });
    }
    invalidate(hwnd);
}

fn complete_task(hwnd: HWND, generation: u64, id: String) {
    with_state(|st| {
        st.pending_complete.insert(id.clone());
    });
    sync::spawn_complete(hwnd, generation, id);
    invalidate(hwnd);
}

fn postpone_task(
    hwnd: HWND,
    generation: u64,
    id: String,
    new_date: blink_core::Date,
    minutes: Option<u16>,
) {
    with_state(|st| {
        st.pending_postpone.insert(id.clone());
    });
    sync::spawn_postpone(hwnd, generation, id, new_date, minutes);
    invalidate(hwnd);
}

fn open_task_in_todoist(id: &str) {
    let url = format!("https://app.todoist.com/app/task/{}", id);
    util::open_url(&url);
}

pub fn on_click(hwnd: HWND, x: i32, y: i32) {
    let mut client = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut client);
    }
    let dpi_val = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0;
    let lw = (client.right as f32 / dpi_val).round() as i32;
    let lh = (client.bottom as f32 / dpi_val).round() as i32;
    let lx = (x as f32 / dpi_val).round() as i32;
    let ly = (y as f32 / dpi_val).round() as i32;
    let mut start_capture = false;
    let mut start_caret = false;
    let mut sync_now = false;
    let mut open_settings_flag = false;
    // These will be populated inside the with_state closure and used after it returns
    let mut complete_data: Option<(u64, String)> = None;
    let mut postpone_data: Option<(u64, String, blink_core::Date, Option<u16>)> = None;
    let mut open_task_id: Option<String> = None;
    with_state(|st| {
        if st.settings_open {
            let g = settings_geom(lw, &st.settings);
            let ctrl = settings_control(&g, lx, ly);
            if ctrl != Some(Control::HotkeyField) {
                st.settings.hotkey_capture = false;
            }
            match ctrl {
                Some(Control::TokenField) => {
                    st.settings.token_focus = true;
                    st.caret_visible = true;
                    start_caret = true;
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
                            cache::clear();
                            st.tasks.clear();
                            st.sync_token = None;
                            st.last_sync = None;
                            st.error = None;
                            st.connected = true;
                            st.generation = st.generation.wrapping_add(1);
                            st.pending_sync = false;
                            st.syncing = false;
                            st.quick_pending = false;
                            st.pending_complete.clear();
                            st.pending_postpone.clear();
                            sync_now = true;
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
                        cache::clear();
                        st.tasks.clear();
                        st.sync_token = None;
                        st.last_sync = None;
                        st.error = None;
                        st.connected = false;
                        st.syncing = false;
                        st.pending_sync = false;
                        st.quick_pending = false;
                        st.pending_complete.clear();
                        st.pending_postpone.clear();
                        st.generation = st.generation.wrapping_add(1);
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
                    // Click outside any control in settings: close settings
                    st.settings_open = false;
                    st.settings.token_input.clear();
                    st.settings.token_editing = false;
                    st.settings.token_focus = false;
                    st.settings.token_status = None;
                    st.settings.hotkey_capture = false;
                    st.settings.hotkey_message = None;
                    st.hover_control = None;
                    st.caret_visible = false;
                }
            }
            return;
        }
        st.quick_focus = false;
        st.caret_visible = false;
        if point_in(rect(lw - 66, 8, lw - 30, 40), lx, ly) {
            sync_now = true;
            return;
        }
        if (48..=84).contains(&ly) && lx >= PAD && lx < lw - PAD {
            let tab_w = (lw - PAD * 2) / 3;
            let i = ((lx - PAD) / tab_w.max(1)).clamp(0, 2);
            st.tab = [Tab::Today, Tab::Upcoming, Tab::Calendar][i as usize];
            st.scroll = 0;
            st.hover_row = None;
            return;
        }
        if let Some(banner) = st.error {
            let bg = banner_geom(lw, banner);
            if bg.retry.is_some_and(|r| point_in(r, lx, ly)) {
                sync_now = true;
                return;
            }
            if bg.settings.is_some_and(|r| point_in(r, lx, ly)) {
                open_settings_flag = true;
                return;
            }
        }
        if !st.connected {
            if point_in(connect_button(lw, lh), lx, ly) {
                open_settings_flag = true;
            }
            return;
        }
        // Quick-add input.
        let qr = rect(PAD, lh - QUICK_H + 9, lw - PAD, lh - 9);
        if point_in(qr, lx, ly) {
            st.quick_focus = true;
            st.caret_visible = true;
            start_caret = true;
            return;
        }
        let top = content_top(st);
        let bottom = bottom_limit(st, lh);
        if ly < top || ly >= bottom {
            return;
        }
        let mut yy = top - st.scroll;
        if st.tab == Tab::Calendar {
            let g = cal_geom(lw, st.today, yy);
            if lx >= PAD && lx < lw - PAD && ly >= g.grid_top && ly < g.bottom - 10 {
                let col = (lx - PAD) / g.cell_w.max(1);
                let row = (ly - g.grid_top) / g.row_h.max(1);
                let day = row * 7 + col - g.lead + 1;
                if (1..=g.days).contains(&day) {
                    let date = Date::new(st.today.year, st.today.month, day as u32);
                    if date.month == st.today.month {
                        st.selected_day = Some(date);
                    }
                }
                return;
            }
            yy = g.bottom;
        }
        let rows = rows_for(st);
        let mut idx = 0usize;
        let mut action: Option<(Task, u8)> = None;
        for row in &rows {
            let h = row_height(row);
            if ly >= yy && ly < yy + h {
                if let Row::Task(task, _) = row {
                    let pending = st.pending_complete.contains(&task.id)
                        || st.pending_postpone.contains(&task.id);
                    if pending {
                        // Wait for the API to confirm before touching the row.
                    } else if (PAD - 6..=PAD + 26).contains(&lx) {
                        action = Some(((*task).clone(), 0));
                    } else if st.hover_row == Some(idx) {
                        let title_cy = if matches!(row, Row::Task(_, Some(_))) {
                            yy + 17
                        } else {
                            yy + h / 2
                        };
                        let post = rect(lw - PAD - 68, title_cy - 12, lw - PAD - 40, title_cy + 12);
                        let open = rect(lw - PAD - 42, title_cy - 12, lw - PAD - 14, title_cy + 12);
                        if point_in(post, lx, ly) {
                            action = Some(((*task).clone(), 1));
                        } else if point_in(open, lx, ly) {
                            action = Some(((*task).clone(), 2));
                        }
                    }
                }
                break;
            }
            if matches!(row, Row::Task(..)) {
                idx += 1;
            }
            yy += h;
        }
        if let Some((task, kind)) = action {
            match kind {
                0 => {
                    complete_data = Some((st.generation, task.id.clone()));
                }
                1 => {
                    let new_date = st.today.add_days(1);
                    postpone_data =
                        Some((st.generation, task.id.clone(), new_date, task.due_minutes));
                }
                _ => {
                    open_task_id = Some(task.id.clone());
                }
            }
        }
    });
    if let Some((generation, id)) = complete_data {
        complete_task(hwnd, generation, id);
    }
    if let Some((generation, id, new_date, minutes)) = postpone_data {
        postpone_task(hwnd, generation, id, new_date, minutes);
    }
    if let Some(id) = open_task_id {
        open_task_in_todoist(&id);
    }
    if open_settings_flag {
        with_state(refresh_settings);
    }
    if sync_now {
        let (generation, token, tasks) =
            with_state(|st| (st.generation, st.sync_token.clone(), st.tasks.clone()));
        trigger_sync(hwnd, generation, token, tasks);
    }
    if start_caret {
        unsafe {
            SetTimer(Some(hwnd), TIMER_CARET, 500, None);
        }
    }
    if start_capture {
        prime_key_states();
        unsafe {
            SetTimer(Some(hwnd), TIMER_HOTKEY_CAPTURE, 25, None);
        }
    }
    let _ = lh;
    invalidate(hwnd);
}

pub fn on_sync_event(hwnd: HWND) {
    let mut need_sync = false;
    let changed = with_state(|st| {
        let mut changed = false;
        for event in sync::take_events() {
            match event {
                Event::Sync { generation, result } => {
                    changed = true;
                    if generation != st.generation {
                        if st.pending_sync {
                            st.syncing = true;
                            need_sync = true;
                        } else {
                            st.syncing = false;
                        }
                        continue;
                    }
                    st.syncing = false;
                    match result {
                        Ok(data) => {
                            st.tasks = data.tasks;
                            st.sync_token = Some(data.sync_token);
                            st.last_sync = Some(data.last_sync);
                            st.error = None;
                            persist_cache(st);
                        }
                        Err(err) => {
                            set_banner_for_error(st, err);
                        }
                    }
                    if st.pending_sync {
                        st.pending_sync = false;
                        need_sync = true;
                    }
                }
                Event::Complete {
                    generation,
                    id,
                    result,
                } => {
                    changed = true;
                    if generation != st.generation {
                        continue;
                    }
                    st.pending_complete.remove(&id);
                    let succeeded = matches!(&result, Ok(()));
                    match result {
                        Ok(()) => {
                            st.complete_flash = Some(id.clone());
                            st.complete_flash_until =
                                Some(Instant::now() + Duration::from_millis(650));
                            st.error = None;
                            persist_cache(st);
                            unsafe {
                                SetTimer(Some(hwnd), TIMER_FEEDBACK, 50, None);
                            }
                        }
                        Err(err) => {
                            set_banner_for_error(st, err);
                        }
                    }
                    if st.pending_sync && !succeeded {
                        st.pending_sync = false;
                        need_sync = true;
                    }
                }
                Event::Postpone {
                    generation,
                    id,
                    new_date,
                    minutes,
                    result,
                } => {
                    changed = true;
                    if generation != st.generation {
                        continue;
                    }
                    st.pending_postpone.remove(&id);
                    match result {
                        Ok(()) => {
                            if let Some(current) = st.tasks.iter_mut().find(|t| t.id == id) {
                                current.due = Some(new_date);
                                current.due_minutes = minutes;
                            }
                            // Flash feedback: show "Pospuesta a mañana"
                            st.postpone_flash = Some(id.clone());
                            st.postpone_flash_until = Some(Instant::now() + Duration::from_secs(3));
                            st.error = None;
                            persist_cache(st);
                            unsafe {
                                SetTimer(Some(hwnd), TIMER_FEEDBACK, 50, None);
                            }
                        }
                        Err(err) => {
                            set_banner_for_error(st, err);
                        }
                    }
                    if st.pending_sync {
                        st.pending_sync = false;
                        need_sync = true;
                    }
                }
                Event::QuickAdd {
                    generation,
                    input,
                    result,
                } => {
                    changed = true;
                    if generation != st.generation {
                        continue;
                    }
                    st.quick_pending = false;
                    match result {
                        Ok(()) => {
                            st.error = None;
                            st.quick_confirmation = Some("Tarea creada".to_string());
                            st.quick_confirmation_until =
                                Some(Instant::now() + Duration::from_secs(3));
                            unsafe {
                                SetTimer(Some(hwnd), TIMER_FEEDBACK, 50, None);
                            }
                            need_sync = true;
                        }
                        Err(err) => {
                            if st.quick_input.is_empty() {
                                st.quick_input = input;
                            }
                            set_banner_for_error(st, err);
                        }
                    }
                    if st.pending_sync {
                        st.pending_sync = false;
                        need_sync = true;
                    }
                }
            }
        }
        changed
    });
    if need_sync {
        let (generation, token, tasks) =
            with_state(|st| (st.generation, st.sync_token.clone(), st.tasks.clone()));
        trigger_sync(hwnd, generation, token, tasks);
    }
    if changed {
        invalidate(hwnd);
    }
}

fn content_height(st: &State, lw: i32) -> i32 {
    let rows: i32 = rows_for(st).iter().map(row_height).sum();
    let calendar = if st.tab == Tab::Calendar {
        cal_geom(lw, st.today, 0).bottom
    } else {
        0
    };
    calendar + rows
}

pub fn on_wheel(hwnd: HWND, delta: i32) {
    let mut client = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut client);
    }
    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32 / 96.0;
    let lw = (client.right as f32 / dpi).round() as i32;
    let lh = (client.bottom as f32 / dpi).round() as i32;
    with_state(|st| {
        let view_h = (bottom_limit(st, lh) - content_top(st)).max(1);
        let max = (content_height(st, lw) - view_h).max(0);
        st.scroll = (st.scroll - delta / 2).clamp(0, max);
    });
    invalidate(hwnd);
}

pub const TIMER_HOTKEY_CAPTURE: usize = 1;
pub const TIMER_PERIODIC_SYNC: usize = 2;
pub const TIMER_FEEDBACK: usize = 3;
pub const TIMER_CARET: usize = 4;
/// Resident background refresh: conservative so request volume stays low.
pub const PERIODIC_SYNC_MS: u32 = 5 * 60 * 1000;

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

/// Checks if the quick-add text contains a date/time reference.
/// Returns true if the text appears to specify a date (today, tomorrow, weekday, or explicit date).
fn quick_add_has_date(text: &str) -> bool {
    let lower = text.to_lowercase();
    // Common Spanish date keywords
    let date_keywords = [
        "hoy",
        "mañana",
        "pasado mañana",
        "lunes",
        "martes",
        "miércoles",
        "miercoles",
        "jueves",
        "viernes",
        "sábado",
        "sabado",
        "domingo",
        "ene",
        "feb",
        "mar",
        "abr",
        "may",
        "jun",
        "jul",
        "ago",
        "sep",
        "oct",
        "nov",
        "dic",
        "enero",
        "febrero",
        "marzo",
        "abril",
        "junio",
        "julio",
        "agosto",
        "septiembre",
        "octubre",
        "noviembre",
        "diciembre",
    ];
    for kw in date_keywords {
        if lower.contains(kw) {
            return true;
        }
    }
    // Check for explicit date patterns like "dd/mm", "dd-mm", "yyyy-mm-dd"
    if lower.chars().any(|c| c.is_ascii_digit()) {
        // Simple heuristic: if there are digits and separators, likely a date
        if lower.contains('/') || lower.contains('-') {
            return true;
        }
    }
    false
}

fn submit_quick_add(hwnd: HWND) {
    let payload = with_state(|st| {
        let input = st.quick_input.trim().to_string();
        if input.is_empty() || st.quick_pending {
            return None;
        }
        let mut text = input.clone();
        // If no date specified, default to today
        if !quick_add_has_date(&text) {
            text = format!("hoy {}", text);
        }
        st.quick_pending = true;
        st.quick_confirmation = None;
        st.quick_confirmation_until = None;
        st.quick_input.clear();
        Some((st.generation, text, input))
    });
    if let Some((generation, text, input)) = payload {
        sync::spawn_quick_add(hwnd, generation, text, input);
    }
    invalidate(hwnd);
}

fn paste_into(field: &mut String, text: &str, strip_whitespace: bool, max: usize) {
    for ch in text.chars() {
        if geometry_filter(ch, strip_whitespace) && field.len() < max {
            field.push(ch);
        }
    }
}

fn geometry_filter(ch: char, strip_whitespace: bool) -> bool {
    if ch.is_control() {
        return false;
    }
    if strip_whitespace {
        !ch.is_whitespace()
    } else {
        ch != '\r' && ch != '\n'
    }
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
    if vk == VK_ESCAPE.0 {
        let had_focus = with_state(|st| {
            let had = st.quick_focus
                || (st.settings_open && (st.settings.token_focus || st.settings.hotkey_capture));
            if !st.settings_open {
                st.quick_focus = false;
                st.caret_visible = false;
            } else if st.settings.token_focus || st.settings.hotkey_capture {
                st.settings.token_focus = false;
                st.caret_visible = false;
                st.settings.hotkey_capture = false;
            } else {
                // Close settings on Esc when no input focus
                st.settings_open = false;
                st.settings.token_input.clear();
                st.settings.token_editing = false;
                st.settings.token_focus = false;
                st.settings.token_status = None;
                st.settings.hotkey_capture = false;
                st.settings.hotkey_message = None;
                st.hover_control = None;
            }
            had
        });
        if had_focus {
            invalidate(hwnd);
            return true;
        }
    }
    if vk == VK_RETURN.0 {
        let submit = with_state(|st| !st.settings_open && st.connected && st.quick_focus);
        if submit {
            submit_quick_add(hwnd);
            return true;
        }
    }
    let ctrl = key_down(VK_CONTROL.0);
    if ctrl && vk == VK_BACK.0 {
        let handled = with_state(|st| {
            if st.settings_open && st.settings.token_focus {
                delete_word_backward(&mut st.settings.token_input);
                true
            } else if !st.settings_open && st.quick_focus && st.connected {
                delete_word_backward(&mut st.quick_input);
                true
            } else {
                false
            }
        });
        if handled {
            CTRL_BACKSPACE_CONSUMED.with(|c| c.set(true));
            invalidate(hwnd);
            return true;
        }
    }
    if !ctrl || vk != VK_V.0 {
        return false;
    }
    let mut handled = false;
    let changed = with_state(|st| {
        if st.settings_open && st.settings.token_focus {
            handled = true;
            if let Some(text) = unsafe { util::clipboard_text() } {
                let start = st.settings.token_input.len();
                paste_into(&mut st.settings.token_input, &text, true, 512);
                return st.settings.token_input.len() != start;
            }
            return false;
        }
        if !st.settings_open && st.quick_focus && st.connected {
            handled = true;
            if let Some(text) = unsafe { util::clipboard_text() } {
                let start = st.quick_input.len();
                paste_into(&mut st.quick_input, &text, false, 512);
                return st.quick_input.len() != start;
            }
            return false;
        }
        false
    });
    if changed {
        invalidate(hwnd);
    }
    handled
}

/// Character input for the custom-drawn token field and quick-add input.
pub fn on_char(hwnd: HWND, ch: u32) {
    let consumed_ctrl_backspace = CTRL_BACKSPACE_CONSUMED.with(|c| c.replace(false));
    if consumed_ctrl_backspace && matches!(ch, 8 | 127) {
        return;
    }
    let ctrl = key_down(VK_CONTROL.0);
    let changed = with_state(|st| {
        if st.settings_open {
            if !st.settings.token_focus {
                return false;
            }
            if matches!(ch, 8 | 127) {
                return if ctrl {
                    delete_word_backward(&mut st.settings.token_input)
                } else {
                    st.settings.token_input.pop().is_some()
                };
            }
            let Some(c) = char::from_u32(ch) else {
                return false;
            };
            if c.is_control() || c.is_whitespace() || st.settings.token_input.len() >= 512 {
                return false;
            }
            st.settings.token_input.push(c);
            return true;
        }
        if !st.quick_focus || !st.connected {
            return false;
        }
        if matches!(ch, 8 | 127) {
            return if ctrl {
                delete_word_backward(&mut st.quick_input)
            } else {
                st.quick_input.pop().is_some()
            };
        }
        let Some(c) = char::from_u32(ch) else {
            return false;
        };
        if c.is_control() || st.quick_input.len() >= 512 {
            return false;
        }
        st.quick_input.push(c);
        st.quick_confirmation = None;
        st.quick_confirmation_until = None;
        true
    });
    if changed {
        invalidate(hwnd);
    }
}

fn delete_word_backward(text: &mut String) -> bool {
    let before = text.len();
    while text.chars().next_back().is_some_and(char::is_whitespace) {
        text.pop();
    }
    while text.chars().next_back().is_some_and(|c| !c.is_whitespace()) {
        text.pop();
    }
    text.len() != before
}

#[cfg(test)]
mod tests {
    use super::delete_word_backward;

    #[test]
    fn ctrl_backspace_deletes_the_previous_word() {
        let mut text = "hola mundo".to_string();
        assert!(delete_word_backward(&mut text));
        assert_eq!(text, "hola ");
    }

    #[test]
    fn ctrl_backspace_removes_trailing_spaces_and_previous_word() {
        let mut text = "hola   ".to_string();
        assert!(delete_word_backward(&mut text));
        assert_eq!(text, "");
    }
}
