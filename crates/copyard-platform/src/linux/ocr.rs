//! Linux desktops have no text recognition of their own.

use crate::{Error, Result};

pub fn is_available() -> bool {
    false
}

pub fn recognize(_png: &[u8]) -> Result<String> {
    Err(Error::Unsupported(copyard_core::mark!("Linux has no built-in text recognition")))
}
