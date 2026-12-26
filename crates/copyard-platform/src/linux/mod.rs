//! Linux, on X11 and on Wayland.

mod apps;
pub mod autostart;
mod clip;
pub mod clipboard;
mod desktop_entry;
pub mod dirs;
pub mod drag;
pub mod foreground;
pub mod hotkey;
mod icon;
mod icon_theme;
pub mod instance;
mod keys;
pub mod memory;
pub mod ocr;
pub mod others;
pub mod paste;
mod poll;
mod portal;
pub mod screen;
pub(crate) mod session;
mod smaps;
mod svg;
pub mod tray;
pub mod typing;
#[path = "../unix/mod.rs"]
mod unix;
mod wayland;
pub(crate) mod x11;

/// The name of Copyard's desktop entry, without the ending. Desktops know the app by it.
const APP_ID: &str = "io.github.umutkocak.copyard";
