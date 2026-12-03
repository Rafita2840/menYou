//! Keyboard shortcuts as the config writes them, such as `ctrl+alt+space` (T16, T20).

use std::fmt;

/// `MOD_ALT`, `MOD_CONTROL`, `MOD_SHIFT` and `MOD_WIN`, as `RegisterHotKey` takes them.
pub const ALT: u32 = 0x1;
pub const CTRL: u32 = 0x2;
pub const SHIFT: u32 = 0x4;
pub const WIN: u32 = 0x8;

/// A key with its modifiers, ready for `RegisterHotKey`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Hotkey {
    /// Any of [`ALT`], [`CTRL`], [`SHIFT`] and [`WIN`].
    pub modifiers: u32,
    /// The Windows virtual-key code.
    pub key: u32,
}

/// Named keys and their virtual-key codes. Letters, digits and F1 to F24 are handled apart.
const NAMED: &[(&str, u32)] = &[
    ("space", 0x20),
    ("enter", 0x0D),
    ("return", 0x0D),
    ("tab", 0x09),
    ("backspace", 0x08),
    ("insert", 0x2D),
    ("delete", 0x2E),
    ("home", 0x24),
    ("end", 0x23),
    ("pageup", 0x21),
    ("pagedown", 0x22),
    ("left", 0x25),
    ("up", 0x26),
    ("right", 0x27),
    ("down", 0x28),
    ("pause", 0x13),
    ("printscreen", 0x2C),
    (";", 0xBA),
    ("=", 0xBB),
    (",", 0xBC),
    ("-", 0xBD),
    (".", 0xBE),
    ("/", 0xBF),
    ("`", 0xC0),
    ("[", 0xDB),
    ("\\", 0xDC),
    ("]", 0xDD),
    ("'", 0xDE),
];

impl Hotkey {
    /// Parses `ctrl+alt+space`, `win+shift+t`, `f9` and the like, in any case and order.
    /// A key without modifiers is refused unless it is F1 to F24, so typing is never taken.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut modifiers = 0;
        let mut key = None;
        let parts: Vec<String> = text
            .split('+')
            .map(|p| p.trim().to_ascii_lowercase())
            .collect();
        for (i, part) in parts.iter().enumerate() {
            let modifier = match part.as_str() {
                "ctrl" | "control" => Some(CTRL),
                "alt" => Some(ALT),
                "shift" => Some(SHIFT),
                "win" | "windows" | "super" => Some(WIN),
                _ => None,
            };
            match modifier {
                Some(m) if modifiers & m == 0 => modifiers |= m,
                Some(_) => return Err(format!("`{text}` names {part} twice")),
                None if part.is_empty() && i + 1 == parts.len() && i > 0 => {
                    // `ctrl++` would split into an empty last part; plus is not offered.
                    return Err(format!("`{text}` has no key after the last +"));
                }
                None if key.is_some() => {
                    return Err(format!("`{text}` has more than one key"));
                }
                None => key = Some(key_code(part).ok_or_else(|| unknown(text, part))?),
            }
        }
        let key = key.ok_or_else(|| format!("`{text}` has no key, only modifiers"))?;
        let function_key = (0x70..=0x87).contains(&key);
        if modifiers == 0 && !function_key {
            return Err(format!(
                "`{text}` needs ctrl, alt, shift or win, or it would take the key from typing"
            ));
        }
        Ok(Self { modifiers, key })
    }
}

fn unknown(text: &str, part: &str) -> String {
    if part.is_empty() {
        format!("`{text}` is empty")
    } else {
        format!("`{text}`: `{part}` is not a key MenYou knows")
    }
}

fn key_code(name: &str) -> Option<u32> {
    let bytes = name.as_bytes();
    if bytes.len() == 1 && (bytes[0].is_ascii_lowercase() || bytes[0].is_ascii_digit()) {
        return Some(u32::from(bytes[0].to_ascii_uppercase()));
    }
    if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<u32>().ok())
        && (1..=24).contains(&n)
    {
        return Some(0x6F + n);
    }
    NAMED
        .iter()
        .find(|(n, _)| *n == name)
        .map(|&(_, code)| code)
}

impl fmt::Display for Hotkey {
    /// The canonical spelling, such as `ctrl+alt+space`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (bit, name) in [(WIN, "win"), (CTRL, "ctrl"), (ALT, "alt"), (SHIFT, "shift")] {
            if self.modifiers & bit != 0 {
                write!(f, "{name}+")?;
            }
        }
        match self.key {
            k @ (0x30..=0x39 | 0x41..=0x5A) => {
                write!(f, "{}", char::from(k as u8).to_ascii_lowercase())
            }
            k @ 0x70..=0x87 => write!(f, "f{}", k - 0x6F),
            k => match NAMED.iter().find(|&&(_, code)| code == k) {
                Some((name, _)) => f.write_str(name),
                None => write!(f, "0x{k:02x}"),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_modifiers_and_key_in_any_order_and_case() {
        let k = Hotkey::parse("Ctrl+Alt+Space").unwrap();
        assert_eq!(
            k,
            Hotkey {
                modifiers: CTRL | ALT,
                key: 0x20
            }
        );
        assert_eq!(Hotkey::parse("space + alt + ctrl").unwrap(), k);
        assert_eq!(k.to_string(), "ctrl+alt+space");
    }

    #[test]
    fn letters_digits_and_function_keys() {
        assert_eq!(Hotkey::parse("win+shift+t").unwrap().key, u32::from(b'T'));
        assert_eq!(Hotkey::parse("ctrl+7").unwrap().key, u32::from(b'7'));
        let f9 = Hotkey::parse("f9").unwrap();
        assert_eq!((f9.modifiers, f9.key), (0, 0x78));
        assert_eq!(f9.to_string(), "f9");
        assert_eq!(Hotkey::parse("ctrl+F24").unwrap().key, 0x87);
    }

    #[test]
    fn round_trips() {
        for text in [
            "ctrl+alt+space",
            "win+shift+t",
            "alt+f4",
            "ctrl+/",
            "ctrl+pagedown",
        ] {
            assert_eq!(Hotkey::parse(text).unwrap().to_string(), text);
        }
    }

    #[test]
    fn refuses_what_would_break_typing_or_makes_no_sense() {
        for bad in [
            "",
            "space",
            "t",
            "ctrl",
            "ctrl+alt",
            "ctrl+ctrl+a",
            "ctrl+a+b",
            "ctrl+banana",
            "ctrl+f25",
            "ctrl+",
        ] {
            assert!(Hotkey::parse(bad).is_err(), "{bad} should be refused");
        }
    }
}
