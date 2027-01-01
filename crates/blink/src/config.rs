//! Non-sensitive settings in `%APPDATA%\Blink\config.ini`.
//! The Todoist token is never stored here (see credentials.rs).

use std::fs;
use std::path::PathBuf;

use blink_core::Hotkey;

fn config_path() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|p| PathBuf::from(p).join("Blink").join("config.ini"))
}

fn parse_hotkey(text: &str) -> Option<Hotkey> {
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim().eq_ignore_ascii_case("hotkey") {
            return Hotkey::parse(value.trim());
        }
    }
    None
}

pub fn load_hotkey() -> Option<Hotkey> {
    let text = fs::read_to_string(config_path()?).ok()?;
    parse_hotkey(&text)
}

pub fn save_hotkey(hotkey: &Hotkey) -> bool {
    let Some(path) = config_path() else {
        return false;
    };
    if let Some(dir) = path.parent() {
        if fs::create_dir_all(dir).is_err() {
            return false;
        }
    }
    let existing = fs::read_to_string(&path).unwrap_or_default();
    let mut lines: Vec<String> = existing
        .lines()
        .filter(|line| {
            !line
                .split_once('=')
                .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case("hotkey"))
        })
        .map(String::from)
        .collect();
    lines.push(format!("hotkey={}", hotkey.label()));
    let mut content = lines.join("\r\n");
    content.push_str("\r\n");
    fs::write(path, content).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hotkey_line_ignoring_case_and_other_keys() {
        let text = "other=1\r\nHotkey = Ctrl+Shift+K\r\n";
        assert_eq!(
            parse_hotkey(text),
            Hotkey::new(true, false, true, b'K' as u32)
        );
        assert_eq!(parse_hotkey("hotkey=nonsense"), None);
    }
}
