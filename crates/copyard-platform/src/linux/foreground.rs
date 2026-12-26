//! The window in front. Only X11 tells apps about each other's windows; on Wayland the
//! desktop gives the focus back by itself when Copyard's window closes.

use copyard_core::SourceApp;

use super::{
    apps, icon, session,
    unix::picture,
    x11::{Display, window},
};
use crate::window::Native;

const ICON_SIZE: u32 = 64;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// Missing on Wayland.
    pub window: Option<u32>,
}

impl Target {
    pub fn current() -> Option<Target> {
        if session::is_wayland() {
            return Some(Target { window: None });
        }
        let window = window::active(&display()?)?;
        Some(Target { window: Some(window) })
    }

    /// X11 does not tell in which order the windows were used.
    pub fn behind(_: &Native, known: Option<&Target>) -> Option<Target> {
        Target::current().or_else(|| known.cloned())
    }

    pub fn app(&self) -> Option<SourceApp> {
        window::app(&display()?, self.window?)
    }

    pub fn activate(&self) -> bool {
        let Some(window) = self.window else {
            return false;
        };
        display().is_some_and(|display| window::activate(&display, window))
    }
}

pub fn app_icon(app: &SourceApp) -> Option<Vec<u8>> {
    let installed = apps::by_id(&app.key).and_then(|app| icon::load(app.entry.icon.as_deref()?, ICON_SIZE));
    let picture = installed.or_else(|| window::icon(&display()?, app, ICON_SIZE))?;
    picture::square_png(picture, ICON_SIZE)
}

/// Only a window that is on the screen can have the keyboard.
pub fn is_stolen() -> bool {
    false
}

/// In a Wayland session this only knows about X11 apps, which most games are.
pub fn is_full_screen() -> bool {
    let is_full_screen = |display: Display| {
        window::active(&display).is_some_and(|window| window::is_full_screen(&display, window))
    };
    display().is_some_and(is_full_screen)
}

/// Connecting takes about a millisecond. A connection that stays open would have to be read
/// all the time.
fn display() -> Option<Display> {
    if !session::has_x11() {
        return None;
    }
    Display::open().inspect_err(|error| log::warn!("{error}")).ok()
}
