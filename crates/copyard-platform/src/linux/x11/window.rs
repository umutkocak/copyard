//! Windows of other programs, through the hints window managers agree on (EWMH).

use std::{
    thread,
    time::{Duration, Instant},
};

use copyard_core::SourceApp;
use image::RgbaImage;
use x11rb::{
    errors::ConnectionError,
    protocol::xproto::{Atom, AtomEnum, ClientMessageEvent, ConnectionExt, Window},
};

use super::Display;
use crate::linux::{
    apps::{self, App},
    icon,
};

/// How long a window manager may take to bring a window to the front.
const ACTIVATION_TIME: Duration = Duration::from_millis(300);
/// What an icon property may have at most, in bytes. Some hold every size up to 1024 pixels.
const MAX_ICONS: u32 = 8 << 20;

/// The window in front, unless it belongs to Copyard.
pub fn active(display: &Display) -> Option<Window> {
    in_front(display).filter(|window| process(display, *window) != Some(std::process::id()))
}

fn in_front(display: &Display) -> Option<Window> {
    let reply = display.property(display.root, display.atoms._NET_ACTIVE_WINDOW, AtomEnum::WINDOW, 4)?;
    reply.value32()?.next().filter(|window| *window != x11rb::NONE)
}

fn process(display: &Display, window: Window) -> Option<u32> {
    display.property(window, display.atoms._NET_WM_PID, AtomEnum::CARDINAL, 4)?.value32()?.next()
}

/// The two names a window gives itself, for example `google-chrome` and `Google-chrome`.
pub struct Class {
    pub instance: String,
    pub class: String,
}

pub fn class(display: &Display, window: Window) -> Option<Class> {
    let reply = display.property(window, AtomEnum::WM_CLASS, AtomEnum::STRING, 1024)?;
    let mut names =
        reply.value.split(|byte| *byte == 0).map(|name| String::from_utf8_lossy(name).into_owned());
    Some(Class { instance: names.next()?, class: names.next()? })
}

/// The app a window belongs to. Without a desktop entry its class stands in for the name.
pub fn app(display: &Display, window: Window) -> Option<SourceApp> {
    let class = class(display, window)?;
    if let Some(App { id, entry }) = apps::by_window_class(&class.instance, &class.class) {
        return Some(SourceApp { key: id, name: entry.name });
    }
    let name = if class.class.is_empty() { class.instance } else { class.class };
    (!name.is_empty()).then(|| SourceApp { key: name.to_lowercase(), name })
}

/// Brings a window to the front and waits until it is there.
pub fn activate(display: &Display, window: Window) -> bool {
    if in_front(display) == Some(window) {
        return true;
    }
    if !exists(display, window) || request_activation(display, window).is_err() {
        return false;
    }
    let deadline = Instant::now() + ACTIVATION_TIME;
    while Instant::now() < deadline {
        if in_front(display) == Some(window) {
            return true;
        }
        thread::sleep(Duration::from_millis(10));
    }
    false
}

fn exists(display: &Display, window: Window) -> bool {
    display.conn.get_window_attributes(window).is_ok_and(|cookie| cookie.reply().is_ok())
}

/// Asks the window manager to give a window the keyboard.
pub fn request_activation(display: &Display, window: Window) -> Result<(), ConnectionError> {
    // Two in the first field says that the user asked for it, so the window manager does not
    // treat it as an app that wants to steal the focus.
    let wish = [2, x11rb::CURRENT_TIME, 0, 0, 0];
    display.announce(ClientMessageEvent::new(32, window, display.atoms._NET_ACTIVE_WINDOW, wish))
}

pub fn is_full_screen(display: &Display, window: Window) -> bool {
    let states = display.property(window, display.atoms._NET_WM_STATE, AtomEnum::ATOM, 256);
    let full_screen: Atom = display.atoms._NET_WM_STATE_FULLSCREEN;
    states.is_some_and(|states| {
        states.value32().is_some_and(|mut states| states.any(|state| state == full_screen))
    })
}

/// The icon a running app gave its window, nearest to `size` pixels. For apps that are not
/// installed the usual way.
pub fn icon(display: &Display, app: &SourceApp, size: u32) -> Option<RgbaImage> {
    let windows =
        display.property(display.root, display.atoms._NET_CLIENT_LIST, AtomEnum::WINDOW, 64 << 10)?;
    windows
        .value32()?
        .filter(|window| self::app(display, *window).is_some_and(|other| other.key == app.key))
        .find_map(|window| {
            let icons =
                display.property(window, display.atoms._NET_WM_ICON, AtomEnum::CARDINAL, MAX_ICONS)?;
            icon::from_window_property(&icons.value32()?.collect::<Vec<u32>>(), size)
        })
}
