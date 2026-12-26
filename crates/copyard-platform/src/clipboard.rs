//! Watching, reading and writing the clipboard.

use copyard_core::{Capture, Payload};

use crate::{Result, sys};

/// What to read when something is copied. Formats that are off are never requested, so
/// the source app does not have to render them.
#[derive(Clone, Debug, PartialEq)]
pub struct WatchOptions {
    pub paused: bool,
    pub text: bool,
    /// HTML and RTF next to plain text.
    pub formatting: bool,
    pub images: bool,
    pub files: bool,
    /// Bytes; larger data is not read. Zero for no limit.
    pub max_text: u64,
    /// Bytes of uncompressed pixels allowed before an image is skipped. Zero for no limit.
    pub max_pixels: u64,
    /// Skip copies that password managers mark as private.
    pub respect_private: bool,
    /// [`copyard_core::SourceApp::key`] of apps to ignore.
    pub ignored_apps: Vec<String>,
}

impl WatchOptions {
    /// Everything fits into the largest number, so nobody else has to look for the zero.
    fn with_limits(mut self) -> WatchOptions {
        for limit in [&mut self.max_text, &mut self.max_pixels] {
            if *limit == 0 {
                *limit = u64::MAX;
            }
        }
        self
    }
}

#[derive(Clone, Debug)]
pub enum Event {
    Copied(Box<Capture>),
    /// Something was copied that must not be recorded: its source marked it as private, its
    /// app is on the ignore list, or recording is paused. Nothing of it was read.
    Private,
    /// Something was copied and nothing of it was read, because it is above the limits. Not
    /// reported on macOS and Linux yet.
    TooLarge,
}

/// Watches the clipboard until it is dropped.
pub struct Watcher {
    inner: sys::clipboard::Watcher,
}

impl Watcher {
    /// Starts watching on a thread of its own and calls `on_event` from there.
    pub fn start(options: WatchOptions, on_event: impl Fn(Event) + Send + 'static) -> Result<Watcher> {
        let options = options.with_limits();
        sys::clipboard::Watcher::start(options, on_event).map(|inner| Watcher { inner })
    }

    pub fn set_options(&self, options: WatchOptions) {
        self.inner.set_options(options.with_limits());
    }
}

/// Puts a clip on the clipboard with all the given formats at once.
///
/// The watcher does not report this back as a new copy.
pub fn write(payloads: &[Payload]) -> Result<()> {
    sys::clipboard::write(payloads)
}

/// The text on the clipboard without its formatting, to be written back like that. What its
/// source asked of clipboard managers comes along, so it still counts for the others. `None`
/// when there is no text.
///
/// Not available on Linux yet, where it is always `None`.
pub fn plain_text() -> Result<Option<Vec<Payload>>> {
    sys::clipboard::plain_text()
}

/// Whether the system hands over what other programs copy without asking the user each time. Only
/// macOS lets them decide that for each app.
pub fn is_allowed() -> bool {
    sys::clipboard::is_allowed()
}

/// Waits until other programs that read every copy are done with what was written, a quarter
/// of a second at most. Whoever is told to paste while they read finds the clipboard in use,
/// and pastes nothing.
pub fn wait_for_readers() {
    sys::clipboard::wait_for_readers();
}
