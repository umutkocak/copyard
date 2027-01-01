//! Everything Copyard asks of the operating system.
//!
//! Each module is one capability with the same functions on every platform. The code for
//! a platform lives in `windows/`, `macos/` and `linux/`; the modules here choose between
//! them. Callbacks are called from threads this crate owns, never from the caller's.

pub mod alert;
pub mod autostart;
pub mod clipboard;
pub mod clock;
pub mod console;
pub mod device;
pub mod dirs;
pub mod download;
pub mod drag;
pub mod foreground;
pub mod hotkey;
pub mod instance;
pub mod language;
pub mod memory;
pub mod ocr;
pub mod others;
pub mod paste;
pub mod recorder;
pub mod screen;
pub mod setup;
pub mod tray;
pub mod typing;
pub mod window;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

// The folder of the platform this is built for. It has a module for each public module
// above, with the same functions and types under the same names.
#[cfg(target_os = "linux")]
use crate::linux as sys;
#[cfg(target_os = "macos")]
use crate::macos as sys;
#[cfg(windows)]
use crate::windows as sys;

use copyard_core::{lang::text, t};

/// Why the operating system said no.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{}", t!("the clipboard is in use by another app"))]
    ClipboardBusy,
    #[error("{}", t!("macOS does not let Copyard press keys yet"))]
    PermissionMissing,
    #[error("{}", t!("the window to paste into is gone"))]
    TargetGone,
    #[error("{}", t!("this window runs as administrator, so Copyard cannot press keys in it"))]
    TargetElevated,
    #[error("{}", t!("your keyboard has no key for {letter}, and this window takes nothing but keys", letter = .0))]
    NoKeyFor(char),
    #[error("{}", t!("typing stopped, because {reason}", reason = text(.0)))]
    Stopped(&'static str),
    #[error("{}", t!("this is not available on this system: {reason}", reason = text(.0)))]
    Unsupported(&'static str),
    #[error("{0}")]
    System(String),
}

pub type Result<T> = std::result::Result<T, Error>;
