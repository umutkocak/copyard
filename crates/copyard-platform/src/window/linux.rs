//! Windows of an X server. Copyard's windows live there in Wayland sessions too, through XWayland:
//! Wayland itself lets no app place its windows, raise them or bring them back.

use std::{
    sync::atomic::{AtomicU32, Ordering},
    thread,
    time::{Duration, Instant},
};

use raw_window_handle::RawWindowHandle;
use x11rb::{
    connection::Connection,
    errors::ReplyError,
    properties::{WmSizeHints, WmSizeHintsSpecification},
    protocol::{
        shape::SK,
        xproto::{
            AtomEnum, ChangeWindowAttributesAux, ClientMessageEvent, ConfigureWindowAux, ConnectionExt as _,
            Gravity, InputFocus, MapState, PropMode, StackMode, UNMAP_NOTIFY_EVENT, UnmapNotifyEvent, Window,
        },
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

use super::{Frame, Pane, Screen, shape};
use crate::{
    Error,
    linux::{
        session,
        x11::{Display, screen, window::request_activation},
    },
};

/// How long a window manager may take to put a window on the screen.
const SHOWING_TIME: Duration = Duration::from_millis(100);

/// Physical pixels per logical pixel. An X server has no such number, so this is the one the
/// interface library works with.
static SCALE: AtomicU32 = AtomicU32::new(1_f32.to_bits());
/// The window that had the keyboard before a cover took it.
static BELOW: AtomicU32 = AtomicU32::new(x11rb::NONE);

#[derive(Clone, Copy)]
pub struct Handle(Window);

impl Handle {
    pub fn new(handle: RawWindowHandle, scale: f32) -> Option<Handle> {
        let window = id(&handle)?;
        Display::shared()?;
        SCALE.store(scale.to_bits(), Ordering::Relaxed);
        Some(Handle(window))
    }

    /// GPUI makes popups that no window manager knows. Such a window keeps the keyboard when the
    /// user clicks on another one, and in a Wayland session it never gets any keys. So this is
    /// made an ordinary window without a frame.
    pub fn make_panel(self) {
        self.tell(|display| {
            let Display { conn, atoms, .. } = display;
            self.put_away(conn)?;
            self.set_managed(conn, true)?;
            // Frameless panels of Qt name themselves like this, so window managers expect it.
            self.set_kinds(
                display,
                &[
                    atoms._KDE_NET_WM_WINDOW_TYPE_OVERRIDE,
                    atoms._NET_WM_WINDOW_TYPE_UTILITY,
                    atoms._NET_WM_WINDOW_TYPE_NORMAL,
                ],
            )?;
            // The first number says that the third one counts, and that one says: no frame.
            let hints = [2, 0, 0, 0, 0];
            let name = atoms._MOTIF_WM_HINTS;
            conn.change_property32(PropMode::REPLACE, self.0, name, name, &hints)?;
            Ok(())
        });
    }

    /// Here it is right that no window manager knows the window: nobody can give it the keyboard.
    pub fn make_passive(self) {
        self.tell(|display| {
            self.put_away(&display.conn)?;
            self.set_managed(&display.conn, false)?;
            self.set_kinds(display, &[display.atoms._NET_WM_WINDOW_TYPE_NOTIFICATION])
        });
    }

    pub fn make_card(self) {
        self.make_passive();
    }

    /// A window manager would keep it away from the panels of the desktop, and some let every
    /// window grow slowly.
    pub fn make_cover(self) {
        self.make_passive();
        BELOW.store(x11rb::NONE, Ordering::Relaxed);
    }

    pub fn give_back_keyboard(self) {
        self.tell(|display| {
            // Whoever took it away meanwhile keeps it.
            if display.conn.get_input_focus()?.reply()?.focus == self.0 {
                let below = BELOW.swap(x11rb::NONE, Ordering::Relaxed);
                if below != x11rb::NONE {
                    display.conn.set_input_focus(InputFocus::PARENT, below, x11rb::CURRENT_TIME)?;
                }
            }
            Ok(())
        });
    }

    /// GPUI shows every window as soon as it exists, also when it was told not to.
    fn put_away(self, conn: &RustConnection) -> Result<(), ReplyError> {
        conn.unmap_window(self.0)?;
        Ok(())
    }

    /// Whether the window manager looks after the window.
    fn set_managed(self, conn: &RustConnection, on: bool) -> Result<(), ReplyError> {
        let change = ChangeWindowAttributesAux::new().override_redirect(u32::from(!on));
        conn.change_window_attributes(self.0, &change)?;
        Ok(())
    }

    fn set_kinds(self, display: &Display, kinds: &[u32]) -> Result<(), ReplyError> {
        let name = display.atoms._NET_WM_WINDOW_TYPE;
        display.conn.change_property32(PropMode::REPLACE, self.0, name, AtomEnum::ATOM, kinds)?;
        Ok(())
    }

    /// Only seen where a compositor runs.
    pub fn set_opacity(self, opacity: f32) {
        self.tell(|display| {
            let name = display.atoms._NET_WM_WINDOW_OPACITY;
            if opacity >= 1. {
                display.conn.delete_property(self.0, name)?;
                return Ok(());
            }
            let opacity = (f64::from(opacity.max(0.)) * f64::from(u32::MAX)).round() as u32;
            display.conn.change_property32(
                PropMode::REPLACE,
                self.0,
                name,
                AtomEnum::CARDINAL,
                &[opacity],
            )?;
            Ok(())
        });
    }

    pub fn hide_in_captures(self, _: bool) {}

    pub fn cut_out(self, panes: Option<&[Pane]>) {
        self.tell(|display| Ok(shape::set(&display.conn, self.0, SK::BOUNDING, panes)?));
    }

    pub fn place(self, frame: Frame) {
        self.tell(|display| {
            let conn = &display.conn;
            let place = ConfigureWindowAux::new()
                .x(frame.x)
                .y(frame.y)
                .width(frame.width.max(1) as u32)
                .height(frame.height.max(1) as u32);
            let attributes = conn.get_window_attributes(self.0)?.reply()?;
            if attributes.override_redirect || attributes.map_state != MapState::UNMAPPED {
                conn.configure_window(self.0, &place)?;
                return Ok(());
            }
            // The place of a hidden window is nobody else's business, but the window manager would
            // be asked, and answer some time later.
            self.set_managed(conn, false)?;
            conn.configure_window(self.0, &place)?;
            self.set_managed(conn, true)
        });
    }

    pub fn frame(self) -> Frame {
        let frame = self.ask(|display| {
            let size = display.conn.get_geometry(self.0)?.reply()?;
            let corner = display.conn.translate_coordinates(self.0, display.root, 0, 0)?.reply()?;
            Ok(Frame {
                x: corner.dst_x.into(),
                y: corner.dst_y.into(),
                width: size.width.into(),
                height: size.height.into(),
            })
        });
        frame.unwrap_or_default()
    }

    /// An X server keeps no picture of a hidden window. GPUI draws one as soon as it is shown, and
    /// until then what lies behind the window shines through.
    pub fn draw(self) {}

    pub fn show(self, focus: bool) {
        self.tell(|display| {
            let conn = &display.conn;
            let attributes = conn.get_window_attributes(self.0)?.reply()?;
            let is_managed = !attributes.override_redirect;
            if is_managed && attributes.map_state == MapState::UNMAPPED {
                self.introduce(display)?;
            }
            conn.configure_window(self.0, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE))?;
            conn.map_window(self.0)?;
            match (focus, is_managed) {
                (false, _) => Ok(()),
                (true, true) => self.take_keyboard(display),
                (true, false) => self.take_keyboard_alone(conn),
            }
        });
    }

    /// Window managers forget this whenever a window disappears.
    fn introduce(self, display: &Display) -> Result<(), ReplyError> {
        let Display { conn, atoms, .. } = display;
        let states =
            [atoms._NET_WM_STATE_ABOVE, atoms._NET_WM_STATE_SKIP_TASKBAR, atoms._NET_WM_STATE_SKIP_PAGER];
        let name = atoms._NET_WM_STATE;
        conn.change_property32(PropMode::REPLACE, self.0, name, AtomEnum::ATOM, &states)?;
        // Without this they would look for a good place themselves.
        let Frame { x, y, width, height } = self.frame();
        let mut hints = WmSizeHints::get_normal_hints(conn, self.0)?.reply()?.unwrap_or_default();
        hints.position = Some((WmSizeHintsSpecification::UserSpecified, x, y));
        hints.size = Some((WmSizeHintsSpecification::UserSpecified, width, height));
        hints.win_gravity = Some(Gravity::STATIC);
        hints.set_normal_hints(conn, self.0)?;
        Ok(())
    }

    fn take_keyboard(self, display: &Display) -> Result<(), ReplyError> {
        let Display { conn, root, atoms, .. } = display;
        let deadline = Instant::now() + SHOWING_TIME;
        while !self.is_visible() && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(1));
        }
        if display.property(*root, atoms._NET_SUPPORTING_WM_CHECK, AtomEnum::WINDOW, 4).is_none() {
            conn.set_input_focus(InputFocus::PARENT, self.0, x11rb::CURRENT_TIME)?;
            return Ok(());
        }
        Ok(request_activation(display, self.0)?)
    }

    /// Nobody else can give the keyboard to a window that no window manager knows.
    fn take_keyboard_alone(self, conn: &RustConnection) -> Result<(), ReplyError> {
        let before = conn.get_input_focus()?.reply()?.focus;
        // With several covers it goes from one to the next.
        if before != self.0 && BELOW.load(Ordering::Relaxed) == x11rb::NONE {
            BELOW.store(before, Ordering::Relaxed);
        }
        conn.set_input_focus(InputFocus::PARENT, self.0, x11rb::CURRENT_TIME)?;
        Ok(())
    }

    pub fn hide(self) {
        self.tell(|display| {
            display.conn.unmap_window(self.0)?;
            // Tells window managers that the window went away on purpose.
            let gone = UnmapNotifyEvent {
                response_type: UNMAP_NOTIFY_EVENT,
                sequence: 0,
                event: display.root,
                window: self.0,
                from_configure: false,
            };
            Ok(display.announce(gone)?)
        });
    }

    /// Nothing can be dragged out here yet.
    pub fn let_go_of_mouse(self) {}

    pub fn is_visible(self) -> bool {
        let state = self.ask(|display| Ok(display.conn.get_window_attributes(self.0)?.reply()?.map_state));
        state.is_some_and(|state| state != MapState::UNMAPPED)
    }

    /// Whoever gets the keys for a moment does not get the focus.
    pub fn is_interrupted(self) -> bool {
        self.ask(|display| Ok(display.conn.get_input_focus()?.reply()?.focus)) == Some(self.0)
    }

    /// A managed window says so each time it is shown, and one that no window manager knows lies
    /// above all others anyway.
    pub fn set_always_on_top(self, on: bool) {
        self.tell(|display| {
            let atoms = &display.atoms;
            let change = [u32::from(on), atoms._NET_WM_STATE_ABOVE, 0, 1, 0];
            Ok(display.announce(ClientMessageEvent::new(32, self.0, atoms._NET_WM_STATE, change))?)
        });
    }

    fn tell(self, change: impl FnOnce(&Display) -> Result<(), ReplyError>) {
        self.ask(|display| {
            change(display)?;
            display.conn.flush()?;
            Ok(())
        });
    }

    /// The window may be gone, which is no reason to worry about: whoever still talks to it did not
    /// hear about it yet.
    fn ask<T>(self, question: impl FnOnce(&Display) -> Result<T, ReplyError>) -> Option<T> {
        let display = Display::shared()?;
        question(display).inspect_err(|error| log::debug!("window {:#x}: {error}", self.0)).ok()
    }
}

