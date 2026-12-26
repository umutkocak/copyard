//! Virtual key codes, which stand for places on the keyboard and not for what a key types.

use super::unix::layout::Layout;
use crate::hotkey::{Key, Shortcut};

/// The signs of the codes from zero on, on a US keyboard. The `§` is only on ISO keyboards.
const US_KEYS: &str = "ASDFHGZXCV§BQWERYT123465=97-80]OU[IP\nLJ'K;\\,/NM.\t `";
/// The codes of F1 to F20, the last one macOS has.
const FUNCTION_KEYS: [u8; 20] = [
    0x7a, 0x78, 0x63, 0x76, 0x60, 0x61, 0x62, 0x64, 0x65, 0x6d, 0x67, 0x6f, 0x69, 0x6b, 0x71, 0x6a, 0x40,
    0x4f, 0x50, 0x5a,
];
/// The other keys that have the same place on every keyboard.
const FIXED: [(Key, u8); 16] = [
    (Key::Space, 0x31),
    (Key::Tab, 0x30),
    (Key::Enter, 0x24),
    (Key::Escape, 0x35),
    (Key::Backspace, 0x33),
    (Key::Delete, 0x75),
    // PC keyboards have these two where Apple's have Help and F13.
    (Key::Insert, 0x72),
    (Key::PrintScreen, 0x69),
    (Key::Home, 0x73),
    (Key::End, 0x77),
    (Key::PageUp, 0x74),
    (Key::PageDown, 0x79),
    (Key::Up, 0x7e),
    (Key::Down, 0x7d),
    (Key::Left, 0x7b),
    (Key::Right, 0x7c),
];

/// The code of a key, looked up in the keyboard layout `active` first.
pub fn code(key: Key, layout: &Layout, active: usize) -> Option<u8> {
    let sign = match key {
        Key::Char(char) => {
            return layout.code_of_char(char, active).or_else(|| us_code(char));
        }
        Key::Function(number) => {
            return FUNCTION_KEYS.get(usize::from(number).checked_sub(1)?).copied();
        }
        Key::Backquote => '`',
        Key::Minus => '-',
        Key::Equal => '=',
        Key::Comma => ',',
        Key::Period => '.',
        Key::Slash => '/',
        Key::Semicolon => ';',
        key => return FIXED.iter().find(|(fixed, _)| *fixed == key).map(|(_, code)| *code),
    };
    layout.code_of_symbol(sign.into(), active).or_else(|| us_code(sign))
}

/// The name of the key with this code. Only a name that leads back to the same key counts, so
/// the shortcut that is registered later is the one that was pressed.
pub fn key(code: u8, layout: &Layout, active: usize) -> Option<Key> {
    if let Some(place) = FUNCTION_KEYS.iter().position(|other| *other == code) {
        return Some(Key::Function(place as u8 + 1));
    }
    if let Some((key, _)) = FIXED.iter().find(|(_, other)| *other == code) {
        return Some(*key);
    }
    let row = layout.rows().find(|(other, _)| *other == code).map_or(&[][..], |(_, row)| row);
    let signs = || {
        let active_first = row.chunks(2).nth(active).into_iter().chain(row.chunks(2));
        let typed = active_first.flatten().filter_map(|symbol| char::from_u32(*symbol));
        typed.chain(US_KEYS.chars().nth(code.into()))
    };
    // A French keyboard needs Shift for the digits, and calls their keys "é" or "ç" without it.
    let digits = signs().filter(char::is_ascii_digit);
    digits.chain(signs()).filter_map(named).find(|key| self::code(*key, layout, active) == Some(code))
}

/// The key a shortcut names by this sign. Letters that are not Latin are not among them: a
/// Russian keyboard types Latin ones with Command, and so does the next layout.
fn named(sign: char) -> Option<Key> {
    const AFTER_LATIN: char = '\u{250}';
    let shortcut = sign.to_string().parse::<Shortcut>().ok().filter(|_| sign < AFTER_LATIN)?;
    Some(shortcut.key)
}

