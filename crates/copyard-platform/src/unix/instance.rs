//! One running copy, held by a lock file. Later starts reach it through a Unix socket.

use std::{
    env,
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Read, Write},
    os::unix::{
        fs::OpenOptionsExt,
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use crate::instance::Sent;

/// Longer messages are cut off. The longest ones hold a text for the history.
const MAX_MESSAGE: u64 = 32 << 20;
const READ_TIMEOUT: Duration = Duration::from_secs(1);
/// How long a later start tries to reach the first one, which may still be starting.
const SEND_TIMEOUT: Duration = Duration::from_secs(1);
/// Longer paths do not fit into the address of a socket on macOS. Linux has room for four more.
const MAX_ADDRESS: usize = 103;

/// Hands a message to the copy that holds the lock.
pub fn send(dir: &Path, id: &str, message: &str) -> Sent {
    match lock(dir, id) {
        // The lock is let go of at once.
        Ok(Some(_)) => Sent::NotRunning,
        _ if send_to_socket(&socket(dir, id), message) => Sent::Delivered,
        _ => Sent::NoAnswer,
    }
}

pub fn is_running(dir: &Path, id: &str) -> bool {
    matches!(lock(dir, id), Ok(None))
}

pub struct Instance {
    listener: Option<Listener>,
    /// The system releases the lock when this closes, also after a crash.
    _lock: Option<File>,
}

impl Instance {
    /// `dir` holds the lock file and the socket and has to belong to the user alone. When it
    /// cannot be used, this copy runs without the guard: two copies are better than none.
    pub fn acquire(
        dir: &Path,
        id: &str,
        message: &str,
        on_message: impl Fn(String) + Send + 'static,
    ) -> Option<Instance> {
        let socket = socket(dir, id);
        let lock = match lock(dir, id) {
            Ok(Some(lock)) => lock,
            Ok(None) => {
                send_to_socket(&socket, message);
                return None;
            }
            Err(error) => {
                log::warn!("running without the single instance lock: {error}");
                return Some(Instance { listener: None, _lock: None });
            }
        };
        let listener = Listener::start(socket, on_message)
            .inspect_err(|error| log::warn!("later starts cannot reach this copy: {error}"))
            .ok();
        Some(Instance { listener, _lock: Some(lock) })
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // The socket goes first: whoever gets the lock next makes a new one.
        if let Some(listener) = self.listener.take() {
            listener.stop();
        }
    }
}

/// The place of the socket. The name says which lock it belongs to, so it may be elsewhere.
fn socket(dir: &Path, id: &str) -> PathBuf {
    let name = format!("{id}.sock");
    let socket = dir.join(&name);
    if socket.as_os_str().len() <= MAX_ADDRESS { socket } else { env::temp_dir().join(name) }
}

/// `None` when another copy holds the lock.
fn lock(dir: &Path, id: &str) -> io::Result<Option<File>> {
    fs::create_dir_all(dir)?;
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(dir.join(format!("{id}.lock")))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error),
    }
}

fn send_to_socket(socket: &Path, message: &str) -> bool {
    let deadline = Instant::now() + SEND_TIMEOUT;
    loop {
        let sent = UnixStream::connect(socket).and_then(|mut stream| stream.write_all(message.as_bytes()));
        match sent {
            Ok(()) => return true,
            Err(_) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            Err(error) => {
                log::warn!("the running copy does not answer: {error}");
                return false;
            }
        }
    }
}

struct Listener {
    socket: PathBuf,
    stopping: Arc<AtomicBool>,
}

impl Listener {
    fn start(socket: PathBuf, on_message: impl Fn(String) + Send + 'static) -> io::Result<Listener> {
        // The lock is ours, so a socket that is still there was left by a crash.
        match fs::remove_file(&socket) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let listener = UnixListener::bind(&socket)?;
        let stopping = Arc::new(AtomicBool::new(false));
        let stop = stopping.clone();
        thread::Builder::new()
            .name("copyard-instance".to_owned())
            .spawn(move || listen(&listener, &stop, on_message))?;
        Ok(Listener { socket, stopping })
    }

    fn stop(self) {
        self.stopping.store(true, Ordering::Release);
        // Wakes the thread, which then sees that it should end.
        let _ = UnixStream::connect(&self.socket);
        let _ = fs::remove_file(&self.socket);
    }
}

