//! Starting with the user's session.

use crate::{Result, sys};

/// Whether Copyard starts at login. The program can be moved in the meantime, so this also lets
/// an entry that starts nothing any more start this copy.
pub fn is_enabled() -> bool {
    sys::autostart::is_enabled()
}

/// Starts the current executable with `--background` at login, or stops doing so.
pub fn set_enabled(enabled: bool) -> Result<()> {
    sys::autostart::set_enabled(enabled)
}
