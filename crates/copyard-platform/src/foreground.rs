//! The window and app the user is working in.

use copyard_core::SourceApp;

use crate::{sys, window::Native};

/// A window of another app, remembered so the focus can go back to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub(crate) inner: sys::foreground::Target,
}

impl Target {
    /// The window in front right now. `None` when it is one of Copyard's own.
    pub fn current() -> Option<Target> {
        sys::foreground::Target::current().map(|inner| Target { inner })
    }

    /// Where the user was before they came to `window`, which is one of Copyard's own. `None`
    /// when that was another one of them. The system does not tell everything, so the last
    /// place that is `known` helps.
    pub fn behind(window: &Native, known: Option<&Target>) -> Option<Target> {
        let known = known.map(|target| &target.inner);
        sys::foreground::Target::behind(window, known).map(|inner| Target { inner })
    }

    pub fn app(&self) -> Option<SourceApp> {
        self.inner.app()
    }

    /// Brings the window back to the front. Returns whether that worked.
    pub fn activate(&self) -> bool {
        self.inner.activate()
    }
}

/// Keeps in mind which app is in front, for [`step_back`] and for a panel that opens while Copyard is
/// there itself. Call it once on the main thread, when the app starts.
pub fn follow() {
    #[cfg(target_os = "macos")]
    sys::foreground::follow();
}

/// Lets the user go on where they were before they came to a window of Copyard that is closed now.
/// macOS leaves that to the app: Copyard would stay in front, and nobody would have the keyboard.
pub fn step_back() {
    #[cfg(target_os = "macos")]
    sys::foreground::step_back();
}

/// The icon of an app as a square PNG of about 64 pixels.
pub fn app_icon(app: &SourceApp) -> Option<Vec<u8>> {
    sys::foreground::app_icon(app)
}

/// Whether the keyboard has gone to a window that nobody can see, although the user did nothing for
/// it. Programs do that now and then, mostly when they start.
pub fn is_stolen() -> bool {
    sys::foreground::is_stolen()
}

/// Whether a game, a presentation or a full-screen video is in front, so Copyard should
/// not draw anything over it unasked.
pub fn is_full_screen() -> bool {
    sys::foreground::is_full_screen()
}
