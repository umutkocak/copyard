//! Pictures of the screens of an X11 session. Wayland lets no app look at the screen on its own,
//! so there is no picture there yet.

use std::{path::PathBuf, thread, time::Duration};

use copyard_core::SourceApp;
use x11rb::wrapper::ConnectionExt as _;

use super::{
    dirs, session,
    x11::{self, Display},
};
use crate::{
    Error, Result,
    screen::{AppWindow, Screen},
    window::native,
};

/// How long it can take until the screen shows what was behind a window that is gone: the apps there
/// may have to draw themselves again, and a compositor only shows it with the next picture.
const REDRAWING_TIME: Duration = Duration::from_millis(60);

pub fn is_available() -> bool {
    !session::is_wayland() && Display::shared().is_some()
}

pub fn screens() -> Result<Vec<Screen>> {
    if session::is_wayland() {
        return Err(Error::Unsupported(copyard_core::mark!("screenshots with Wayland")));
    }
    let display = Display::shared().ok_or_else(|| x11::failed("there is none"))?;
    let monitors = x11::screen::monitors(display).map_err(x11::failed)?;
    if monitors.is_empty() {
        return Err(Error::System("no screen is switched on".into()));
    }
    let (id, scale) = (display.number as u64, native::scale());
    Ok(monitors.into_iter().map(|monitor| Screen { id, frame: monitor.frame, scale }).collect())
}

/// A picture is large, and whoever else uses the same connection would have to wait for it.
pub fn capture(screen: &Screen) -> Result<Vec<u8>> {
    x11::screen::picture(&Display::open()?, screen.frame)
}

pub fn windows() -> Vec<AppWindow> {
    let Some(display) = Display::shared() else { return Vec::new() };
    let windows = x11::screen::windows(display);
    windows.inspect_err(|error| log::warn!("the windows are not known: {error}")).unwrap_or_default()
}

pub fn app(window: &AppWindow) -> Option<SourceApp> {
    x11::window::app(Display::shared()?, u32::try_from(window.id).ok()?)
}

pub fn pointer() -> Option<(i32, i32)> {
    x11::screen::pointer(Display::shared()?).ok().flatten()
}

pub fn settle() {
    let answered = Display::shared().map(|display| display.conn.sync());
    if let Some(Err(error)) = answered {
        log::debug!("the X server is gone: {error}");
    }
    thread::sleep(REDRAWING_TIME);
}

/// Where GNOME and others put their own.
pub fn folder() -> Result<PathBuf> {
    Ok(dirs::pictures().join("Screenshots"))
}
