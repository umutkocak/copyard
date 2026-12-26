//! Windows 10 and 11.

mod apps;
pub mod autostart;
pub mod clipboard;
mod com;
pub mod dirs;
pub mod drag;
pub mod foreground;
pub mod hotkey;
pub mod instance;
pub mod memory;
mod message_window;
pub mod ocr;
pub mod others;
pub mod paste;
mod pixels;
mod process;
pub mod recorder;
pub mod screen;
pub mod setup;
pub mod tray;
pub mod typing;

impl From<windows::core::Error> for crate::Error {
    fn from(error: windows::core::Error) -> Self {
        crate::Error::System(error.to_string())
    }
}
