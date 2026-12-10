//! Keyboard shortcut: modifiers + key, stored as a readable string ("Ctrl+Shift+S").

use egui::{Key, Modifiers};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct KeyChord {
    pub key: Key,
    /// Ctrl (Cmd on macOS).
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl KeyChord {
    pub fn new(key: Key) -> Self {
        Self { key, ctrl: false, shift: false, alt: false }
    }

    pub fn from_event(key: Key, m: Modifiers) -> Self {
        Self { key, ctrl: m.command || m.ctrl, shift: m.shift, alt: m.alt }
    }

    /// Exact match against a key event.
    pub fn matches(&self, key: Key, m: Modifiers) -> bool {
        *self == Self::from_event(key, m)
    }

    /// Parse "Ctrl+Shift+S". Modifier names are case-insensitive.
    pub fn parse(s: &str) -> Option<Self> {
        let mut c = KeyChord::new(Key::Escape);
        let mut key = None;
        for part in s.split('+').map(str::trim) {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "cmd" | "control" => c.ctrl = true,
                "shift" => c.shift = true,
                "alt" | "option" => c.alt = true,
                "" => key = Some(Key::Plus), // "Ctrl++"
                _ => key = Some(Key::from_name(part)?),
            }
        }
        c.key = key?;
        Some(c)
    }

    /// True for keys that are only modifiers / not bindable.
    pub fn is_bindable(key: Key) -> bool {
        !matches!(key, Key::Copy | Key::Cut | Key::Paste)
    }
}

impl fmt::Display for KeyChord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.ctrl {
            f.write_str("Ctrl+")?;
        }
        if self.shift {
            f.write_str("Shift+")?;
        }
        if self.alt {
            f.write_str("Alt+")?;
        }
        f.write_str(self.key.name())
    }
}

impl Serialize for KeyChord {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for KeyChord {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        KeyChord::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("bad shortcut '{s}'")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_display_roundtrip() {
        for s in ["Ctrl+Shift+S", "F2", "Shift+1", "Alt+G", "Delete", "Ctrl+Plus"] {
            let c = KeyChord::parse(s).unwrap();
            assert_eq!(c.to_string(), s);
        }
        assert!(KeyChord::parse("Ctrl+Nope").is_none());
    }

    #[test]
    fn matching_uses_command() {
        let c = KeyChord::parse("Ctrl+S").unwrap();
        assert!(c.matches(Key::S, Modifiers::COMMAND));
        assert!(!c.matches(Key::S, Modifiers::NONE));
    }
}
