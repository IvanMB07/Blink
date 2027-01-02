//! Clocks and Windows-local time conversion at the API boundary.
//! Pure date parsing lives in blink-core; only the OS timezone lookup is here.

use std::time::{SystemTime, UNIX_EPOCH};

use blink_core::Date;
use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

pub fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Converts a UTC Unix timestamp to local `(Date, minutes since midnight)`,
/// respecting the user's Windows time zone and daylight saving for that date.
pub fn unix_to_local(unix: i64) -> (Date, u16) {
    // Windows FILETIME epoch is 1601-01-01, in 100 ns ticks.
    let ticks = (unix.saturating_add(11_644_473_600)) as u128 * 10_000_000;
    let filetime = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let mut utc = SYSTEMTIME::default();
    let mut local = SYSTEMTIME::default();
    let converted = unsafe {
        FileTimeToSystemTime(&filetime, &mut utc).is_ok()
            && SystemTimeToTzSpecificLocalTime(None, &utc, &mut local).is_ok()
    };
    if converted {
        return (
            Date::new(local.wYear as i32, local.wMonth as u32, local.wDay as u32),
            (local.wHour * 60 + local.wMinute).min(23 * 60 + 59),
        );
    }
    // Fallback: UTC date and time if Windows refuses the conversion.
    let days = unix.div_euclid(86_400);
    let secs = unix.rem_euclid(86_400);
    (Date::from_days(days), (secs / 60).min(23 * 60 + 59) as u16)
}

pub fn format_minutes(minutes: u16) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}
