//! Pasting into another app.

use super::{
    foreground::Target,
    x11::{self, Display},
};
use crate::{Error, Result, hotkey::Key};

pub fn paste_into(target: &Target) -> Result<()> {
    let Some(window) = target.window else {
        return Err(Error::Unsupported(copyard_core::mark!(
            "Wayland does not let apps press keys. The clip is ready: press Ctrl+V"
        )));
    };
    x11::paste::paste_into(&Display::open()?, window)
}

pub fn press(target: &Target, key: Key) -> Result<()> {
    let Some(window) = target.window else {
        return Err(Error::Unsupported(copyard_core::mark!("Wayland does not let apps press keys")));
    };
    x11::paste::press_alone(&Display::open()?, window, key)
}

/// Linux has no permission for this.
pub fn is_allowed() -> bool {
    true
}

pub fn request_permission() {}

pub fn permission_page() -> &'static str {
    ""
}
