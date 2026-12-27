//! Tells exactly which keys are pressed, for choosing a shortcut.
//!
//! What an interface library reports is made for typing: a key arrives as the character it
//! types, so the same key has other names with Shift, and Print Screen has none at all. A
//! shortcut needs the key itself, under the name it has in [`crate::hotkey`].

use crate::{Result, hotkey::Shortcut};

#[cfg(target_os = "macos")]
use crate::macos::recorder as native;
#[cfg(windows)]
use crate::windows::recorder as native;

/// The keys that only change what other keys do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// The Windows key, Command or Super.
    pub meta: bool,
}

/// Something that was pressed or let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// These modifiers are held now.
    Held(Modifiers),
    /// A key went down, together with the modifiers that are held.
    Key(Shortcut),
    /// A key that no shortcut can have went down.
    Other,
}

/// Takes every key away from the windows of its thread until it is dropped.
pub struct Recorder {
    _inner: native::Recorder,
}

impl Recorder {
    /// Has to be called on the thread of the window that has the keyboard. `on_press` runs on
    /// that thread too, in the middle of its message loop, so it should only pass the news on.
    ///
    /// Not available on Linux yet.
    pub fn start(on_press: impl Fn(Press) + 'static) -> Result<Recorder> {
        native::Recorder::start(on_press).map(|inner| Recorder { _inner: inner })
    }
}

/// The character a shortcut with Ctrl and Alt types on the current keyboard, because AltGr
/// is the same as those two. On a Mac it is Option alone that types more characters. A shortcut
/// like that would take the character away.
pub fn typed_by(shortcut: &Shortcut) -> Option<char> {
    if is_alt_gr(shortcut) { native::typed_by(shortcut) } else { None }
}

/// The same for all keyboards the user can switch between.
pub fn typed_on_any_keyboard(shortcut: &Shortcut) -> Option<char> {
    if is_alt_gr(shortcut) { native::typed_on_any_keyboard(shortcut) } else { None }
}

fn is_alt_gr(shortcut: &Shortcut) -> bool {
    shortcut.alt && shortcut.ctrl != cfg!(target_os = "macos") && !shortcut.meta
}

#[cfg(target_os = "linux")]
mod native {
    use super::{Press, Shortcut};
    use crate::{Error, Result};

    pub struct Recorder;

    impl Recorder {
        pub fn start(_: impl Fn(Press) + 'static) -> Result<Recorder> {
            Err(Error::Unsupported(copyard_core::mark!("reading keys for a shortcut")))
        }
    }

    pub fn typed_by(_: &Shortcut) -> Option<char> {
        None
    }

    pub fn typed_on_any_keyboard(_: &Shortcut) -> Option<char> {
        None
    }
}
