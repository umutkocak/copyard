//! Talking to an X server: the real one of an X11 session, or XWayland.

pub mod hotkeys;
pub mod keyboard;
pub mod owner;
pub mod paste;
mod reader;
pub mod screen;
pub mod watcher;
pub mod window;

use std::{
    fmt,
    sync::OnceLock,
    time::{Duration, Instant},
};

use x11rb::{
    connection::Connection,
    errors::{ConnectionError, ReplyOrIdError},
    protocol::{
        Event,
        xproto::{
            Atom, ClientMessageEvent, ConnectionExt, CreateWindowAux, EventMask, GetPropertyReply, Window,
            WindowClass,
        },
    },
    rust_connection::RustConnection,
};

use super::poll;
use crate::{Error, Result};

x11rb::atom_manager! {
    /// The names Copyard uses on the server, with their numbers.
    pub Atoms: AtomsCookie {
        ATOM_PAIR,
        CLIPBOARD,
        CLIPBOARD_MANAGER,
        INCR,
        MULTIPLE,
        NULL,
        SAVE_TARGETS,
        TARGETS,
        TIMESTAMP,
        _GTK_FRAME_EXTENTS,
        _KDE_NET_WM_WINDOW_TYPE_OVERRIDE,
        _MOTIF_WM_HINTS,
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST,
        _NET_CLIENT_LIST_STACKING,
        _NET_CURRENT_DESKTOP,
        _NET_FRAME_EXTENTS,
        _NET_SUPPORTING_WM_CHECK,
        _NET_WM_DESKTOP,
        _NET_WM_ICON,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_ABOVE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_SKIP_PAGER,
        _NET_WM_STATE_SKIP_TASKBAR,
        _NET_WM_WINDOW_OPACITY,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DESKTOP,
        _NET_WM_WINDOW_TYPE_NORMAL,
        _NET_WM_WINDOW_TYPE_NOTIFICATION,
        _NET_WM_WINDOW_TYPE_UTILITY,
        _NET_WORKAREA,
        COPYARD_CLAIM,
        COPYARD_DATA,
        COPYARD_WAKE,
    }
}

/// A connection to the X server.
pub struct Display {
    pub conn: RustConnection,
    /// Which screen of the server the root window belongs to. Several monitors are one screen.
    pub number: usize,
    pub root: Window,
    pub atoms: Atoms,
}

impl Display {
    /// Connects to the server named by `DISPLAY`.
    pub fn open() -> Result<Display> {
        let (conn, number) = RustConnection::connect(None).map_err(failed)?;
        let atoms = Atoms::new(&conn).map_err(failed)?.reply().map_err(failed)?;
        let root = conn.setup().roots.get(number).ok_or_else(|| failed("no screen"))?.root;
        Ok(Display { conn, number, root, atoms })
    }

    /// One connection for Copyard's own windows, which are told a lot while they move. What the
    /// server says without being asked would pile up, so it is read and forgotten each time.
    pub fn shared() -> Option<&'static Display> {
        static SHARED: OnceLock<Option<Display>> = OnceLock::new();
        let open = || Display::open().inspect_err(|error| log::error!("{error}")).ok();
        let display = SHARED.get_or_init(open).as_ref()?;
        while let Ok(Some(_)) = display.conn.poll_for_event() {}
        Some(display)
    }

    /// An invisible window. The clipboard needs one on each side.
    pub fn create_window(&self, events: EventMask) -> std::result::Result<Window, ReplyOrIdError> {
        let window = self.conn.generate_id()?;
        self.conn.create_window(
            0,
            window,
            self.root,
            0,
            0,
            1,
            1,
            0,
            WindowClass::INPUT_ONLY,
            x11rb::COPY_FROM_PARENT,
            &CreateWindowAux::new().event_mask(events),
        )?;
        Ok(window)
    }

    /// Reads a property of a window, at most `max_bytes` of it.
    pub fn property(
        &self,
        window: Window,
        name: impl Into<Atom>,
        kind: impl Into<Atom>,
        max_bytes: u32,
    ) -> Option<GetPropertyReply> {
        let cookie = self.conn.get_property(false, window, name, kind, 0, max_bytes.div_ceil(4)).ok()?;
        cookie.reply().ok().filter(|reply| reply.type_ != x11rb::NONE)
    }

    /// The next event, or `None` when there is none until `deadline`.
    pub fn next_event(&self, deadline: Instant) -> std::result::Result<Option<Event>, ConnectionError> {
        loop {
            if let Some(event) = self.conn.poll_for_event()? {
                return Ok(Some(event));
            }
            self.conn.flush()?;
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(None);
            }
            // Another thread that uses the connection may have read our event from the socket
            // already, so look again soon even if nothing more arrives.
            poll::readable(self.conn.stream(), left.min(Duration::from_millis(50)));
        }
    }

    /// Tells the window manager, the task bars and whoever else listens at the root window.
    pub fn announce(&self, event: impl Into<[u8; 32]>) -> std::result::Result<(), ConnectionError> {
        let listeners = EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT;
        self.conn.send_event(false, self.root, listeners, event)?;
        self.conn.flush()
    }

    /// Ends the `wait_for_event` of the thread that owns `window`.
    pub fn wake(&self, window: Window) {
        let message = ClientMessageEvent::new(32, window, self.atoms.COPYARD_WAKE, [0u32; 5]);
        let sent = self.conn.send_event(false, window, EventMask::NO_EVENT, message);
        if let Err(error) = sent.map(drop).and_then(|()| self.conn.flush()) {
            log::debug!("the X server is gone: {error}");
        }
    }
}

/// An error of the X server for the user.
pub fn failed(error: impl fmt::Display) -> Error {
    Error::System(format!("the X server did not answer as expected: {error}"))
}
