//! Starting at login, with a launch agent.
//!
//! The newer `SMAppService` can register the app itself, but it starts it without arguments,
//! and Copyard has to know that it should stay in the background.

use std::{
    env, fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

use objc2_foundation::{NSString, NSURL};
use objc2_service_management::{SMAppService, SMAppServiceStatus};

use super::{APP_ID, dirs, launch_agent};
use crate::{Error, Result};

/// Moving the app leaves an agent behind that starts nothing. Such an agent then starts the
/// program that is running now.
pub fn is_enabled() -> bool {
    let Ok(agent) = fs::read_to_string(path()) else {
        return false;
    };
    if is_switched_off() {
        return false;
    }
    let is_there = |program: String| Path::new(&program).exists();
    launch_agent::program(&agent).is_some_and(is_there) || add().is_ok()
}

pub fn set_enabled(enabled: bool) -> Result<()> {
    let done = if enabled { add() } else { remove() };
    done.map_err(|error| Error::System(error.to_string()))?;
    if enabled && is_switched_off() {
        let help = "it is switched off in System Settings. Switch Copyard on there, under General, \
                    Login Items";
        return Err(Error::System(help.to_owned()));
    }
    Ok(())
}

fn add() -> io::Result<()> {
    let program = env::current_exe()?;
    let program = program.to_str().ok_or(ErrorKind::InvalidFilename)?;
    if launch_agent::is_passing(program) {
        return Err(io::Error::other("move Copyard to the Applications folder first"));
    }
    fs::create_dir_all(dirs::launch_agents())?;
    let agent = launch_agent::plist(APP_ID, program, &["--background"]);
    fs::write(path(), agent)
}

fn remove() -> io::Result<()> {
    match fs::remove_file(path()) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn path() -> PathBuf {
    dirs::launch_agents().join(format!("{APP_ID}.plist"))
}

/// Whether the user has switched the agent off in the System Settings.
fn is_switched_off() -> bool {
    let path = NSString::from_str(&path().to_string_lossy());
    // SAFETY: only asks for the state of a file.
    let status = unsafe { SMAppService::statusForLegacyURL(&NSURL::fileURLWithPath(&path)) };
    status == SMAppServiceStatus::RequiresApproval
}
