//! One Copyard per user session.

use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};

use crate::{dirs, sys};

/// Keeps other copies of the app out until it is dropped.
pub struct Instance {
    _inner: sys::instance::Instance,
}

impl Instance {
    /// Becomes the one running instance. If there already is one, sends it `message` and
    /// returns `None`. `on_message` is called when a later start sends its message here.
    ///
    /// A copy with a `COPYARD_DATA_DIR` of its own does not count as the same app.
    pub fn acquire(message: &str, on_message: impl Fn(String) + Send + 'static) -> Option<Instance> {
        let id = id(&dirs::data());
        sys::instance::Instance::acquire(&id, message, on_message).map(|inner| Instance { _inner: inner })
    }
}

/// What became of a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sent {
    Delivered,
    NotRunning,
    /// Copyard is running but did not take the message.
    NoAnswer,
}

/// Hands `message` to the running copy, without becoming one.
pub fn send(message: &str) -> Sent {
    sys::instance::send(&id(&dirs::data()), message)
}

/// Calls `on_open` when the user opens the app while it runs. Elsewhere a second copy starts then and
/// sends its message, but macOS only tells the first one. Call it on the main thread once the app
/// runs.
pub fn on_opened_again(on_open: impl Fn() + 'static) {
    #[cfg(target_os = "macos")]
    sys::instance::on_opened_again(on_open);
    #[cfg(not(target_os = "macos"))]
    drop(on_open);
}

/// Waits until no copy is running any more, but not longer than `patience`. Returns whether
/// that is so.
pub fn wait_for_end(patience: Duration) -> bool {
    let id = id(&dirs::data());
    let start = Instant::now();
    while sys::instance::is_running(&id) {
        if start.elapsed() > patience {
            return false;
        }
        thread::sleep(Duration::from_millis(50));
    }
    true
}

/// The name of the lock and of the message channel. Copies with different clips get
/// different names, so a test or portable copy runs next to the installed one.
///
/// The hash (FNV-1a) must never change: an update has to find the old version it replaces.
fn id(data_dir: &Path) -> String {
    let path = data_dir.to_string_lossy();
    let hash = path.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("copyard-{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_is_stable_and_depends_on_the_folder() {
        assert_eq!(id(Path::new("")), "copyard-cbf29ce484222325");
        assert_eq!(id(Path::new("a")), "copyard-af63dc4c8601ec8c");
        assert_ne!(id(Path::new("/home/ada/one")), id(Path::new("/home/ada/two")));
    }
}
