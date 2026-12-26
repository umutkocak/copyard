//! The keys of a shortcut under the names X11 and the desktop portal use.

use super::unix::layout::Layout;
use crate::hotkey::{Key, Shortcut};

/// The code of a key, looked up in the keyboard layout `active` first.
pub fn code(key: Key, layout: &Layout, active: usize) -> Option<u8> {
    let found = match key {
        Key::Char(char) => layout.code_of_char(char, active),
        _ => layout.code_of_symbol(symbol(key)?, active),
    };
    let exists = |code: &u8| layout.rows().any(|(known, _)| known == *code);
    found.or_else(|| us_key_code(key).filter(exists))
}

/// The key symbol of a key that has a fixed one. Letters and digits are looked up by what
/// they type instead, because each keyboard layout puts them elsewhere.
fn symbol(key: Key) -> Option<u32> {
    let symbol = match key {
        Key::Char(_) => return None,
        Key::Function(number) => 0xffbe + u32::from(number.max(1)) - 1,
        Key::Space => 0x20,
        Key::Tab => 0xff09,
        Key::Enter => 0xff0d,
        Key::Escape => 0xff1b,
        Key::Backspace => 0xff08,
        Key::Delete => 0xffff,
        Key::Insert => 0xff63,
        Key::Home => 0xff50,
        Key::End => 0xff57,
        Key::PageUp => 0xff55,
        Key::PageDown => 0xff56,
        Key::Up => 0xff52,
        Key::Down => 0xff54,
        Key::Left => 0xff51,
        Key::Right => 0xff53,
        Key::PrintScreen => 0xff61,
        Key::Backquote => 0x60,
        Key::Minus => 0x2d,
        Key::Equal => 0x3d,
        Key::Comma => 0x2c,
        Key::Period => 0x2e,
        Key::Slash => 0x2f,
        Key::Semicolon => 0x3b,
    };
    Some(symbol)
}

/// Where the key sits on a US keyboard, as an X11 key code. For layouts that do not have the
/// character at all, such as a Russian one for `V`.
fn us_key_code(key: Key) -> Option<u8> {
    const ROWS: [(u8, &str); 4] =
        [(10, "1234567890-="), (24, "QWERTYUIOP"), (38, "ASDFGHJKL;"), (52, "ZXCVBNM,./")];
    let char = match key {
        Key::Backquote => return Some(49),
        Key::Char(char) => char,
        Key::Minus => '-',
        Key::Equal => '=',
        Key::Comma => ',',
        Key::Period => '.',
        Key::Slash => '/',
        Key::Semicolon => ';',
        _ => return None,
    };
    ROWS.iter().find_map(|(first, keys)| keys.find(char).map(|position| first + position as u8))
}

/// The shortcut the way the global shortcuts portal wants it: `CTRL+SHIFT+v`.
pub fn portal_trigger(shortcut: &Shortcut) -> String {
    let modifiers = [
        (shortcut.ctrl, "CTRL+"),
        (shortcut.alt, "ALT+"),
        (shortcut.shift, "SHIFT+"),
        (shortcut.meta, "LOGO+"),
    ];
    let mut trigger: String = modifiers.iter().filter(|(held, _)| *held).map(|(_, name)| *name).collect();
    trigger.push_str(&portal_key(shortcut.key));
    trigger
}

/// Names of key symbols without the `XK_` in front.
fn portal_key(key: Key) -> String {
    let name = match key {
        Key::Char(char) => {
            let char = char.to_lowercase().next().unwrap_or(char);
            return if char.is_ascii() { char.to_string() } else { format!("U{:04X}", u32::from(char)) };
        }
        Key::Function(number) => return format!("F{number}"),
        Key::Space => "space",
        Key::Tab => "Tab",
        Key::Enter => "Return",
        Key::Escape => "Escape",
        Key::Backspace => "BackSpace",
        Key::Delete => "Delete",
        Key::Insert => "Insert",
        Key::Home => "Home",
        Key::End => "End",
        Key::PageUp => "Page_Up",
        Key::PageDown => "Page_Down",
        Key::Up => "Up",
        Key::Down => "Down",
        Key::Left => "Left",
        Key::Right => "Right",
        Key::PrintScreen => "Print",
        Key::Backquote => "grave",
        Key::Minus => "minus",
        Key::Equal => "equal",
        Key::Comma => "comma",
        Key::Period => "period",
        Key::Slash => "slash",
        Key::Semicolon => "semicolon",
    };
    name.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_of_named_keys() {
        assert_eq!(symbol(Key::Char('V')), None);
        assert_eq!(symbol(Key::Function(1)), Some(0xffbe));
        assert_eq!(symbol(Key::Function(12)), Some(0xffc9));
        assert_eq!(symbol(Key::Function(24)), Some(0xffd5));
        assert_eq!(symbol(Key::Backquote), Some(u32::from('`')));
    }

    #[test]
    fn us_positions() {
        // The numbers of the evdev driver, eight more than those of the Linux kernel.
        for (key, code) in [
            (Key::Char('1'), 10),
            (Key::Char('0'), 19),
            (Key::Char('Q'), 24),
            (Key::Char('A'), 38),
            (Key::Char('V'), 55),
            (Key::Char('M'), 58),
            (Key::Slash, 61),
            (Key::Backquote, 49),
        ] {
            assert_eq!(us_key_code(key), Some(code), "{key:?}");
        }
        assert_eq!(us_key_code(Key::Char('Ş')), None);
        assert_eq!(us_key_code(Key::Enter), None);
    }

    #[test]
    fn positions_of_a_us_keyboard_when_nothing_types_the_letter() {
        let columns = 2;
        let russian = Layout::new(8, 1, columns, vec![0; 248 * usize::from(columns)]);
        assert_eq!(code(Key::Char('V'), &russian, 0), Some(55));
        assert_eq!(code(Key::Char('Ş'), &russian, 0), None);
        let tiny = Layout::new(10, 1, columns, vec![u32::from('ф'), u32::from('Ф')]);
        assert_eq!(code(Key::Char('V'), &tiny, 0), None);
    }

    #[test]
    fn keypad_digits_do_not_count() {
        const KEYPAD_1: u32 = 0xffb1;
        let layout = Layout::new(8, 1, 2, vec![0xff9c, KEYPAD_1, u32::from('1'), u32::from('!')]);
        assert_eq!(code(Key::Char('1'), &layout, 0), Some(9));
        assert_eq!(code(Key::Slash, &layout, 0), None);
    }

    #[test]
    fn triggers_for_the_portal() {
        let trigger = |text: &str| portal_trigger(&text.parse().unwrap());
        assert_eq!(trigger("ctrl+shift+v"), "CTRL+SHIFT+v");
        assert_eq!(trigger("super+alt+f5"), "ALT+LOGO+F5");
        assert_eq!(trigger("ctrl+`"), "CTRL+grave");
        assert_eq!(trigger("ctrl+ş"), "CTRL+U015F");
        assert_eq!(trigger("space"), "space");
    }
}