/// For layouts that do not have the sign at all.
fn us_code(sign: char) -> Option<u8> {
    US_KEYS.chars().position(|key| key == sign).map(|position| position as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nothing() -> Layout {
        Layout::new(0, 1, 2, Vec::new())
    }

    #[test]
    fn places_on_a_us_keyboard() {
        // The `kVK_ANSI_` numbers of Carbon's Events.h.
        for (key, expected) in [
            (Key::Char('A'), 0x00),
            (Key::Char('V'), 0x09),
            (Key::Char('B'), 0x0b),
            (Key::Char('T'), 0x11),
            (Key::Char('1'), 0x12),
            (Key::Char('6'), 0x16),
            (Key::Char('5'), 0x17),
            (Key::Equal, 0x18),
            (Key::Minus, 0x1b),
            (Key::Char('0'), 0x1d),
            (Key::Char('P'), 0x23),
            (Key::Char('L'), 0x25),
            (Key::Semicolon, 0x29),
            (Key::Comma, 0x2b),
            (Key::Slash, 0x2c),
            (Key::Char('M'), 0x2e),
            (Key::Period, 0x2f),
            (Key::Backquote, 0x32),
        ] {
            assert_eq!(code(key, &nothing(), 0), Some(expected), "{key:?}");
        }
        // The keys in between have names of their own.
        assert_eq!(us_code('\n'), code(Key::Enter, &nothing(), 0));
        assert_eq!(us_code('\t'), code(Key::Tab, &nothing(), 0));
        assert_eq!(us_code(' '), code(Key::Space, &nothing(), 0));
    }

    #[test]
    fn the_layout_comes_first() {
        // A German keyboard types Y where a US keyboard has Z.
        let mut symbols = vec![0; 128 * 2];
        symbols[6 * 2] = 'y'.into();
        symbols[0x10 * 2] = 'z'.into();
        symbols[0x2c * 2] = '-'.into();
        let german = Layout::new(0, 1, 2, symbols);
        assert_eq!(code(Key::Char('Y'), &german, 0), Some(0x06));
        assert_eq!(code(Key::Char('Z'), &german, 0), Some(0x10));
        assert_eq!(code(Key::Minus, &german, 0), Some(0x2c));
        assert_eq!(code(Key::Char('V'), &german, 0), Some(0x09));
    }

    #[test]
    fn function_keys_end_at_twenty() {
        assert_eq!(code(Key::Function(1), &nothing(), 0), Some(0x7a));
        assert_eq!(code(Key::Function(20), &nothing(), 0), Some(0x5a));
        assert_eq!(code(Key::Function(21), &nothing(), 0), None);
        assert_eq!(code(Key::Function(0), &nothing(), 0), None);
    }

    #[test]
    fn letters_no_keyboard_here_has() {
        assert_eq!(code(Key::Char('Ş'), &nothing(), 0), None);
    }

    /// A few keys of a keyboard. Each comes with what it types alone and with Shift, first in one
    /// layout and then in the next.
    fn keyboard(keys: &[(u8, &str)]) -> Layout {
        let columns = keys[0].1.chars().count();
        let mut symbols = vec![0; 0x33 * columns];
        for (code, signs) in keys {
            let row = &mut symbols[usize::from(*code) * columns..];
            row.iter_mut().zip(signs.chars()).for_each(|(symbol, sign)| *symbol = sign.into());
        }
        Layout::new(0, columns / 2, columns as u8, symbols)
    }

    #[test]
    fn a_key_has_the_same_name_with_shift() {
        // Shift makes "^" and "/" of the digits here, which are other keys on a US keyboard.
        let turkish = keyboard(&[
            (0x14, "3^"),
            (0x1a, "7/"),
            (0x22, "ıI"),
            (0x27, "iİ"),
            (0x2b, "öÖ"),
            (0x2c, ".:"),
            (0x18, "-_"),
            (0x1b, "*?"),
        ]);
        for (code, name) in [
            (0x14, Some(Key::Char('3'))),
            (0x1a, Some(Key::Char('7'))),
            (0x22, Some(Key::Char('I'))),
            (0x27, Some(Key::Char('İ'))),
            (0x2b, Some(Key::Char('Ö'))),
            (0x2c, Some(Key::Period)),
            (0x18, Some(Key::Minus)),
            // The key of "-" on a US keyboard.
            (0x1b, None),
            (0x32, Some(Key::Backquote)),
            (0x69, Some(Key::Function(13))),
            (0x7e, Some(Key::Up)),
        ] {
            assert_eq!(key(code, &turkish, 0), name, "{code:#x}");
        }
    }

    #[test]
    fn a_name_is_a_digit_or_latin_where_that_is_possible() {
        let french = keyboard(&[(0x13, "é2"), (0x27, "ù%")]);
        assert_eq!(key(0x13, &french, 0), Some(Key::Char('2')));
        assert_eq!(key(0x27, &french, 0), Some(Key::Char('Ù')));
        // What the keys type with Command comes first here, and the Russian letters second.
        let russian = keyboard(&[(0x00, "aAфФ"), (0x2b, ",<бБ"), (0x14, "3#3№")]);
        for active in [0, 1] {
            assert_eq!(key(0x00, &russian, active), Some(Key::Char('A')));
            assert_eq!(key(0x2b, &russian, active), Some(Key::Comma));
            assert_eq!(key(0x14, &russian, active), Some(Key::Char('3')));
        }
    }

    #[test]
    fn a_name_leads_back_to_its_key() {
        let named: Vec<_> = (0..0x80).filter_map(|code| Some((code, key(code, &nothing(), 0)?))).collect();
        assert_eq!(named.len(), 26 + 10 + 7 + FUNCTION_KEYS.len() + FIXED.len() - 1, "F13 is Print Screen");
        assert!(named.iter().all(|(place, key)| code(*key, &nothing(), 0) == Some(*place)), "{named:?}");
    }
}
