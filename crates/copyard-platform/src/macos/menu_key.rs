//! The shortcut next to a menu line. macOS draws it itself from the key and the modifiers.

use crate::hotkey::{Key, Shortcut};

const SIGNS: [(&str, Key); 14] = [
    ("⇥", Key::Tab),
    ("↩", Key::Enter),
    ("↵", Key::Enter),
    ("⎋", Key::Escape),
    ("⌫", Key::Backspace),
    ("⌦", Key::Delete),
    ("↖", Key::Home),
    ("↘", Key::End),
    ("⇞", Key::PageUp),
    ("⇟", Key::PageDown),
    ("↑", Key::Up),
    ("↓", Key::Down),
    ("←", Key::Left),
    ("→", Key::Right),
];

/// Reads a shortcut the way the app shows it: `⇧⌘V`, `⌥Space`, `⌃⌘↑`.
pub fn read(label: &str) -> Option<Shortcut> {
    let is_modifier = |char: char| "⌃⌥⇧⌘".contains(char);
    let key = label.trim().trim_start_matches(is_modifier);
    let mut shortcut = match SIGNS.iter().find(|(sign, _)| *sign == key) {
        Some((_, key)) => Shortcut { ctrl: false, alt: false, shift: false, meta: false, key: *key },
        None => key.parse().ok()?,
    };
    shortcut.ctrl |= label.contains('⌃');
    shortcut.alt |= label.contains('⌥');
    shortcut.shift |= label.contains('⇧');
    shortcut.meta |= label.contains('⌘');
    Some(shortcut)
}

/// What a menu calls the key: the character it types, or one from a range Apple uses for
/// the others.
pub fn key_equivalent(key: Key) -> String {
    let code = match key {
        // An upper-case letter would add Shift to the shortcut.
        Key::Char(letter) => return letter.to_lowercase().to_string(),
        Key::Function(number) => 0xf703 + u32::from(number),
        Key::Space => 0x20,
        Key::Tab => 0x09,
        Key::Enter => 0x0d,
        Key::Escape => 0x1b,
        Key::Backspace => 0x08,
        Key::Up => 0xf700,
        Key::Down => 0xf701,
        Key::Left => 0xf702,
        Key::Right => 0xf703,
        Key::Insert => 0xf727,
        Key::Delete => 0xf728,
        Key::Home => 0xf729,
        Key::End => 0xf72b,
        Key::PageUp => 0xf72c,
        Key::PageDown => 0xf72d,
        Key::PrintScreen => 0xf72e,
        Key::Backquote => 0x60,
        Key::Minus => 0x2d,
        Key::Equal => 0x3d,
        Key::Comma => 0x2c,
        Key::Period => 0x2e,
        Key::Slash => 0x2f,
        Key::Semicolon => 0x3b,
    };
    char::from_u32(code).map(String::from).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shortcut(text: &str) -> Shortcut {
        text.parse().unwrap()
    }

    #[test]
    fn reads_what_the_app_shows() {
        for (label, expected) in [
            ("⇧⌘V", "cmd+shift+v"),
            ("⌘⇧V", "cmd+shift+v"),
            ("⌃⌥Ş", "ctrl+alt+ş"),
            ("⌥Space", "alt+space"),
            ("⌘↵", "cmd+enter"),
            ("⌘↩", "cmd+enter"),
            ("⌃Esc", "ctrl+escape"),
            ("⌘,", "cmd+,"),
            ("⌘↑", "cmd+up"),
            ("F5", "f5"),
        ] {
            assert_eq!(read(label), Some(shortcut(expected)), "{label}");
        }
    }

    #[test]
    fn reads_the_caps_of_every_key() {
        let caps = [("⇥", "tab"), ("⎋", "escape"), ("⌫", "backspace"), ("⌦", "delete"), ("↖", "home")];
        let more =
            [("↘", "end"), ("⇞", "pageup"), ("⇟", "pagedown"), ("Ins", "insert"), ("PrtSc", "printscreen")];
        for (cap, name) in caps.into_iter().chain(more) {
            assert_eq!(read(&format!("⌘{cap}")), Some(shortcut(&format!("cmd+{name}"))), "{cap}");
        }
    }

    #[test]
    fn nothing_to_show() {
        for label in ["", "  ", "⇧⌘", "F99", "nonsense"] {
            assert_eq!(read(label), None, "{label}");
        }
    }

    #[test]
    fn names_of_keys_in_a_menu() {
        for (key, expected) in [
            (Key::Char('V'), "v"),
            (Key::Char('Ş'), "ş"),
            (Key::Char('9'), "9"),
            (Key::Space, " "),
            (Key::Function(1), "\u{f704}"),
            (Key::Function(12), "\u{f70f}"),
            (Key::Minus, "-"),
        ] {
            assert_eq!(key_equivalent(key), expected, "{key:?}");
        }
    }
}
