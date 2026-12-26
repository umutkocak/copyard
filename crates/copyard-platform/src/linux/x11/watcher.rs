//! Watching the clipboard of an X server. The XFixes extension reports each new owner.

use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use x11rb::{
    connection::Connection,
    errors::ConnectionError,
    protocol::{
        Event as XEvent,
        xfixes::{ConnectionExt as _, SelectionEventMask, SelectionNotifyEvent as OwnerChange},
        xproto::{EventMask, Window},
    },
};

use super::{Display, failed, owner, reader::Reader, window};
use crate::{
    Result,
    clipboard::{Event, WatchOptions},
    linux::unix::capture::{self, Source},
};

pub struct Watcher {
    shared: Arc<Shared>,
}

struct Shared {
    display: Display,
    /// Receives the events of the extension, and the messages that wake the thread.
    window: Window,
    options: Mutex<WatchOptions>,
    stopping: AtomicBool,
}

impl Watcher {
    pub fn start(options: WatchOptions, on_event: impl Fn(Event) + Send + 'static) -> Result<Watcher> {
        let display = Display::open()?;
        display.conn.xfixes_query_version(5, 0).map_err(failed)?.reply().map_err(failed)?;
        let window = display.create_window(EventMask::NO_EVENT).map_err(failed)?;
        display
            .conn
            .xfixes_select_selection_input(
                window,
                display.atoms.CLIPBOARD,
                SelectionEventMask::SET_SELECTION_OWNER,
            )
            .map_err(failed)?
            .check()
            .map_err(failed)?;

        let shared = Arc::new(Shared {
            display,
            window,
            options: Mutex::new(options),
            stopping: AtomicBool::new(false),
        });
        let watched = shared.clone();
        thread::Builder::new()
            .name("copyard-clipboard".to_owned())
            .spawn(move || {
                if let Err(error) = watched.run(&on_event) {
                    log::error!("the clipboard is no longer watched: {error}");
                }
            })
            .map_err(failed)?;
        Ok(Watcher { shared })
    }

    pub fn set_options(&self, options: WatchOptions) {
        *self.shared.options.lock().unwrap_or_else(PoisonError::into_inner) = options;
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.shared.stopping.store(true, Ordering::Release);
        self.shared.display.wake(self.shared.window);
    }
}

impl Shared {
    fn run(&self, on_event: &impl Fn(Event)) -> std::result::Result<(), ConnectionError> {
        let mut next = None;
        while !self.stopping.load(Ordering::Acquire) {
            let change = match next.take() {
                Some(change) => change,
                None => match self.display.conn.wait_for_event()? {
                    XEvent::XfixesSelectionNotify(change) => change,
                    _ => continue,
                },
            };
            next = self.read(change, on_event);
        }
        Ok(())
    }

    /// Reads one copy. Returns the next one when it came before this one was read.
    fn read(&self, change: OwnerChange, on_event: &impl Fn(Event)) -> Option<OwnerChange> {
        if change.owner == x11rb::NONE || change.owner == owner::window() {
            return None;
        }
        let options = self.options.lock().unwrap_or_else(PoisonError::into_inner).clone();
        // Before anything else: the user may switch to another window while the data arrives.
        let app = window::active(&self.display).and_then(|window| window::app(&self.display, window));
        let mut reader = Reader::new(&self.display, change);
        let source = Source { offer: reader.offer(), app };
        let event = capture::read(source, &options, &mut |name, max| reader.fetch(name, max));
        // What was read may be half of one copy and half of the next.
        if reader.newer.is_none() {
            event.into_iter().for_each(on_event);
        }
        reader.newer
    }
}
