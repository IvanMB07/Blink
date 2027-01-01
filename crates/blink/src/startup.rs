//! Launch at Windows startup via the per-user Run registry key (FR-003).
//! Uses the path of the running executable, never a hardcoded location.

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::LibraryLoader::GetModuleFileNameW;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
};

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const VALUE_NAME: &str = "Blink";

/// Current executable quoted as a `Run` value. Tested pure helper below.
fn command_for(path: &str) -> String {
    format!("\"{path}\"")
}

fn current_command() -> Option<String> {
    let mut buf = vec![0u16; 32768];
    let len = unsafe { GetModuleFileNameW(None, &mut buf) } as usize;
    if len == 0 || len >= buf.len() {
        return None;
    }
    Some(command_for(&String::from_utf16_lossy(&buf[..len])))
}

fn wide_name() -> Vec<u16> {
    crate::util::wide(VALUE_NAME)
}

/// True only when the Run value exists and points at this executable.
pub fn is_enabled() -> bool {
    let Some(expected) = current_command() else {
        return false;
    };
    let mut hkey = HKEY::default();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, None, KEY_READ, &mut hkey) }
        != ERROR_SUCCESS
    {
        return false;
    }
    let name = wide_name();
    let mut size: u32 = 0;
    let query = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(name.as_ptr()),
            None,
            None,
            None,
            Some(&mut size),
        )
    };
    if query != ERROR_SUCCESS || size == 0 {
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        return false;
    }
    let mut data = vec![0u8; size as usize];
    let read = unsafe {
        RegQueryValueExW(
            hkey,
            PCWSTR(name.as_ptr()),
            None,
            None,
            Some(data.as_mut_ptr()),
            Some(&mut size),
        )
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if read != ERROR_SUCCESS {
        return false;
    }
    let units: Vec<u16> = data
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let end = units.iter().position(|&c| c == 0).unwrap_or(units.len());
    let value = String::from_utf16_lossy(&units[..end]);
    value.eq_ignore_ascii_case(&expected)
}

/// Registers or removes the current executable, then reports the real state.
pub fn set_enabled(enabled: bool) -> bool {
    let mut hkey = HKEY::default();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, None, KEY_SET_VALUE, &mut hkey) }
        != ERROR_SUCCESS
    {
        return false;
    }
    let name = wide_name();
    let ok = if enabled {
        match current_command() {
            Some(cmd) => {
                let wide: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
                let bytes = unsafe {
                    std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2)
                };
                unsafe {
                    RegSetValueExW(hkey, PCWSTR(name.as_ptr()), None, REG_SZ, Some(bytes))
                        == ERROR_SUCCESS
                }
            }
            None => false,
        }
    } else {
        let status = unsafe { RegDeleteValueW(hkey, PCWSTR(name.as_ptr())) };
        status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    ok && is_enabled() == enabled
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_quotes_the_path() {
        assert_eq!(
            command_for("C:\\Apps\\Blink.exe"),
            "\"C:\\Apps\\Blink.exe\""
        );
        assert!(current_command().is_some_and(|c| c.starts_with('"')));
    }
}
