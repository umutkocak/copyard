//! Not built yet: the shortcuts for screenshots say so instead of doing nothing.

use std::path::PathBuf;

use copyard_core::SourceApp;

use crate::{
    Error, Result,
    screen::{AppWindow, Screen},
    window,
};

const MISSING: Error = Error::Unsupported(copyard_core::mark!("screenshots"));

pub fn is_available() -> bool {
    false
}

pub fn screens() -> Result<Vec<Screen>> {
    Err(MISSING)
}

pub fn capture(_: &Screen) -> Result<Vec<u8>> {
    Err(MISSING)
}

pub fn windows() -> Vec<AppWindow> {
    Vec::new()
}

pub fn app(_: &AppWindow) -> Option<SourceApp> {
    None
}

/// Not only for screenshots: a card is dragged with it.
pub fn pointer() -> Option<(i32, i32)> {
    window::pointer()
}

pub fn settle() {}

pub fn folder() -> Result<PathBuf> {
    Err(MISSING)
}
