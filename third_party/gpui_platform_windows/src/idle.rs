//! Copyard's addition to this crate: the frame thread sleeps while no window can be seen.
//! See `README.md`.

use std::{
    sync::{Condvar, Mutex, PoisonError},
    time::Duration,
};

static SHOWN: Mutex<bool> = Mutex::new(false);
static CHANGED: Condvar = Condvar::new();

/// While nothing is visible, the thread still looks for a lost graphics device this often.
const CHECK: Duration = Duration::from_millis(500);

/// A window became visible: its next frame is due now.
pub(crate) fn wake() {
    *SHOWN.lock().unwrap_or_else(PoisonError::into_inner) = true;
    CHANGED.notify_one();
}

/// Waits until a window becomes visible, or for [`CHECK`]. A window shown shortly before the
/// call ends the wait at once.
pub(crate) fn wait() {
    let shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let (mut shown, _) =
        CHANGED.wait_timeout_while(shown, CHECK, |shown| !*shown).unwrap_or_else(PoisonError::into_inner);
    *shown = false;
}
