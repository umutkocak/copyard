//! Pressing "paste" for the user.

use std::{thread, time::Duration};

use crate::{Result, foreground::Target, hotkey::Key, sys};

/// The system works through key presses a moment after it has taken them.
const PROCESSING: Duration = Duration::from_millis(50);

/// Gives the focus back to `target`, waits until the user has let go of the modifier keys
/// that would get in the way, and presses the paste shortcut.
///
/// Blocks for up to about a second, so call it from a background thread. A global shortcut of
/// Copyard with the same keys would catch the paste. Release it before the call; it can come
/// back as soon as this returns.
pub fn paste_into(target: &Target) -> Result<()> {
    sys::paste::paste_into(&target.inner)?;
    thread::sleep(PROCESSING);
    Ok(())
}

/// Presses one key in `target`, such as Tab to get to the next field after a paste. The user
/// may still hold the modifier keys of a shortcut: the program does not see them meanwhile.
///
/// This belongs on a background thread too.
pub fn press(target: &Target, key: Key) -> Result<()> {
    sys::paste::press(&target.inner, key)
}

/// Whether the system lets Copyard press keys. Only macOS asks for a permission.
pub fn is_allowed() -> bool {
    sys::paste::is_allowed()
}

/// Shows the system's permission request, where there is one.
pub fn request_permission() {
    sys::paste::request_permission();
}

/// Which page of the System Settings has this permission, under "Privacy & Security". Empty on
/// the systems that have none.
pub fn permission_page() -> &'static str {
    copyard_core::lang::text(sys::paste::permission_page())
}
