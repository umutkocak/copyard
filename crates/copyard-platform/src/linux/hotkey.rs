//! Global shortcuts: an X server hands them out itself, a Wayland desktop through its portal.

use super::{portal, session, x11};
use crate::hotkey::{HotkeyError, Shortcut};

pub enum Hotkeys {
    Portal(portal::Hotkeys),
    X11(x11::hotkeys::Hotkeys),
}

impl Hotkeys {
    pub fn new(on_press: impl Fn(u32) + Send + 'static) -> Result<Hotkeys, HotkeyError> {
        // The X server of a Wayland session only sees the keys pressed in X11 apps.
        if session::is_wayland() {
            portal::Hotkeys::new(on_press).map(Hotkeys::Portal)
        } else {
            x11::hotkeys::Hotkeys::new(on_press).map(Hotkeys::X11)
        }
    }

    pub fn set(&self, slot: u32, shortcut: Option<Shortcut>) -> Result<(), HotkeyError> {
        match self {
            Hotkeys::Portal(hotkeys) => hotkeys.set(slot, shortcut),
            Hotkeys::X11(hotkeys) => hotkeys.set(slot, shortcut),
        }
    }
}
