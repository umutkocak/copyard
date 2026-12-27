//! Typing a text key by key.

use super::foreground::Target;
use crate::{Error, Result};

pub const IS_AVAILABLE: bool = false;

pub fn type_into(_: &Target, _: &str) -> Result<()> {
    Err(Error::Unsupported(copyard_core::mark!("Copyard does not type on macOS yet")))
}
