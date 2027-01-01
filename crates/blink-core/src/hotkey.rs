//! Global hotkey combination: Ctrl/Alt/Shift plus one key (D6).

/// Virtual-key code plus modifiers. `vk` is a Win32 virtual-key code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub vk: u32,
}

impl Hotkey {
    pub const DEFAULT: Hotkey = Hotkey {
        ctrl: true,
        alt: true,
        shift: false,
        vk: b'B' as u32,
    };

    /// Builds a valid combination: at least one modifier plus A-Z, 0-9 or F1-F24.
    pub fn new(ctrl: bool, alt: bool, shift: bool, vk: u32) -> Option<Self> {
        if !(ctrl || alt || shift) || !valid_key(vk) {
            return None;
        }
        Some(Self {
            ctrl,
            alt,
            shift,
            vk,
        })
    }

    /// Human-readable label, e.g. `Ctrl+Alt+B`.
    pub fn label(&self) -> String {
        let mut parts = Vec::with_capacity(4);
        if self.ctrl {
            parts.push("Ctrl".to_string());
        }
        if self.alt {
            parts.push("Alt".to_string());
        }
        if self.shift {
            parts.push("Shift".to_string());
        }
        parts.push(key_label(self.vk));
        parts.join("+")
    }

    /// Parses a label previously written by `label` (case-insensitive).
    pub fn parse(text: &str) -> Option<Self> {
        let (mut ctrl, mut alt, mut shift) = (false, false, false);
        let mut key = None;
        for part in text.split('+').map(str::trim).filter(|p| !p.is_empty()) {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => ctrl = true,
                "alt" => alt = true,
                "shift" => shift = true,
                other => {
                    if key.is_some() {
                        return None;
                    }
                    key = Some(key_vk(other)?);
                }
            }
        }
        Self::new(ctrl, alt, shift, key?)
    }
}

fn valid_key(vk: u32) -> bool {
    (u32::from(b'A')..=u32::from(b'Z')).contains(&vk)
        || (u32::from(b'0')..=u32::from(b'9')).contains(&vk)
        || (0x70..=0x87).contains(&vk)
}

fn key_label(vk: u32) -> String {
    if (0x70..=0x87).contains(&vk) {
        format!("F{}", vk - 0x70 + 1)
    } else {
        char::from_u32(vk)
            .map(|c| c.to_string())
            .unwrap_or_default()
    }
}

fn key_vk(s: &str) -> Option<u32> {
    let bytes = s.as_bytes();
    if bytes.len() == 1 {
        let b = bytes[0].to_ascii_uppercase();
        return valid_key(u32::from(b)).then_some(u32::from(b));
    }
    let n: u32 = s.strip_prefix('f')?.parse().ok()?;
    (1..=24).contains(&n).then_some(0x70 + n - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_ctrl_alt_b() {
        assert_eq!(Hotkey::DEFAULT.label(), "Ctrl+Alt+B");
        assert_eq!(Hotkey::parse("Ctrl+Alt+B"), Some(Hotkey::DEFAULT));
    }

    #[test]
    fn parse_is_case_insensitive_and_roundtrips() {
        let hk = Hotkey::new(false, true, true, 0x70 + 11).unwrap();
        assert_eq!(hk.label(), "Alt+Shift+F12");
        assert_eq!(Hotkey::parse("shift+alt+f12"), Some(hk));
        assert_eq!(Hotkey::parse("Ctrl+0").unwrap().label(), "Ctrl+0");
    }

    #[test]
    fn rejects_invalid_combinations() {
        assert_eq!(Hotkey::new(false, false, false, b'B' as u32), None);
        assert_eq!(Hotkey::new(true, false, false, b'!' as u32), None);
        assert_eq!(Hotkey::new(true, false, false, 0x88), None);
        assert_eq!(Hotkey::parse("B"), None);
        assert_eq!(Hotkey::parse("Ctrl+Alt"), None);
        assert_eq!(Hotkey::parse("Ctrl+A+B"), None);
        assert_eq!(Hotkey::parse("Ctrl+F25"), None);
        assert_eq!(Hotkey::parse(""), None);
    }
}
