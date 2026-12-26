//! The installer of Copyard, which also puts a newer version in the place of this one.
//!
//! Only Windows has one. On macOS and Linux people get a newer version where they got this one.

use std::path::Path;

use crate::Result;

/// Whether this copy was put here by the installer. It then can be replaced by a newer one without
/// the user. A portable copy cannot, because the installer would make a second one elsewhere.
pub fn is_installed() -> bool {
    #[cfg(windows)]
    return crate::sys::setup::is_installed();
    #[cfg(not(windows))]
    false
}

/// Starts the installer in `file` if its SHA-256 is this one. It ends this copy, puts the new one in
/// its place and starts it. Nothing is asked on the way.
#[cfg_attr(not(windows), expect(unused_variables))]
pub fn run(file: &Path, sha256: [u8; 32]) -> Result<()> {
    #[cfg(windows)]
    return crate::sys::setup::run(file, sha256);
    #[cfg(not(windows))]
    Err(crate::Error::System("there is no installer for this system".to_owned()))
}
