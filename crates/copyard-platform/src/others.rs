//! What other programs keep of the clipboard, for taking it over. The clips themselves are
//! read by [`copyard_core::exchange`]; here is only what the system has to be asked for.

use std::path::PathBuf;

use copyard_core::Capture;

use crate::{Result, sys};

/// The clips Windows shows for Win+V, the newest first: at most 25, without files and
/// without large images. Empty when the user has turned that history off.
///
/// Takes a moment, so call it from a background thread. Windows can refuse this to a program
/// without a window in front.
pub fn clipboard_history() -> Result<Vec<Capture>> {
    sys::others::clipboard_history()
}

/// Where Ditto keeps its clips, if it is or was installed here and says so.
pub fn ditto_database() -> Option<PathBuf> {
    sys::others::ditto_database()
}
