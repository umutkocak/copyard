//! Getting a file from the internet, which Copyard only does when the user asks for it.
//!
//! The `curl` of the system does the work. Windows and macOS bring it along, and most Linux
//! systems have it. So Copyard has no code of its own for connections and certificates.

use std::{
    fs,
    io::{self, Read},
    path::Path,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::Duration,
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("this system has no curl")]
    NoCurl,
    #[error("there is no connection: {0}")]
    NoConnection(String),
    #[error("the file is not at its address: {0}")]
    NotThere(String),
    #[error("the file is larger than it should be")]
    TooLarge,
    #[error("the download broke off: {0}")]
    BrokeOff(String),
    #[error("stopped")]
    Stopped,
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// How often `progress` hears how far it is.
const PAUSE: Duration = Duration::from_millis(80);

/// Saves what is at `address` in `file` and replaces what was there. `progress` gets the number
/// of bytes so far. Anything larger than `most` bytes is refused.
pub fn fetch(
    address: &str,
    file: &Path,
    most: u64,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<(), Error> {
    fetch_by("=https", address, file, most, stop, progress)
}

fn fetch_by(
    protocol: &str,
    address: &str,
    file: &Path,
    most: u64,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(u64),
) -> Result<(), Error> {
    if let Err(error) = fs::remove_file(file)
        && error.kind() != io::ErrorKind::NotFound
    {
        return Err(error.into());
    }
    let mut curl = curl()?;
    curl.args(["--silent", "--show-error", "--fail", "--location"])
        .args(["--proto", protocol, "--proto-redir", protocol])
        .args(["--connect-timeout", "20", "--speed-time", "30", "--speed-limit", "500"])
        .args(["--max-filesize", &most.to_string(), "--url", address, "--output"])
        .arg(file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut running = curl.spawn().map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => Error::NoCurl,
        _ => error.into(),
    })?;
    let status = loop {
        if let Some(status) = running.try_wait()? {
            break status;
        }
        let bytes = fs::metadata(file).map_or(0, |file| file.len());
        let stopped = stop.load(Ordering::Relaxed);
        if stopped || bytes > most {
            let _ = running.kill();
            running.wait()?;
            return Err(if stopped { Error::Stopped } else { Error::TooLarge });
        }
        progress(bytes);
        thread::sleep(PAUSE);
    };
    if status.success() {
        return Ok(());
    }
    let mut said = String::new();
    if let Some(errors) = &mut running.stderr {
        let _ = errors.read_to_string(&mut said);
    }
    let said = said.trim().to_owned();
    // The numbers are in the manual of curl.
    Err(match status.code() {
        Some(6 | 7 | 28) => Error::NoConnection(said),
        Some(22) => Error::NotThere(said),
        Some(63) => Error::TooLarge,
        _ => Error::BrokeOff(said),
    })
}

#[cfg(windows)]
fn curl() -> io::Result<Command> {
    use std::{
        ffi::OsString,
        os::windows::{ffi::OsStringExt, process::CommandExt},
        path::PathBuf,
    };

    use windows::Win32::System::{SystemInformation::GetSystemDirectoryW, Threading::CREATE_NO_WINDOW};

    let mut folder = [0; 260];
    let length = unsafe { GetSystemDirectoryW(Some(&mut folder)) } as usize;
    let folder = folder.get(..length).filter(|folder| !folder.is_empty());
    let folder = PathBuf::from(OsString::from_wide(folder.ok_or_else(io::Error::last_os_error)?));
    // By its name alone, a curl.exe next to Copyard would be started.
    let mut curl = Command::new(folder.join("curl.exe"));
    curl.creation_flags(CREATE_NO_WINDOW.0);
    Ok(curl)
}

#[cfg(target_os = "macos")]
fn curl() -> io::Result<Command> {
    Ok(Command::new("/usr/bin/curl"))
}

#[cfg(target_os = "linux")]
fn curl() -> io::Result<Command> {
    Ok(Command::new("curl"))
}