/// The number of a window on the X server.
pub fn id(handle: &RawWindowHandle) -> Option<Window> {
    match handle {
        RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
        RawWindowHandle::Xlib(handle) => u32::try_from(handle.window).ok(),
        _ => None,
    }
}

pub fn scale() -> f32 {
    f32::from_bits(SCALE.load(Ordering::Relaxed))
}

pub fn check_session() -> crate::Result<()> {
    let missing = "Copyard needs an X server for its windows, and this session has none. \
        For Wayland there is one in the package xwayland.";
    Display::shared().map(drop).ok_or_else(|| Error::System(missing.to_owned()))
}

/// Every Wayland desktop is a compositor. One for an X server owns a selection as long as it runs.
pub fn can_see_through() -> bool {
    let owner = |display: &Display| {
        let name = format!("_NET_WM_CM_S{}", display.number);
        let selection = display.conn.intern_atom(false, name.as_bytes())?.reply()?.atom;
        Ok::<_, ReplyError>(display.conn.get_selection_owner(selection)?.reply()?.owner)
    };
    session::is_wayland() || Display::shared().and_then(|display| owner(display).ok()) != Some(x11rb::NONE)
}

pub fn pointer_screen() -> Option<Screen> {
    let display = Display::shared()?;
    screen(display).inspect_err(|error| log::warn!("the screens are not known: {error}")).ok().flatten()
}

