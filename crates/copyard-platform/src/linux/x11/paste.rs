//! Pressing the paste shortcut in another window, with the XTest extension.

use std::{
    thread,
    time::{Duration, Instant},
};

use x11rb::{
    errors::{ConnectionError, ReplyError},
    protocol::{
        xproto::{ConnectionExt as _, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, ModMask, Window},
        xtest::ConnectionExt as _,
    },
    wrapper::ConnectionExt as _,
};

use super::{
    Display, failed,
    keyboard::{Keyboard, active_layout},
    owner, window,
};
use crate::{Error, Result, hotkey::Key, linux::apps};

/// How long the user may take to let go of the shortcut that opened Copyard.
const RELEASE_TIME: Duration = Duration::from_millis(400);
/// Window managers report a window as active a moment before it gets the keys.
const FOCUS_TIME: Duration = Duration::from_millis(20);

const CONTROL_LEFT: u32 = 0xffe3;
const SHIFT_LEFT: u32 = 0xffe1;
const INSERT: u32 = 0xff63;

pub fn paste_into(display: &Display, target: Window) -> Result<()> {
    display
        .conn
        .xtest_get_version(2, 2)
        .map_err(|_| Error::Unsupported(copyard_core::mark!("the X server does not let apps press keys")))?
        .reply()
        .map_err(failed)?;
    if !window::activate(display, target) {
        return Err(Error::TargetGone);
    }
    let keyboard = Keyboard::read(display).ok_or_else(|| failed("there is no keyboard"))?;
    let shortcut = Shortcut::find(display, &keyboard, target)?;
    thread::sleep(FOCUS_TIME);
    let is_control_down = let_go_of_modifiers(display, &keyboard).map_err(failed)?;
    let_go_of_other_keys(display, &keyboard).map_err(failed)?;
    match shortcut {
        Shortcut::ShiftInsert { shift, insert } => {
            press_without_control(display, &keyboard, &[shift, insert])
        }
        Shortcut::ControlV { keys } if is_control_down => press(display, &keys[1..]),
        Shortcut::ControlV { keys } => press(display, &keys),
    }
    .map_err(failed)
}

/// Presses a key without any modifier.
pub fn press_alone(display: &Display, target: Window, key: Key) -> Result<()> {
    if !window::activate(display, target) {
        return Err(Error::TargetGone);
    }
    let keyboard = Keyboard::read(display).ok_or_else(|| failed("there is no keyboard"))?;
    let code = keyboard.code(key, active_layout(display)).ok_or_else(|| failed("a key is missing"))?;
    let_go_of_modifiers(display, &keyboard).map_err(failed)?;
    press_without_control(display, &keyboard, &[code]).map_err(failed)
}

/// The key codes of the shortcut that pastes.
enum Shortcut {
    ControlV {
        /// Ctrl, Shift in some terminals, and V.
        keys: Vec<u8>,
    },
    /// Where Ctrl+V belongs to the program that runs inside a terminal. Ctrl+Shift+V would
    /// paste in most of them, but it is Copyard's own shortcut, and the oldest do not know it.
    /// Shift+Insert works in all, and pastes the selected text in most.
    ShiftInsert { shift: u8, insert: u8 },
}

impl Shortcut {
    fn find(display: &Display, keyboard: &Keyboard, target: Window) -> Result<Shortcut> {
        let code = |code: Option<u8>| code.ok_or_else(|| failed("a key is missing"));
        let control = code(keyboard.code_of(CONTROL_LEFT))?;
        let letter = code(keyboard.code(Key::Char('V'), active_layout(display)))?;
        let wants_insert = window::class(display, target)
            .is_some_and(|class| apps::pastes_with_insert(&class.instance, &class.class));
        if !wants_insert {
            return Ok(Shortcut::ControlV { keys: vec![control, letter] });
        }
        let shift = code(keyboard.code_of(SHIFT_LEFT))?;
        match keyboard.code_of(INSERT) {
            Some(insert) if owner::select()? => Ok(Shortcut::ShiftInsert { shift, insert }),
            // The clipboard belongs to the Wayland side of the session.
            _ => Ok(Shortcut::ControlV { keys: vec![control, shift, letter] }),
        }
    }
}

