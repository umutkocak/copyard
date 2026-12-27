use std::path::PathBuf;

use copyard_core::Capture;

use crate::{Error, Result};

pub fn clipboard_history() -> Result<Vec<Capture>> {
    Err(Error::Unsupported(copyard_core::mark!("only Windows has a clipboard history")))
}

pub fn ditto_database() -> Option<PathBuf> {
    None
}
