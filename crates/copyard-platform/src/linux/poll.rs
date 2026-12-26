//! Waiting for another program, but not forever.

use std::{os::fd::AsRawFd, time::Duration};

/// Waits until there is something to read, the other side has closed, or the time is up.
/// Returns whether reading makes sense now.
pub fn readable(source: &impl AsRawFd, longest: Duration) -> bool {
    let mut source = libc::pollfd { fd: source.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    let longest = longest.as_millis().clamp(1, 60_000) as libc::c_int;
    // SAFETY: `source` is one valid pollfd that lives until the call returns.
    unsafe { libc::poll(&mut source, 1, longest) > 0 }
}
