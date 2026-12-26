//! Copyard for terminals on Windows, installed as `copyard.com` next to `copyard.exe`.
//!
//! Terminals do not wait for windowed programs, so the output of `copyard.exe` would mix with
//! the next prompt. For the word `copyard` they find `.com` before `.exe`, and they do wait for
//! this one. It answers the commands itself, without the interface, and hands everything
//! else to `copyard.exe`.

mod phrase;
mod terminal;

/// The part of the interface that the commands need.
mod clip {
    #[allow(dead_code)]
    pub mod when;
}

use std::process::{Command, Stdio, exit};

use copyard_platform::dirs;

fn main() {
    let arguments: Vec<String> =
        std::env::args_os().skip(1).map(|argument| argument.to_string_lossy().into_owned()).collect();
    if let Some(code) = terminal::run(&arguments) {
        exit(code);
    }
    let me = std::env::current_exe();
    let program = dirs::program().ok().filter(|program| me.is_ok_and(|me| me != *program));
    // It may stay, so it must not hold on to what this terminal is connected to.
    let started = program.map(|program| {
        Command::new(program)
            .args(&arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
    });
    if !matches!(started, Some(Ok(_))) {
        eprintln!("copyard.exe could not be started. It has to be in the same folder as this program.");
        exit(terminal::FAILED);
    }
}
