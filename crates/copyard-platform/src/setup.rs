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
///
/// `unseen` shows nothing at all, and the new one starts without a word.
#[cfg_attr(not(windows), expect(unused_variables))]
pub fn run(file: &Path, sha256: [u8; 32], unseen: bool) -> Result<()> {
    #[cfg(windows)]
    return crate::sys::setup::run(file, sha256, unseen);
    #[cfg(not(windows))]
    Err(crate::Error::System("there is no installer for this system".to_owned()))
}

/// Whether the user said in the installer that updates shall come by themselves. That is told only once,
/// because from then on the settings know it.
pub fn take_wish_for_updates() -> bool {
    #[cfg(windows)]
    return crate::sys::setup::take_wish_for_updates();
    #[cfg(not(windows))]
    false
}
