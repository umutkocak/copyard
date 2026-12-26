//! An X server has an input shape for every window, which is not the one that can be seen.

use std::cell::Cell;

use raw_window_handle::RawWindowHandle;
use x11rb::{connection::Connection, protocol::shape::SK};

use super::Pane;
use crate::{
    linux::x11::Display,
    window::{native::id, shape},
};

pub fn knows(window: &RawWindowHandle) -> bool {
    id(window).is_some()
}

pub struct Touch {
    display: &'static Display,
    window: u32,
    failed: Cell<bool>,
}

impl Touch {
    pub fn new(handle: RawWindowHandle) -> Option<Touch> {
        Some(Touch { display: Display::shared()?, window: id(&handle)?, failed: Cell::new(false) })
    }

    pub fn set(&self, panes: &[Pane]) {
        let conn = &self.display.conn;
        let set = shape::set(conn, self.window, SK::INPUT, Some(panes)).and_then(|()| conn.flush());
        if let Err(error) = set
            && !self.failed.replace(true)
        {
            log::warn!("clicks cannot go through a window: {error}");
        }
    }
}

pub fn take_second_click(_: (i32, i32)) {}