fn screen(display: &Display) -> Result<Option<Screen>, ReplyError> {
    let pointer = screen::pointer(display)?;
    let monitors = screen::monitors(display)?;
    let with_pointer =
        || pointer.and_then(|pointer| monitors.iter().find(|monitor| monitor.frame.contains(pointer)));
    let main = || monitors.iter().find(|monitor| monitor.is_main).or(monitors.first());
    let Some(monitor) = with_pointer().or_else(main) else { return Ok(None) };
    Ok(Some(Screen {
        pointer,
        bounds: monitor.frame,
        work_area: work_area(display, monitor.frame),
        scale: scale(),
        notch: None,
    }))
}

/// Window managers tell one area for all screens together.
fn work_area(display: &Display, screen: Frame) -> Frame {
    let read = |name: u32, count: u32| {
        let reply = display.property(display.root, name, AtomEnum::CARDINAL, 4 * count)?;
        Some(reply.value32()?.collect::<Vec<u32>>())
    };
    let desktop = read(display.atoms._NET_CURRENT_DESKTOP, 1).and_then(|answer| answer.first().copied());
    let areas = read(display.atoms._NET_WORKAREA, 4 * 64).unwrap_or_default();
    let area = areas.as_chunks::<4>().0.get(desktop.unwrap_or_default() as usize);
    let area = area.map(|&[x, y, width, height]| {
        let [x, y, width, height] = [x, y, width, height].map(|number| number as i32);
        Frame { x, y, width, height }
    });
    area.and_then(|area| area.overlap(screen)).unwrap_or(screen)
}

/// The colour is only known to the portal of the desktop.
pub fn accent_color() -> Option<[u8; 3]> {
    None
}

/// No desktop tells whether it can blur.
pub struct Glass;

impl Glass {
    pub fn new(_: Handle, _liquid: bool) -> Option<Glass> {
        None
    }

    pub fn set_panes(&self, _: &[Pane], _: bool, _: f32) {}

    pub fn set_opacity(&self, _: f32) {}
}
