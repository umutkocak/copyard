//! Global keyboard shortcuts.

use std::{fmt, str::FromStr};

use copyard_core::t;

use crate::sys;

/// A key with its modifiers, written like `ctrl+shift+v`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// The Windows key, Command or Super.
    pub meta: bool,
    pub key: Key,
}

/// The keys a shortcut can use.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    /// A letter or digit, upper case.
    Char(char),
    /// F1 to F24.
    Function(u8),
    Space,
    Tab,
    Enter,
    Escape,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Up,
    Down,
    Left,
    Right,
    PrintScreen,
    /// The key left of 1.
    Backquote,
    Minus,
    Equal,
    Comma,
    Period,
    Slash,
    Semicolon,
}

/// A key that is written as a word.
struct NamedKey {
    key: Key,
    /// The stored name.
    name: &'static str,
    /// Another spelling that is understood too.
    alias: &'static str,
    cap: &'static str,
    mac_cap: &'static str,
}

const fn named(
    key: Key,
    name: &'static str,
    alias: &'static str,
    cap: &'static str,
    mac_cap: &'static str,
) -> NamedKey {
    NamedKey { key, name, alias, cap, mac_cap }
}

const NAMED_KEYS: [NamedKey; 23] = [
    named(Key::Space, "space", " ", "Space", "Space"),
    named(Key::Tab, "tab", "\t", "Tab", "⇥"),
    named(Key::Enter, "enter", "return", "Enter", "↩"),
    named(Key::Escape, "escape", "esc", "Esc", "⎋"),
    named(Key::Backspace, "backspace", "back", "Backspace", "⌫"),
    named(Key::Delete, "delete", "del", "Del", "⌦"),
    named(Key::Insert, "insert", "ins", "Ins", "Ins"),
    named(Key::Home, "home", "home", "Home", "↖"),
    named(Key::End, "end", "end", "End", "↘"),
    named(Key::PageUp, "pageup", "pgup", "PgUp", "⇞"),
    named(Key::PageDown, "pagedown", "pgdn", "PgDn", "⇟"),
    named(Key::Up, "up", "arrowup", "↑", "↑"),
    named(Key::Down, "down", "arrowdown", "↓", "↓"),
    named(Key::Left, "left", "arrowleft", "←", "←"),
    named(Key::Right, "right", "arrowright", "→", "→"),
    named(Key::PrintScreen, "printscreen", "prtsc", "PrtSc", "PrtSc"),
    named(Key::Backquote, "backquote", "`", "`", "`"),
    named(Key::Minus, "minus", "-", "-", "-"),
    named(Key::Equal, "equal", "=", "=", "="),
    named(Key::Comma, "comma", ",", ",", ","),
    named(Key::Period, "period", ".", ".", "."),
    named(Key::Slash, "slash", "/", "/", "/"),
    named(Key::Semicolon, "semicolon", ";", ";", ";"),
];

/// How the [`Shortcut::meta`] key is stored. `from_str` reads every platform's name, so
/// settings can move between computers.
const META_NAME: &str = if cfg!(target_os = "macos") {
    "cmd"
} else if cfg!(windows) {
    "win"
} else {
    "super"
};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("\"{0}\" is not a shortcut")]
pub struct ParseError(pub String);

impl FromStr for Shortcut {
    type Err = ParseError;

    /// Reads `ctrl+shift+v`, `cmd+f5`, `alt+space`. Order and case do not matter.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        parse(text).ok_or_else(|| ParseError(text.to_owned()))
    }
}

fn parse(text: &str) -> Option<Shortcut> {
    let (mut ctrl, mut alt, mut shift, mut meta) = (false, false, false, false);
    let mut key = None;
    for part in text.split('+').map(str::trim) {
        match part.to_lowercase().as_str() {
            "ctrl" | "control" => ctrl = true,
            "alt" | "option" | "opt" => alt = true,
            "shift" => shift = true,
            "cmd" | "command" | "win" | "windows" | "super" | "meta" => meta = true,
            name => {
                let previous = key.replace(parse_key(part, name)?);
                if previous.is_some() {
                    return None;
                }
            }
        }
    }
    Some(Shortcut { ctrl, alt, shift, meta, key: key? })
}

