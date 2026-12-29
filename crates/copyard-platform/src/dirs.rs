//! Where Copyard keeps its files.

use std::path::PathBuf;

use crate::sys;

const VARIABLE: &str = "COPYARD_DATA_DIR";

/// Begins the argument that says the same as `COPYARD_DATA_DIR`. Windows starts programs at login
/// without the variables of a portable copy.
pub(crate) const ARGUMENT: &str = "--data=";

/// Clips and settings. `COPYARD_DATA_DIR` overrides it, for tests and portable use.
///
/// `%LOCALAPPDATA%\Copyard`, `~/Library/Application Support/Copyard` or
/// `$XDG_DATA_HOME/copyard`.
pub fn data() -> PathBuf {
    own_data().unwrap_or_else(sys::dirs::data)
}

/// The folder in `COPYARD_DATA_DIR`. A copy that has one shares nothing with the others.
pub(crate) fn own_data() -> Option<PathBuf> {
    std::env::var_os(VARIABLE).filter(|dir| !dir.is_empty()).map(PathBuf::from)
}

/// Uses the folder that one of the arguments names, here and in every program Copyard starts.
///
/// # Safety
///
/// No other thread may run yet, because this changes the environment.
pub unsafe fn follow(arguments: &[String]) {
    if let Some(folder) = arguments.iter().find_map(|argument| argument.strip_prefix(ARGUMENT)) {
        unsafe { std::env::set_var(VARIABLE, folder) };
    }
}

/// The program itself, for others that have to start it.
pub fn program() -> std::io::Result<PathBuf> {
    // An AppImage runs from a folder that is gone once it ends.
    #[cfg(target_os = "linux")]
    if let Some(image) = std::env::var_os("APPIMAGE").filter(|image| !image.is_empty()) {
        return Ok(PathBuf::from(image));
    }
    let program = std::env::current_exe()?;
    // Next to it is a second one for terminals, which is not the one to start.
    let main = program.with_file_name("copyard.exe");
    Ok(if cfg!(windows) && main.exists() { main } else { program })
}
