//! Starting at login, with a desktop entry in the autostart folder.

use std::{
    env, fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

use super::{APP_ID, desktop_entry, dirs};
use crate::{Error, Result};

/// Every AppImage has its version in its name, so an update leaves an entry behind that starts
/// nothing. Such an entry then starts the program that is running now.
pub fn is_enabled() -> bool {
    let Ok(entry) = fs::read_to_string(entry_path()) else {
        return false;
    };
    let has = |key: &str, value: &str| desktop_entry::field(&entry, key) == Some(value);
    // Settings apps of desktops switch entries off in one of these ways.
    if has("Hidden", "true") || has("X-GNOME-Autostart-enabled", "false") {
        return false;
    }
    let is_there = |program: String| !program.contains('/') || Path::new(&program).exists();
    desktop_entry::command(&entry).is_some_and(is_there) || add_entry().is_ok()
}

pub fn set_enabled(enabled: bool) -> Result<()> {
    let done = if enabled { add_entry() } else { remove_entry() };
    done.map_err(|error| Error::System(error.to_string()))
}

fn add_entry() -> io::Result<()> {
    let program = program()?;
    let program = program.to_str().ok_or(ErrorKind::InvalidFilename)?;
    let path = entry_path();
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(path, desktop_entry::autostart(program, APP_ID))
}

fn remove_entry() -> io::Result<()> {
    match fs::remove_file(entry_path()) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn entry_path() -> PathBuf {
    dirs::config_home().join("autostart/copyard.desktop")
}

/// An AppImage runs from a folder that is gone after it ends, and names its own file here.
fn program() -> io::Result<PathBuf> {
    let app_image = env::var_os("APPIMAGE").map(PathBuf::from).filter(|path| path.is_file());
    app_image.map_or_else(env::current_exe, Ok)
}
