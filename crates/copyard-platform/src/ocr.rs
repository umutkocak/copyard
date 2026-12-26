//! Reading the text inside images with the recogniser built into the system.

use crate::{Result, sys};

/// Whether this system can recognise text.
pub fn is_available() -> bool {
    sys::ocr::is_available()
}

/// The text in a PNG image, lines separated by `\n`. Empty when there is none.
///
/// Takes from tens of milliseconds to a second, so call it from a background thread.
pub fn recognize(png: &[u8]) -> Result<String> {
    sys::ocr::recognize(png)
}