fn parse_key(part: &str, lower_case: &str) -> Option<Key> {
    let mut chars = part.chars();
    if let (Some(letter), None) = (chars.next(), chars.next())
        && (letter.is_alphabetic() || letter.is_ascii_digit())
    {
        return Some(Key::Char(upper_case(letter)));
    }
    if let Some(number) = lower_case.strip_prefix('f').and_then(|digits| digits.parse().ok()) {
        return (1..=24).contains(&number).then_some(Key::Function(number));
    }
    NAMED_KEYS
        .iter()
        .find(|named| named.name == lower_case || named.alias == lower_case)
        .map(|named| named.key)
}

/// The upper-case form, when that is a single letter. "ß" stays as it is.
fn upper_case(letter: char) -> char {
    let mut upper = letter.to_uppercase();
    match (upper.next(), upper.next()) {
        (Some(upper), None) => upper,
        _ => letter,
    }
}

/// The lower-case form, unless reading it back would give another letter: "İ" stays as it
/// is, because "i" is the key of "I".
fn stored_letter(letter: char) -> char {
    let mut lower = letter.to_lowercase();
    match (lower.next(), lower.next()) {
        (Some(lower), None) if upper_case(lower) == letter => lower,
        _ => letter,
    }
}

/// The stored form, which `from_str` reads back.
impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let modifiers =
            [(self.meta, META_NAME), (self.ctrl, "ctrl"), (self.alt, "alt"), (self.shift, "shift")];
        for (_, name) in modifiers.iter().filter(|(held, _)| *held) {
            write!(f, "{name}+")?;
        }
        match self.key {
            Key::Char(letter) => write!(f, "{}", stored_letter(letter)),
            Key::Function(number) => write!(f, "f{number}"),
            key => f.write_str(named_key(key).map_or("", |named| named.name)),
        }
    }
}

fn named_key(key: Key) -> Option<&'static NamedKey> {
    NAMED_KEYS.iter().find(|named| named.key == key)
}

