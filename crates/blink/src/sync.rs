//! Background worker orchestration. Each network job runs on a short-lived
//! thread so the UI never blocks and idle memory stays small; results come
//! back through a queue plus a custom window message.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::thread;

use blink_core::{Date, Task};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::api::{self, ApiError};
use crate::{clock, credentials};

pub const WM_SYNC_EVENT: u32 = WM_APP + 2;

static SYNC_BUSY: AtomicBool = AtomicBool::new(false);
static EVENTS: Mutex<Vec<Event>> = Mutex::new(Vec::new());

pub struct SyncData {
    pub tasks: Vec<Task>,
    pub sync_token: String,
    pub last_sync: i64,
}

pub enum Event {
    Sync {
        generation: u64,
        result: Result<SyncData, ApiError>,
    },
    Complete {
        generation: u64,
        id: String,
        recurring: bool,
        result: Result<(), ApiError>,
    },
    Postpone {
        generation: u64,
        id: String,
        new_date: Date,
        minutes: Option<u16>,
        result: Result<(), ApiError>,
    },
    QuickAdd {
        generation: u64,
        text: String,
        result: Result<(), ApiError>,
    },
}

fn post(raw: isize, event: Event) {
    if let Ok(mut queue) = EVENTS.lock() {
        queue.push(event);
    }
    let hwnd = HWND(raw as *mut core::ffi::c_void);
    unsafe {
        let _ = PostMessageW(Some(hwnd), WM_SYNC_EVENT, WPARAM(0), LPARAM(0));
    }
}

pub fn take_events() -> Vec<Event> {
    EVENTS
        .lock()
        .map(|mut queue| std::mem::take(&mut *queue))
        .unwrap_or_default()
}

pub fn sync_in_progress() -> bool {
    SYNC_BUSY.load(Ordering::SeqCst)
}

/// Starts a background sync unless one is already running. A missing
/// `sync_token` triggers the full sync (`*`), otherwise it is incremental.
pub fn spawn_sync(
    hwnd: HWND,
    generation: u64,
    sync_token: Option<String>,
    tasks: Vec<Task>,
) -> bool {
    if SYNC_BUSY.swap(true, Ordering::SeqCst) {
        return false;
    }
    let raw = hwnd.0 as isize;
    let token_value = sync_token
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| "*".to_string());
    thread::spawn(move || {
        let result = (|| {
            let token = credentials::load_token().ok_or(ApiError::Unauthorized)?;
            api::sync(&token, &token_value, &tasks, &|secs| {
                clock::unix_to_local(secs)
            })
        })()
        .map(|outcome| SyncData {
            tasks: outcome.tasks,
            sync_token: outcome.sync_token,
            last_sync: clock::now_unix(),
        });
        SYNC_BUSY.store(false, Ordering::SeqCst);
        post(raw, Event::Sync { generation, result });
    });
    true
}

pub fn spawn_complete(hwnd: HWND, generation: u64, id: String, recurring: bool) {
    let raw = hwnd.0 as isize;
    thread::spawn(move || {
        let result = (|| {
            let token = credentials::load_token().ok_or(ApiError::Unauthorized)?;
            api::close_task(&token, &id)
        })();
        post(
            raw,
            Event::Complete {
                generation,
                id,
                recurring,
                result,
            },
        );
    });
}

pub fn spawn_postpone(
    hwnd: HWND,
    generation: u64,
    id: String,
    new_date: Date,
    minutes: Option<u16>,
) {
    let raw = hwnd.0 as isize;
    thread::spawn(move || {
        let result = (|| {
            let token = credentials::load_token().ok_or(ApiError::Unauthorized)?;
            api::postpone_task(&token, &id, new_date, minutes)
        })();
        post(
            raw,
            Event::Postpone {
                generation,
                id,
                new_date,
                minutes,
                result,
            },
        );
    });
}

pub fn spawn_quick_add(hwnd: HWND, generation: u64, text: String) {
    let raw = hwnd.0 as isize;
    thread::spawn(move || {
        let result = (|| {
            let token = credentials::load_token().ok_or(ApiError::Unauthorized)?;
            api::quick_add(&token, &text)
        })();
        post(
            raw,
            Event::QuickAdd {
                generation,
                text,
                result,
            },
        );
    });
}
