//! The clipboard of the session. Wayland compositors open it to clipboard managers through
//! the data control protocols. GNOME does not, but it keeps the X11 clipboard the same.

use std::sync::OnceLock;

use copyard_core::Payload;

use super::{clip, session, wayland, x11};
use crate::{
    Error, Result,
    clipboard::{Event, WatchOptions},
};

const NO_ACCESS: Error =
    Error::Unsupported(copyard_core::mark!("this desktop does not let apps read the clipboard"));

pub enum Watcher {
    Wayland(wayland::Watcher),
    X11(x11::watcher::Watcher),
}

impl Watcher {
    pub fn start(options: WatchOptions, on_event: impl Fn(Event) + Send + 'static) -> Result<Watcher> {
        match route() {
            Route::Wayland => wayland::Watcher::start(options, on_event).map(Watcher::Wayland),
            Route::X11 => x11::watcher::Watcher::start(options, on_event).map(Watcher::X11),
            Route::None => Err(NO_ACCESS),
        }
    }

    pub fn set_options(&self, options: WatchOptions) {
        match self {
            Watcher::Wayland(watcher) => watcher.set_options(options),
            Watcher::X11(watcher) => watcher.set_options(options),
        }
    }
}

pub fn is_allowed() -> bool {
    true
}

/// Everybody can read at the same time here.
pub fn wait_for_readers() {}

pub fn plain_text() -> Result<Option<Vec<Payload>>> {
    Ok(None)
}

pub fn write(payloads: &[Payload]) -> Result<()> {
    let offer = clip::offer(payloads);
    if offer.is_empty() {
        return Ok(());
    }
    match route() {
        Route::Wayland => wayland::write(offer),
        Route::X11 => x11::owner::write(offer),
        Route::None => Err(NO_ACCESS),
    }
}

#[derive(Clone, Copy)]
enum Route {
    Wayland,
    X11,
    None,
}

fn route() -> Route {
    static ROUTE: OnceLock<Route> = OnceLock::new();
    *ROUTE.get_or_init(|| {
        if session::is_wayland() && wayland::has_data_control() {
            Route::Wayland
        } else if session::has_x11() {
            Route::X11
        } else {
            Route::None
        }
    })
}