impl Shortcut {
    /// The key names to draw as key caps: `["Ctrl", "Shift", "V"]`, or `["⇧", "⌘", "V"]` on
    /// macOS.
    pub fn caps(&self) -> Vec<String> {
        if cfg!(target_os = "macos") {
            return self.mac_caps();
        }
        let meta = if cfg!(windows) { "Win" } else { "Super" };
        let mut caps =
            held_caps([(self.meta, meta), (self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift")]);
        caps.push(self.key_cap(|named| named.cap));
        caps
    }

    fn mac_caps(&self) -> Vec<String> {
        let mut caps = held_caps([(self.ctrl, "⌃"), (self.alt, "⌥"), (self.shift, "⇧"), (self.meta, "⌘")]);
        caps.push(self.key_cap(|named| named.mac_cap));
        caps
    }

    fn key_cap(&self, named_cap: impl Fn(&NamedKey) -> &'static str) -> String {
        match self.key {
            Key::Char(letter) => letter.to_string(),
            Key::Function(number) => format!("F{number}"),
            key => named_key(key).map_or_else(String::new, |named| named_cap(named).to_owned()),
        }
    }
}

fn held_caps(modifiers: [(bool, &str); 4]) -> Vec<String> {
    modifiers.into_iter().filter(|(held, _)| *held).map(|(_, cap)| cap.to_owned()).collect()
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum HotkeyError {
    /// Another app has this shortcut.
    #[error("{}", t!("another app already uses this shortcut"))]
    Taken,
    #[error("{}", t!("this system does not offer global shortcuts: {reason}", reason = .0))]
    Unsupported(String),
}

/// Holds the registered shortcuts until it is dropped.
pub struct Hotkeys {
    inner: sys::hotkey::Hotkeys,
}

impl Hotkeys {
    /// `on_press` receives the slot of the pressed shortcut.
    pub fn new(on_press: impl Fn(u32) + Send + 'static) -> Result<Hotkeys, HotkeyError> {
        sys::hotkey::Hotkeys::new(on_press).map(|inner| Hotkeys { inner })
    }

    /// Registers `shortcut` for `slot` and releases what the slot had before. `None` only
    /// releases. When the new one is taken, the slot stays empty.
    pub fn set(&self, slot: u32, shortcut: Option<Shortcut>) -> Result<(), HotkeyError> {
        self.inner.set(slot, shortcut)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PLAIN: Shortcut = Shortcut { ctrl: false, alt: false, shift: false, meta: false, key: Key::Space };

    fn parsed(text: &str) -> Shortcut {
        text.parse().unwrap()
    }

    #[test]
    fn reads_modifiers_in_any_order_and_case() {
        let expected = Shortcut { ctrl: true, shift: true, key: Key::Char('V'), ..PLAIN };
        for text in ["ctrl+shift+v", "SHIFT+Ctrl+V", " v + control + shift ", "ctrl+ctrl+shift+v"] {
            assert_eq!(parsed(text), expected, "{text}");
        }
    }

    #[test]
    fn reads_every_name_of_the_meta_key() {
        for name in ["cmd", "Command", "win", "windows", "super", "META"] {
            let expected = Shortcut { meta: true, key: Key::Function(5), ..PLAIN };
            assert_eq!(parsed(&format!("{name}+f5")), expected, "{name}");
        }
    }

    #[test]
    fn reads_keys() {
        let key = |text: &str| parsed(text).key;
        assert_eq!(key("f"), Key::Char('F'));
        assert_eq!(key("f1"), Key::Function(1));
        assert_eq!(key("F24"), Key::Function(24));
        assert_eq!(key("7"), Key::Char('7'));
        assert_eq!(key("alt+space"), Key::Space);
        assert_eq!(key("ctrl+`"), Key::Backquote);
        assert_eq!(key("ctrl+-"), Key::Minus);
        assert_eq!(key("esc"), Key::Escape);
        assert_eq!(key("Return"), Key::Enter);
    }

    #[test]
    fn rejects_what_is_not_a_shortcut() {
        for text in [
            "",
            " ",
            "+",
            "ctrl",
            "ctrl+",
            "ctrl++",
            "ctrl+shift",
            "a+b",
            "f0",
            "f25",
            "f999",
            "ctrl+hello",
            "½",
            "ctrl+🙂",
        ] {
            assert_eq!(text.parse::<Shortcut>(), Err(ParseError(text.to_owned())), "{text}");
        }
    }

    #[test]
    fn stored_form_reads_back() {
        let letters = ('A'..='Z').chain('0'..='9').chain("ŞĞÜÖÇİßẞЖΩ".chars()).map(Key::Char);
        let functions = (1..=24).map(Key::Function);
        let named = NAMED_KEYS.iter().map(|named| named.key);
        for key in letters.chain(functions).chain(named) {
            for bits in 0..16 {
                let shortcut = Shortcut {
                    ctrl: bits & 1 != 0,
                    alt: bits & 2 != 0,
                    shift: bits & 4 != 0,
                    meta: bits & 8 != 0,
                    key,
                };
                assert_eq!(parsed(&shortcut.to_string()), shortcut, "{shortcut}");
            }
        }
    }

    #[test]
    fn stored_form_is_the_one_in_the_default_settings() {
        for text in ["ctrl+shift+v", "alt+space", "ctrl+f5"] {
            assert_eq!(parsed(text).to_string(), text);
        }
        assert_eq!(parsed("shift+cmd+v").to_string(), format!("{META_NAME}+shift+v"));
    }

    #[test]
    fn turkish_letters_keep_their_own_key() {
        // On a Turkish keyboard the key "ı" is the I key of other layouts, and "İ" is a key
        // of its own.
        assert_eq!(parsed("ctrl+ı").key, Key::Char('I'));
        assert_eq!(parsed("ctrl+i").key, Key::Char('I'));
        assert_eq!(parsed("ctrl+İ").key, Key::Char('İ'));
        assert_eq!(parsed("ctrl+ş").to_string(), "ctrl+ş");
    }

    #[test]
    fn caps_follow_the_platform() {
        let all = Shortcut { ctrl: true, alt: true, shift: true, meta: true, key: Key::Char('V') };
        assert_eq!(all.mac_caps(), ["⌃", "⌥", "⇧", "⌘", "V"]);
        assert_eq!(parsed("cmd+backspace").mac_caps(), ["⌘", "⌫"]);
        if !cfg!(target_os = "macos") {
            assert_eq!(parsed("ctrl+shift+v").caps(), ["Ctrl", "Shift", "V"]);
            assert_eq!(parsed("alt+pageup").caps(), ["Alt", "PgUp"]);
            assert_eq!(parsed("shift+f10").caps(), ["Shift", "F10"]);
        }
    }
}
