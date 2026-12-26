//! The keyboard layout in use.

use std::ptr::NonNull;

use objc2::MainThreadMarker;
use objc2_core_foundation::{CFData, CFRetained, CFType};

use super::{carbon, keycode, unix::layout::Layout};
use crate::hotkey::Key;

/// The letters, digits and signs have codes up to this one. Then come the keypad, whose
/// digits do not count, and keys that type nothing.
const LAST_CODE: u16 = 0x32;

/// The code of a key. `with_command` tells whether Command is held down with it: some layouts
/// type other letters then.
pub fn code(key: Key, with_command: bool, mtm: MainThreadMarker) -> Option<u8> {
    keycode::code(key, &layout(mtm), active(with_command))
}

/// The key with a code, under the name that [`code`] finds it by.
pub fn key(code: u16, with_command: bool, mtm: MainThreadMarker) -> Option<Key> {
    keycode::key(code.try_into().ok()?, &layout(mtm), active(with_command))
}

/// What a key types with Option, unless there is a key that types it without.
pub fn typed_with_option(key: Key, with_shift: bool, mtm: MainThreadMarker) -> Option<char> {
    let layout = layout(mtm);
    let code = keycode::code(key, &layout, active(false))?;
    // SAFETY: this is the main thread.
    let in_use = unsafe { layout_data(carbon::TISCopyCurrentKeyboardLayoutInputSource()) }?;
    let modifiers = if with_shift { carbon::OPTION | carbon::SHIFT } else { carbon::OPTION };
    let char = typed(&in_use, code.into(), modifiers)?;
    let without_option = active(false) * 2..active(false) * 2 + 2;
    let has_own_key = layout.rows().any(|(_, row)| row[without_option.clone()].contains(&char.into()));
    (!has_own_key).then_some(char)
}

/// Which part of [`layout`] counts.
fn active(with_command: bool) -> usize {
    if with_command { 0 } else { 1 }
}

/// What the keys type with Command, what they type without it, and what they type in the
/// Latin layout that belongs to, for example, a Russian one.
fn layout(_mtm: MainThreadMarker) -> Layout {
    // SAFETY: this is the main thread.
    let (in_use, latin) = unsafe {
        (
            layout_data(carbon::TISCopyCurrentKeyboardLayoutInputSource()),
            layout_data(carbon::TISCopyCurrentASCIICapableKeyboardLayoutInputSource()),
        )
    };
    let columns = [
        (&in_use, carbon::COMMAND),
        (&in_use, carbon::COMMAND | carbon::SHIFT),
        (&in_use, 0),
        (&in_use, carbon::SHIFT),
        (&latin, 0),
        (&latin, carbon::SHIFT),
    ];
    let symbol = |code: u16, (layout, modifiers): (&Option<CFRetained<CFData>>, u32)| {
        layout.as_ref().and_then(|layout| typed(layout, code, modifiers)).map_or(0, u32::from)
    };
    let symbols = (0..=LAST_CODE).flat_map(|code| columns.map(|column| symbol(code, column)));
    Layout::new(0, columns.len() / 2, columns.len() as u8, symbols.collect())
}

/// # Safety
///
/// Only on the main thread, with a source that the caller has to release or with null.
unsafe fn layout_data(source: *mut CFType) -> Option<CFRetained<CFData>> {
    // SAFETY: the caller passes the ownership on. The data belongs to the source, so it gets
    // a reference of its own before the source goes away.
    unsafe {
        let source = CFRetained::from_raw(NonNull::new(source)?);
        let data = carbon::TISGetInputSourceProperty(&source, carbon::kTISPropertyUnicodeKeyLayoutData);
        NonNull::new(data).map(|data| CFRetained::retain(data.cast()))
    }
}

/// The character a key types with these modifiers.
fn typed(layout: &CFData, code: u16, modifiers: u32) -> Option<char> {
    let mut text = [0; 4];
    let mut length = 0;
    // SAFETY: the data is a keyboard layout, and the buffer has the length that is given.
    let status = unsafe {
        carbon::UCKeyTranslate(
            layout.byte_ptr().cast(),
            code,
            carbon::ACTION_DISPLAY,
            modifiers >> 8,
            carbon::LMGetKbdType().into(),
            carbon::NO_DEAD_KEYS,
            &mut 0,
            text.len(),
            &mut length,
            text.as_mut_ptr(),
        )
    };
    let text = text.get(..length).filter(|_| status == carbon::NO_ERROR)?;
    char::decode_utf16(text.iter().copied()).next()?.ok()
}