fn listen(listener: &UnixListener, stopping: &AtomicBool, on_message: impl Fn(String)) {
    for stream in listener.incoming() {
        if stopping.load(Ordering::Acquire) {
            return;
        }
        match stream {
            Ok(stream) => match read(stream) {
                Ok(message) => on_message(message),
                Err(error) => log::debug!("a later start sent no message: {error}"),
            },
            Err(error) => {
                log::warn!("a later start could not connect: {error}");
                // Out of file handles, most likely. Do not spin until some are free.
                thread::sleep(READ_TIMEOUT);
            }
        }
    }
}

fn read(stream: UnixStream) -> io::Result<String> {
    // On macOS this fails when the sender is gone already. Then there is nothing to wait for.
    let _ = stream.set_read_timeout(Some(READ_TIMEOUT));
    let mut bytes = Vec::new();
    stream.take(MAX_MESSAGE).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    /// A folder of its own for each test, removed again at the end.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let path = env::temp_dir().join(format!("copyard-{name}-{}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Folder(path)
        }

        fn acquire(&self, message: &str) -> (Option<Instance>, mpsc::Receiver<String>) {
            acquire(&self.0, "test", message)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn acquire(dir: &Path, id: &str, message: &str) -> (Option<Instance>, mpsc::Receiver<String>) {
        let (sender, received) = mpsc::channel();
        let instance = Instance::acquire(dir, id, message, move |message| {
            let _ = sender.send(message);
        });
        (instance, received)
    }

    #[test]
    fn a_later_start_sends_its_message_and_steps_back() {
        let folder = Folder::new("later");
        let (first, received) = folder.acquire("ignored");
        assert!(first.is_some());
        for message in ["open", "Aç: ğüşıöç", ""] {
            assert!(folder.acquire(message).0.is_none());
            assert_eq!(received.recv_timeout(SEND_TIMEOUT).unwrap(), message);
        }
    }

    #[test]
    fn a_message_only_reaches_a_running_copy() {
        let folder = Folder::new("send");
        assert_eq!(send(&folder.0, "test", "copy 1"), Sent::NotRunning);
        assert!(!is_running(&folder.0, "test"));
        let (first, received) = folder.acquire("");
        assert!(is_running(&folder.0, "test"));
        let long = "ğ".repeat(1 << 20);
        for message in ["copy 1", &long] {
            assert_eq!(send(&folder.0, "test", message), Sent::Delivered);
            assert!(received.recv_timeout(SEND_TIMEOUT).unwrap() == message);
        }
        drop(first);
        assert_eq!(send(&folder.0, "test", "copy 1"), Sent::NotRunning);
    }

    #[test]
    fn the_next_start_takes_over_after_the_first_ended() {
        let folder = Folder::new("next");
        drop(folder.acquire(""));
        let (second, received) = folder.acquire("");
        assert!(second.is_some());
        assert!(folder.acquire("hello").0.is_none());
        assert_eq!(received.recv_timeout(SEND_TIMEOUT).unwrap(), "hello");
    }

    #[test]
    fn a_socket_left_by_a_crash_does_not_matter() {
        let folder = Folder::new("crash");
        fs::write(folder.0.join("test.sock"), "").unwrap();
        let (_first, received) = folder.acquire("");
        assert!(folder.acquire("hello").0.is_none());
        assert_eq!(received.recv_timeout(SEND_TIMEOUT).unwrap(), "hello");
    }

    #[test]
    fn a_long_path_does_not_matter() {
        let folder = Folder::new("long");
        let dir = folder.0.join("ğ".repeat(60));
        let id = format!("copyard-test-{}", std::process::id());
        let (_first, received) = acquire(&dir, &id, "");
        assert!(acquire(&dir, &id, "hello").0.is_none());
        assert_eq!(received.recv_timeout(SEND_TIMEOUT).unwrap(), "hello");
    }

    #[test]
    fn runs_without_the_guard_when_the_folder_is_unusable() {
        let folder = Folder::new("file");
        let file = folder.0.join("file");
        fs::write(&file, "").unwrap();
        assert!(Instance::acquire(&file, "test", "", |_| {}).is_some());
    }
}
