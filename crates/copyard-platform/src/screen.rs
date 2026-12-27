//! Pictures of the screens, and the windows that can be seen on them.

use std::path::PathBuf;

use copyard_core::SourceApp;

use crate::{Result, sys, window::Frame};

/// A screen that is switched on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    /// What the system calls it. GPUI uses the same number.
    pub id: u64,
    /// Where it is, in pixels. The main screen starts at zero, the others can be left of it
    /// or above.
    pub frame: Frame,
    /// How many pixels a point has.
    pub scale: f32,
}

/// A window of an app that can be seen on the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppWindow {
    /// What the user sees of it, without the shadow.
    pub frame: Frame,
    /// What the system calls it.
    pub id: isize,
}

impl AppWindow {
    /// The app it belongs to. Takes a few milliseconds.
    pub fn app(&self) -> Option<SourceApp> {
        sys::screen::app(self)
    }
}

/// Whether pictures of the screen can be taken in this session.
pub fn is_available() -> bool {
    sys::screen::is_available()
}

/// All screens.
pub fn screens() -> Result<Vec<Screen>> {
    sys::screen::screens()
}

/// Takes a picture of a screen as it is now, without the pointer: blue, green, red and an
/// opacity of 255 for every pixel, from the top left to the bottom right.
///
/// Can be called on any thread, for several screens at the same time.
pub fn capture(screen: &Screen) -> Result<Vec<u8>> {
    sys::screen::capture(screen)
}

/// The same for any place on the screens. Only Windows needs it, for the glass of the panel.
pub fn capture_area(frame: Frame) -> Result<Vec<u8>> {
    #[cfg(windows)]
    return sys::screen::capture_area(frame);
    #[cfg(not(windows))]
    {
        let _ = frame;
        Err(crate::Error::Unsupported(copyard_core::mark!("screenshots")))
    }
}

/// The windows on all screens from front to back.
pub fn windows() -> Vec<AppWindow> {
    sys::screen::windows()
}

/// Where the pointer is.
pub fn pointer() -> Option<(i32, i32)> {
    sys::screen::pointer()
}

/// Waits until the screen shows what was hidden or shown before the call.
pub fn settle() {
    sys::screen::settle();
}

/// The folder where the system keeps its own screenshots. It may not exist yet.
pub fn folder() -> Result<PathBuf> {
    sys::screen::folder()
}
