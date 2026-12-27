//! Not there yet on Linux.

use crate::{
    Error, Result,
    drag::{Goods, Label, Landing},
};

pub fn is_available() -> bool {
    false
}

pub fn carry(_goods: Goods, _label: &Label) -> Result<Landing> {
    Err(Error::Unsupported(copyard_core::mark!("clips cannot be dragged out on Linux yet")))
}