/// Presses keys while Ctrl is up, even when the user holds it. They may press V once more, so
/// it goes down again after that.
fn press_without_control(
    display: &Display,
    keyboard: &Keyboard,
    keys: &[u8],
) -> std::result::Result<(), ReplyError> {
    let mut control = keys_down(display)?;
    control.retain(|code| keyboard.keys_of(ModMask::CONTROL).any(|key| key == *code));
    for code in &control {
        fake(display, KEY_RELEASE_EVENT, *code)?;
    }
    press(display, keys)?;
    for code in &control {
        fake(display, KEY_PRESS_EVENT, *code)?;
    }
    display.conn.sync()
}

/// With Shift or Super still down the target would see another shortcut. Whoever holds on
/// for too long gets the keys released for them.
///
/// Returns whether the user holds Ctrl. It may stay down: it is part of the shortcut, and
/// somebody who pastes several clips in a row keeps it down all the time.
fn let_go_of_modifiers(display: &Display, keyboard: &Keyboard) -> std::result::Result<bool, ReplyError> {
    let unwanted = ModMask::SHIFT | ModMask::M1 | ModMask::M4 | ModMask::M5;
    let has = |state: u16, modifiers: ModMask| state & u16::from(modifiers) != 0;
    let deadline = Instant::now() + RELEASE_TIME;
    loop {
        let state = u16::from(display.conn.query_pointer(display.root)?.reply()?.mask);
        let is_late = Instant::now() >= deadline;
        if has(state, unwanted) && is_late {
            release(display, |code| keyboard.keys_of(unwanted).any(|key| key == code))?;
        }
        if !has(state, unwanted) || is_late {
            return Ok(has(state, ModMask::CONTROL));
        }
        thread::sleep(Duration::from_millis(10));
    }
}

/// The user may still hold the shortcut that asked for this paste. Until its letter is up,
/// the server sends all keys to the owner of the shortcut, and it ignores a second press of
/// a key that is down.
fn let_go_of_other_keys(display: &Display, keyboard: &Keyboard) -> std::result::Result<(), ReplyError> {
    let modifiers: Vec<u8> = keyboard.keys_of(ModMask::from(0xff_u16)).collect();
    release(display, |code| !modifiers.contains(&code))
}

/// Lets go of the `chosen` ones among the keys that are down.
fn release(display: &Display, chosen: impl Fn(u8) -> bool) -> std::result::Result<(), ReplyError> {
    for code in keys_down(display)?.into_iter().filter(|code| chosen(*code)) {
        fake(display, KEY_RELEASE_EVENT, code)?;
    }
    Ok(())
}

/// The codes of all keys that are down.
fn keys_down(display: &Display) -> std::result::Result<Vec<u8>, ReplyError> {
    let down = display.conn.query_keymap()?.reply()?.keys;
    let is_down = |code: &u8| down[usize::from(code / 8)] & (1 << (code % 8)) != 0;
    Ok((0..=u8::MAX).filter(is_down).collect())
}

/// Presses keys in this order and lets go of them in the opposite one.
fn press(display: &Display, keys: &[u8]) -> std::result::Result<(), ReplyError> {
    for code in keys {
        fake(display, KEY_PRESS_EVENT, *code)?;
    }
    for code in keys.iter().rev() {
        fake(display, KEY_RELEASE_EVENT, *code)?;
    }
    // The connection closes after this, and until then the server has to have it all.
    display.conn.sync()
}

fn fake(display: &Display, event: u8, code: u8) -> std::result::Result<(), ConnectionError> {
    display.conn.xtest_fake_input(event, code, x11rb::CURRENT_TIME, x11rb::NONE, 0, 0, 0).map(drop)
}