#[cfg(test)]
mod tests {
    use std::{
        env,
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        path::PathBuf,
        process,
        sync::{Mutex, MutexGuard, PoisonError},
        time::Instant,
    };

    use super::*;

    /// These tests take turns. On Windows, a curl that one of them starts also gets the connections
    /// that others have open at that moment, and it cuts them off when it is stopped.
    fn my_turn() -> MutexGuard<'static, ()> {
        static TURN: Mutex<()> = Mutex::new(());
        TURN.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A computer that gives everyone the same answer. The body comes in portions.
    fn server(answer: &'static str, portions: usize, portion: &'static [u8], pause: Duration) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/file", listener.local_addr().unwrap());
        thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                let mut request = BufReader::new(stream.try_clone().unwrap()).lines();
                while request.next().is_some_and(|line| line.is_ok_and(|line| !line.is_empty())) {}
                let _ = write!(stream, "HTTP/1.1 {answer}\r\nConnection: close\r\n\r\n");
                for _ in 0..portions {
                    if stream.write_all(portion).is_err() {
                        break;
                    }
                    thread::sleep(pause);
                }
            }
        });
        address
    }

    fn file(name: &str) -> PathBuf {
        env::temp_dir().join(format!("copyard-download-{}-{name}", process::id()))
    }

    fn fetch(address: &str, name: &str, most: u64, stop: &AtomicBool) -> (Result<(), Error>, Vec<u8>) {
        let file = file(name);
        let result = fetch_by("=http", address, &file, most, stop, &mut |_| ());
        let bytes = fs::read(&file).unwrap_or_default();
        let _ = fs::remove_file(&file);
        (result, bytes)
    }

    #[test]
    fn a_file_arrives_and_replaces_the_one_before() {
        let _turn = my_turn();
        let address = server("200 OK", 3, b"abc", Duration::from_millis(120));
        let file = file("whole");
        fs::write(&file, "what was there is longer").unwrap();
        let mut seen = Vec::new();
        fetch_by("=http", &address, &file, 9, &AtomicBool::new(false), &mut |bytes| seen.push(bytes))
            .unwrap();
        assert_eq!(fs::read(&file).unwrap(), b"abcabcabc");
        assert!(seen.is_sorted() && seen.iter().all(|bytes| *bytes <= 9), "{seen:?}");
        fs::remove_file(file).unwrap();
    }

    #[test]
    fn it_is_told_why_nothing_arrived() {
        let _turn = my_turn();
        let go_on = AtomicBool::new(false);
        let gone = server("404 Not Found", 1, b"no such file", Duration::ZERO);
        assert!(matches!(fetch(&gone, "gone", 99, &go_on).0, Err(Error::NotThere(_))));
        // Nobody listens at a port that was just given back.
        let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        let result = fetch(&format!("http://{free}/file"), "nobody", 99, &go_on).0;
        assert!(matches!(result, Err(Error::NoConnection(_))), "{result:?}");
        let endless = server("200 OK", 10_000, &[7; 1_000], Duration::from_millis(1));
        assert!(matches!(fetch(&endless, "endless", 50_000, &go_on).0, Err(Error::TooLarge)));
    }

    #[test]
    fn only_safe_connections_count() {
        let _turn = my_turn();
        let address = server("200 OK", 1, b"abc", Duration::ZERO);
        let file = file("open");
        let result = super::fetch(&address, &file, 9, &AtomicBool::new(false), &mut |_| ());
        assert!(matches!(result, Err(Error::BrokeOff(_))), "{result:?}");
        assert!(!file.exists());
    }

    #[test]
    fn a_download_stops_at_once() {
        let _turn = my_turn();
        let address = server("200 OK", 100, b"abc", Duration::from_millis(100));
        let (stop, start) = (AtomicBool::new(false), Instant::now());
        thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(Duration::from_millis(300));
                stop.store(true, Ordering::Relaxed);
            });
            assert!(matches!(fetch(&address, "stopped", 9_000, &stop).0, Err(Error::Stopped)));
        });
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
