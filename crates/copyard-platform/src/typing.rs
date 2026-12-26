//! Typing a text key by key, for places that refuse a paste.

use crate::{Result, foreground::Target, sys};

/// Whether Copyard can do that on this system.
pub const IS_AVAILABLE: bool = sys::typing::IS_AVAILABLE;

/// Types `text` into `target`. The clipboard stays as it is. A line break becomes Shift+Enter,
/// and those at the end are left out, so nothing is sent or run by itself.
///
/// Stops when the user presses Esc or goes to another window. Blocks until everything is
/// typed: about half a second for 1,000 characters, and ten seconds where the window shows
/// another computer.
pub fn type_into(target: &Target, text: &str) -> Result<()> {
    sys::typing::type_into(&target.inner, text)
}
