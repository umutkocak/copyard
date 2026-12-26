//! Writes warnings and errors to a small text file. Never logs the content of clips. With
//! `COPYARD_LOG=debug` in the environment it also writes how long things take.

use std::{
    fs::{self, File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};

use copyard_core::time;
use log::{Level, LevelFilter, Log, Metadata, Record};

/// The log starts over when it is larger than this.
const MAX_BYTES: u64 = 512 * 1024;

struct Logger {
    file: Option<Mutex<File>>,
}

pub fn file(dir: &Path) -> PathBuf {
    dir.join("copyard.log")
}

/// Also shows messages on the console in development builds.
pub fn start(dir: &Path) {
    let path = file(dir);
    if fs::metadata(&path).is_ok_and(|metadata| metadata.len() > MAX_BYTES) {
        let _ = fs::rename(&path, path.with_extension("old.log"));
    }
    let file = OpenOptions::new().create(true).append(true).open(&path).ok().map(Mutex::new);
    if log::set_boxed_logger(Box::new(Logger { file })).is_ok() {
        let more = std::env::var("COPYARD_LOG").is_ok_and(|level| level == "debug");
        log::set_max_level(if more { LevelFilter::Debug } else { LevelFilter::Info });
    }
    std::panic::set_hook(Box::new(|info| {
        if cfg!(debug_assertions) {
            eprintln!("{info}");
        }
        // The message can quote the text of a clip, so only the place is written down.
        match info.location() {
            Some(place) => log::error!("stopped by a mistake at {place}"),
            None => log::error!("stopped by a mistake"),
        }
    }));
}

impl Log for Logger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        let ours = metadata.target().starts_with("copyard");
        metadata.level() <= if ours { Level::Debug } else { Level::Error }
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!("{} {:5} {}: {}\n", time::now(), record.level(), record.target(), record.args());
        if cfg!(debug_assertions) {
            eprint!("{line}");
        }
        if let Some(file) = &self.file
            && let Ok(mut file) = file.lock()
        {
            let _ = file.write_all(line.as_bytes());
        }
    }

    fn flush(&self) {}
}
