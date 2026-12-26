//! The keyboard of an X server.

use x11rb::{
    connection::Connection,
    protocol::{
        xkb::{self, ConnectionExt as _},
        xproto::{ConnectionExt as _, ModMask},
    },
};
use xkeysym::Keysym;

use super::Display;
use crate::{
    hotkey::Key,
    linux::{keys, unix::layout::Layout},
};

/// The core protocol reliably lists two of the layouts a user can switch between.
const LAYOUTS: usize = 2;
const NUM_LOCK: u32 = 0xff7f;

pub struct Keyboard {
    layout: Layout,
    /// The key codes behind each of the eight modifiers.
    modifiers: Vec<Vec<u8>>,
}

impl Keyboard {
    pub fn read(display: &Display) -> Option<Keyboard> {
        let setup = display.conn.setup();
        let count = setup.max_keycode - setup.min_keycode + 1;
        let mapping = display.conn.get_keyboard_mapping(setup.min_keycode, count).ok()?;
        let modifiers = display.conn.get_modifier_mapping().ok()?;
        let mapping = mapping.reply().ok()?;
        let modifiers = modifiers.reply().ok()?;
        let symbols = mapping.keysyms.iter().map(|symbol| character_or_symbol(*symbol)).collect();
        let keys_per_modifier = usize::from(modifiers.keycodes_per_modifier()).max(1);
        Some(Keyboard {
            layout: Layout::new(setup.min_keycode, LAYOUTS, mapping.keysyms_per_keycode, symbols),
            modifiers: modifiers.keycodes.chunks(keys_per_modifier).map(<[u8]>::to_vec).collect(),
        })
    }

    pub fn code(&self, key: Key, layout: usize) -> Option<u8> {
        keys::code(key, &self.layout, layout)
    }

    /// The first key with this symbol.
    pub fn code_of(&self, symbol: u32) -> Option<u8> {
        self.codes_of(symbol).next()
    }

    /// The codes of all keys with this symbol, in any column.
    fn codes_of(&self, symbol: u32) -> impl Iterator<Item = u8> {
        self.layout.rows().filter(move |(_, row)| row.contains(&symbol)).map(|(code, _)| code)
    }

    /// The bit NumLock sets in the state of every key press. It differs between systems.
    pub fn num_lock(&self) -> ModMask {
        let keys: Vec<u8> = self.codes_of(NUM_LOCK).collect();
        let modifier = self.modifiers.iter().position(|codes| codes.iter().any(|code| keys.contains(code)));
        ModMask::from(modifier.map_or(0, |index| 1_u16 << index))
    }

    /// The keys that set one of these modifiers.
    pub fn keys_of(&self, modifiers: ModMask) -> impl Iterator<Item = u8> {
        self.modifiers
            .iter()
            .enumerate()
            .filter(move |(index, _)| u16::from(modifiers) & (1 << index) != 0)
            .flat_map(|(_, codes)| codes.iter().copied())
            .filter(|code| *code != 0)
    }
}

/// The layout the user has switched to, starting at zero.
pub fn active_layout(display: &Display) -> usize {
    let ask = || {
        display.conn.xkb_use_extension(1, 0).ok()?.reply().ok()?;
        display.conn.xkb_get_state(xkb::ID::USE_CORE_KBD.into()).ok()?.reply().ok()
    };
    ask().map_or(0, |state| u8::from(state.group).into())
}

/// Symbols from `0xff00` on are the keys that type nothing, and those of the keypad.
fn character_or_symbol(symbol: u32) -> u32 {
    match Keysym::new(symbol).key_char() {
        Some(char) if !(0xff00..=0xffff).contains(&symbol) => u32::from(char),
        _ => symbol,
    }
}
