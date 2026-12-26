//! Round trips through the clipboard, the keyboard and the windows of a real X server, with
//! another program on the other side.
//!
//! They would disturb somebody who works on the same screen, so they only run on an empty
//! virtual one: `xvfb-run --auto-servernum cargo test`.

#![cfg(target_os = "linux")]

use std::{
    io::Cursor,
    num::NonZeroU32,
    sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, mpsc},
    thread,
    time::{Duration, Instant},
};

use copyard_core::{Capture, Format, Payload, SourceApp};
use copyard_platform::{
    clipboard::{self, Event, WatchOptions, Watcher},
    foreground::Target,
    hotkey::{HotkeyError, Hotkeys, Shortcut},
    paste,
    window::{Frame, Native, Pane, can_see_through},
};
use image::{DynamicImage, ImageFormat};
use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, WindowHandle, XcbWindowHandle};
use x11rb::{
    connection::Connection,
    protocol::{
        Event as XEvent,
        shape::ConnectionExt as _,
        xproto::{
            Atom, AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, CreateWindowAux, EventMask,
            GetPropertyReply, GrabMode, InputFocus, KEY_PRESS_EVENT, KEY_RELEASE_EVENT, ModMask, PropMode,
            Property, SELECTION_NOTIFY_EVENT, SelectionNotifyEvent, SelectionRequestEvent, Window,
            WindowClass,
        },
        xtest::ConnectionExt as _,
    },
    rust_connection::RustConnection,
    wrapper::ConnectionExt as _,
};

const ALL: WatchOptions = WatchOptions {
    paused: false,
    text: true,
    formatting: true,
    images: true,
    files: true,
    max_text: 10 << 20,
    max_pixels: 1 << 20,
    respect_private: true,
    ignored_apps: Vec::new(),
};
/// How long to wait for something that has to happen.
const PATIENCE: Duration = Duration::from_secs(10);
/// How long to wait for something that must not happen.
const QUIET: Duration = Duration::from_millis(200);
/// Other programs send large data in pieces of this size.
const PIECE: usize = 100_000;

const CONTROL: u32 = 0xffe3;
const ALT: u32 = 0xffe9;
const CAPS_LOCK: u32 = 0xffe5;
const INSERT: u32 = 0xff63;

/// The tests share one clipboard and one keyboard, so they take turns. `None` when this is
/// not a screen of their own.
fn screen() -> Option<MutexGuard<'static, ()>> {
    static TURN: Mutex<()> = Mutex::new(());
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    if std::env::var_os("DISPLAY").is_none() || std::env::var_os("WAYLAND_DISPLAY").is_some() {
        eprintln!("skipped: there is no X server, or a Wayland desktop next to it");
        return None;
    }
    // The server starts over when its last client leaves, and may drop whoever connects at
    // that moment. This one stays.
    static FIRST: OnceLock<Program> = OnceLock::new();
    let program = FIRST.get_or_init(Program::start);
    if program.property(program.root, "_NET_SUPPORTING_WM_CHECK").is_some() {
        eprintln!("skipped: somebody works on this screen");
        return None;
    }
    Some(turn)
}

/// A watcher and what it reports.
struct Watched {
    watcher: Watcher,
    events: mpsc::Receiver<Event>,
}

impl Watched {
    fn start(options: WatchOptions) -> Watched {
        let (sender, events) = mpsc::channel();
        let watcher = Watcher::start(options, move |event| {
            let _ = sender.send(event);
        });
        Watched { watcher: watcher.unwrap(), events }
    }

    fn next(&self) -> Event {
        self.events.recv_timeout(PATIENCE).expect("nothing was reported")
    }

    fn copied(&self) -> Capture {
        match self.next() {
            Event::Copied(capture) => *capture,
            Event::Private => panic!("the copy was taken for a private one"),
            Event::TooLarge => panic!("the copy was taken for a large one"),
        }
    }

    fn assert_silent(&self) {
        assert!(self.events.recv_timeout(QUIET).is_err(), "something was reported");
    }
}

/// Another program, with a connection and a window of its own.
struct Program {
    conn: RustConnection,
    root: Window,
    window: Window,
}

impl HasWindowHandle for Program {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let window = NonZeroU32::new(self.window).ok_or(HandleError::Unavailable)?;
        // SAFETY: The window is there as long as the connection of the program.
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Xcb(XcbWindowHandle::new(window))) })
    }
}

impl Program {
    fn start() -> Program {
        let (conn, screen) = x11rb::connect(None).unwrap();
        let root = conn.setup().roots[screen].root;
        let window = conn.generate_id().unwrap();
        let events = CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE | EventMask::KEY_PRESS);
        conn.create_window(0, window, root, 0, 0, 9, 9, 0, WindowClass::INPUT_OUTPUT, 0, &events)
            .unwrap()
            .check()
            .unwrap();
        Program { conn, root, window }
    }

    /// What is left of its window: left, top, width and height.
    fn cut(&self) -> Option<(i16, i16, u16, u16)> {
        let shape = self.conn.shape_query_extents(self.window).unwrap().reply().unwrap();
        let place = (shape.bounding_shape_extents_x, shape.bounding_shape_extents_y);
        let size = (shape.bounding_shape_extents_width, shape.bounding_shape_extents_height);
        shape.bounding_shaped.then_some((place.0, place.1, size.0, size.1))
    }

    fn own(&self, selection: &str, owner: Window) {
        let selection = self.atom(selection);
        self.conn.set_selection_owner(owner, selection, x11rb::CURRENT_TIME).unwrap().check().unwrap();
    }

    fn atom(&self, name: &str) -> Atom {
        self.conn.intern_atom(false, name.as_bytes()).unwrap().reply().unwrap().atom
    }

    fn name(&self, atom: Atom) -> String {
        String::from_utf8(self.conn.get_atom_name(atom).unwrap().reply().unwrap().name).unwrap()
    }

    fn property(&self, window: Window, name: &str) -> Option<GetPropertyReply> {
        let reply = self.conn.get_property(false, window, self.atom(name), AtomEnum::ANY, 0, 1024).unwrap();
        Some(reply.reply().unwrap()).filter(|reply| reply.type_ != x11rb::NONE)
    }

    /// Asks for the events of a window that belongs to somebody else.
    fn listen(&self, window: Window, events: EventMask) {
        let events = ChangeWindowAttributesAux::new().event_mask(events);
        self.conn.change_window_attributes(window, &events).unwrap();
        self.conn.sync().unwrap();
    }

    fn wait_for<T>(&self, wanted: impl Fn(&XEvent) -> Option<T>) -> T {
        self.conn.flush().unwrap();
        let deadline = Instant::now() + PATIENCE;
        while Instant::now() < deadline {
            match self.conn.poll_for_event().unwrap() {
                Some(event) => {
                    if let Some(found) = wanted(&event) {
                        return found;
                    }
                }
                None => thread::sleep(Duration::from_millis(1)),
            }
        }
        panic!("the X server did not send the event");
    }

    /// Copies something and stays there for others to ask, until the next program copies.
    /// Returns the types it is asked for.
    fn copy(self, types: &[(&str, &[u8])]) -> Arc<Mutex<Vec<String>>> {
        let clipboard = self.atom("CLIPBOARD");
        let types: Vec<(Atom, Vec<u8>)> =
            types.iter().map(|(name, content)| (self.atom(name), content.to_vec())).collect();
        self.conn.set_selection_owner(self.window, clipboard, x11rb::CURRENT_TIME).unwrap().check().unwrap();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let record = asked.clone();
        thread::spawn(move || {
            loop {
                match self.conn.wait_for_event().unwrap() {
                    XEvent::SelectionRequest(request) => {
                        record.lock().unwrap().push(self.name(request.target));
                        self.answer(&request, &types);
                    }
                    XEvent::SelectionClear(_) => return,
                    _ => {}
                }
            }
        });
        asked
    }

    fn answer(&self, request: &SelectionRequestEvent, types: &[(Atom, Vec<u8>)]) {
        let SelectionRequestEvent { requestor, property, target, .. } = *request;
        if target == self.atom("TARGETS") {
            let offer: Vec<Atom> = types.iter().map(|(name, _)| *name).collect();
            let kind = AtomEnum::ATOM;
            self.conn.change_property32(PropMode::REPLACE, requestor, property, kind, &offer).unwrap();
            return self.notify(request, property);
        }
        let Some((_, content)) = types.iter().find(|(name, _)| *name == target) else {
            return self.notify(request, x11rb::NONE);
        };
        if content.len() <= PIECE {
            self.conn.change_property8(PropMode::REPLACE, requestor, property, target, content).unwrap();
            return self.notify(request, property);
        }
        let events = EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY;
        self.listen(requestor, events);
        let length = [content.len() as u32];
        self.conn
            .change_property32(PropMode::REPLACE, requestor, property, self.atom("INCR"), &length)
            .unwrap();
        self.notify(request, property);
        // An empty piece ends the transfer.
        for piece in content.chunks(PIECE).chain([&[][..]]) {
            let is_taken = self.wait_for(|event| match event {
                XEvent::PropertyNotify(change) => (change.window == requestor
                    && change.atom == property
                    && change.state == Property::DELETE)
                    .then_some(true),
                XEvent::DestroyNotify(gone) => (gone.window == requestor).then_some(false),
                _ => None,
            });
            if !is_taken {
                return;
            }
            self.conn.change_property8(PropMode::REPLACE, requestor, property, target, piece).unwrap();
        }
        self.conn.flush().unwrap();
    }

    fn notify(&self, request: &SelectionRequestEvent, property: Atom) {
        let answer = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: request.time,
            requestor: request.requestor,
            selection: request.selection,
            target: request.target,
            property,
        };
        self.conn.send_event(false, request.requestor, EventMask::NO_EVENT, answer).unwrap();
        self.conn.flush().unwrap();
    }

    /// What the program gets when it pastes this type.
    fn paste(&self, kind: &str) -> Option<Vec<u8>> {
        self.paste_from("CLIPBOARD", kind)
    }

    fn paste_from(&self, selection: &str, kind: &str) -> Option<Vec<u8>> {
        let property = self.atom("PASTED");
        let (selection, target) = (self.atom(selection), self.atom(kind));
        self.conn.convert_selection(self.window, selection, target, property, x11rb::CURRENT_TIME).unwrap();
        let answer = self.wait_for(|event| match event {
            XEvent::SelectionNotify(answer) => Some(answer.property),
            _ => None,
        });
        if answer == x11rb::NONE {
            return None;
        }
        let first = self.take(property);
        if first.type_ != self.atom("INCR") {
            return Some(first.value);
        }
        let mut content = Vec::new();
        loop {
            self.wait_for(|event| match event {
                XEvent::PropertyNotify(change) => {
                    (change.atom == property && change.state == Property::NEW_VALUE).then_some(())
                }
                _ => None,
            });
            let piece = self.take(property).value;
            if piece.is_empty() {
                return Some(content);
            }
            content.extend(piece);
        }
    }

    fn paste_text(&self, kind: &str) -> String {
        String::from_utf8(self.paste(kind).unwrap_or_else(|| panic!("no {kind} on offer"))).unwrap()
    }

    fn take(&self, property: Atom) -> GetPropertyReply {
        let everything = 1 << 28;
        let reply = self.conn.get_property(true, self.window, property, AtomEnum::ANY, 0, everything);
        reply.unwrap().reply().unwrap()
    }

    /// Shows the window as if a window manager had brought it to the front.
    fn come_to_front(&self, class: &str) {
        let conn = &self.conn;
        let names = format!("{}\0{class}\0", class.to_lowercase());
        let kind = AtomEnum::STRING;
        conn.change_property8(PropMode::REPLACE, self.window, AtomEnum::WM_CLASS, kind, names.as_bytes())
            .unwrap();
        conn.map_window(self.window).unwrap();
        conn.set_input_focus(InputFocus::PARENT, self.window, x11rb::CURRENT_TIME).unwrap();
        let active = self.atom("_NET_ACTIVE_WINDOW");
        conn.change_property32(PropMode::REPLACE, self.root, active, AtomEnum::WINDOW, &[self.window])
            .unwrap();
        conn.sync().unwrap();
    }

    fn leave_front(&self) {
        self.conn.delete_property(self.root, self.atom("_NET_ACTIVE_WINDOW")).unwrap();
        self.conn.sync().unwrap();
    }

    fn key(&self, symbol: u32) -> u8 {
        let first = self.conn.setup().min_keycode;
        let count = self.conn.setup().max_keycode - first + 1;
        let keys = self.conn.get_keyboard_mapping(first, count).unwrap().reply().unwrap();
        let mut rows = keys.keysyms.chunks(keys.keysyms_per_keycode.into());
        first + rows.position(|row| row[0] == symbol).expect("the keyboard has the key") as u8
    }

    fn wait_for_paste_keys(&self) {
        assert_eq!(self.wait_for_key('v'.into()), [ModMask::CONTROL]);
    }

    /// Which of Ctrl and Shift are down when this key arrives.
    fn wait_for_key(&self, symbol: u32) -> Vec<ModMask> {
        let key = self.key(symbol);
        let state = self.wait_for(|event| match event {
            XEvent::KeyPress(press) if press.detail == key => Some(u16::from(press.state)),
            _ => None,
        });
        let mut modifiers = vec![ModMask::CONTROL, ModMask::SHIFT];
        modifiers.retain(|modifier| state & u16::from(*modifier) != 0);
        modifiers
    }

    /// Presses the keys one after the other and lets go of them, like a user does.
    fn press(&self, symbols: &[u32]) {
        self.hold(symbols);
        self.let_go(symbols);
    }

    fn hold(&self, symbols: &[u32]) {
        self.move_keys(KEY_PRESS_EVENT, symbols.iter());
    }

    fn let_go(&self, symbols: &[u32]) {
        self.move_keys(KEY_RELEASE_EVENT, symbols.iter().rev());
    }

    fn move_keys<'a>(&self, event: u8, symbols: impl Iterator<Item = &'a u32>) {
        for symbol in symbols {
            let code = self.key(*symbol);
            self.conn.xtest_fake_input(event, code, x11rb::CURRENT_TIME, x11rb::NONE, 0, 0, 0).unwrap();
        }
        self.conn.sync().unwrap();
    }
}

fn picture(format: ImageFormat) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::new_rgb8(4, 2).write_to(&mut bytes, format).unwrap();
    bytes.into_inner()
}

fn formats(capture: &Capture) -> Vec<&str> {
    capture.payloads.iter().map(|payload| payload.format.as_str()).collect()
}

fn shortcut(text: &str) -> Option<Shortcut> {
    Some(text.parse().unwrap())
}

#[test]
fn reads_text_with_its_formatting() {
    let Some(_screen) = screen() else { return };
    let watched = Watched::start(ALL);
    Program::start().copy(&[
        ("text/html", "<meta charset='utf-8'><b>dış</b> kapı".as_bytes()),
        ("UTF8_STRING", "dış kapı\r\n🙂".as_bytes()),
        ("chromium/x-source-url", b"https://example.com/a"),
    ]);
    let capture = watched.copied();
    assert_eq!(formats(&capture), ["text/html", "text/plain"]);
    assert_eq!(capture.payloads[0].as_str(), Some("<b>dış</b> kapı"));
    assert_eq!(capture.payloads[1].as_str(), Some("dış kapı\n🙂"));
    assert_eq!(capture.source_url.as_deref(), Some("https://example.com/a"));
}

#[test]
fn writes_text_with_its_formatting() {
    let Some(_screen) = screen() else { return };
    let clip = [Payload::text("dış kapı"), Payload::new(Format::Html, "<b>dış</b> kapı".as_bytes())];
    clipboard::write(&clip).unwrap();
    let program = Program::start();
    for kind in ["UTF8_STRING", "text/plain;charset=utf-8", "text/plain"] {
        assert_eq!(program.paste_text(kind), "dış kapı");
    }
    assert!(program.paste_text("text/html").ends_with("<b>dış</b> kapı"));
    // It does not fit into the only type old programs know.
    assert_eq!(program.paste("STRING"), None);
    assert_eq!(program.paste("image/png"), None);
}

#[test]
fn large_text_goes_in_pieces() {
    let Some(_screen) = screen() else { return };
    let text = "ğüşıöç ".repeat(300_000);
    let watched = Watched::start(ALL);
    Program::start().copy(&[("UTF8_STRING", text.as_bytes())]);
    assert!(watched.copied().payloads == [Payload::text(&text)]);

    clipboard::write(&[Payload::text(&text)]).unwrap();
    assert!(Program::start().paste_text("UTF8_STRING") == text);
}

#[test]
fn text_above_the_limit_is_left_alone() {
    let Some(_screen) = screen() else { return };
    let watched = Watched::start(WatchOptions { max_text: 5, ..ALL });
    Program::start().copy(&[("UTF8_STRING", "x".repeat(3 * PIECE).as_bytes())]);
    watched.assert_silent();
    Program::start().copy(&[("UTF8_STRING", b"short")]);
    assert_eq!(watched.copied().payloads, [Payload::text("short")]);
}

#[test]
fn pictures_are_png_on_both_sides() {
    let Some(_screen) = screen() else { return };
    let watched = Watched::start(ALL);
    Program::start().copy(&[("image/bmp", &picture(ImageFormat::Bmp))]);
    let capture = watched.copied();
    assert_eq!(formats(&capture), ["image/png"]);
    let size = image::load_from_memory_with_format(&capture.payloads[0].data, ImageFormat::Png).unwrap();
    assert_eq!((size.width(), size.height()), (4, 2));

    let png = picture(ImageFormat::Png);
    clipboard::write(&[Payload::new(Format::Png, png.clone())]).unwrap();
    assert_eq!(Program::start().paste("image/png"), Some(png));
}

#[test]
fn files_keep_their_names() {
    let Some(_screen) = screen() else { return };
    let watched = Watched::start(ALL);
    Program::start().copy(&[
        ("x-special/gnome-copied-files", b"copy\nfile:///tmp/kap%C4%B1%201\nfile:///tmp/b"),
        ("text/uri-list", b"file:///tmp/kap%C4%B1%201\r\nfile:///tmp/b\r\n"),
        ("UTF8_STRING", "/tmp/kapı 1\n/tmp/b".as_bytes()),
    ]);
    let files = [Payload::new(Format::Files, "/tmp/kapı 1\n/tmp/b".as_bytes())];
    assert_eq!(watched.copied().payloads, files);

    clipboard::write(&files).unwrap();
    let program = Program::start();
    assert_eq!(program.paste_text("text/uri-list"), "file:///tmp/kap%C4%B1%201\r\nfile:///tmp/b\r\n");
    assert_eq!(program.paste_text("UTF8_STRING"), "/tmp/kapı 1\n/tmp/b");
}

#[test]
fn a_private_copy_is_never_read() {
    let Some(_screen) = screen() else { return };
    let watched = Watched::start(ALL);
    let asked =
        Program::start().copy(&[("UTF8_STRING", b"password"), ("x-kde-passwordManagerHint", b"secret")]);
    assert!(matches!(watched.next(), Event::Private));
    watched.assert_silent();
    assert_eq!(*asked.lock().unwrap(), ["TARGETS", "x-kde-passwordManagerHint"]);
}

#[test]
fn own_clips_are_not_reported() {
    let Some(_screen) = screen() else { return };
    let watched = Watched::start(ALL);
    clipboard::write(&[Payload::text("own")]).unwrap();
    watched.assert_silent();
    assert_eq!(Program::start().paste_text("UTF8_STRING"), "own");
    Program::start().copy(&[("UTF8_STRING", b"other")]);
    assert_eq!(watched.copied().payloads, [Payload::text("other")]);
}

#[test]
fn a_pause_ends_with_the_next_options() {
    let Some(_screen) = screen() else { return };
    let watched = Watched::start(WatchOptions { paused: true, ..ALL });
    Program::start().copy(&[("UTF8_STRING", b"paused")]);
    assert!(matches!(watched.next(), Event::Private));
    watched.watcher.set_options(ALL);
    Program::start().copy(&[("UTF8_STRING", b"again")]);
    assert_eq!(watched.copied().payloads, [Payload::text("again")]);
}

#[test]
fn names_the_app_in_front() {
    let Some(_screen) = screen() else { return };
    let app = SourceApp { key: "copyard-test".to_owned(), name: "Copyard-Test".to_owned() };
    let front = Program::start();
    front.come_to_front(&app.name);

    let watched = Watched::start(ALL);
    Program::start().copy(&[("UTF8_STRING", b"a")]);
    assert_eq!(watched.copied().source, Some(app.clone()));

    watched.watcher.set_options(WatchOptions { ignored_apps: vec![app.key], ..ALL });
    let asked = Program::start().copy(&[("UTF8_STRING", b"b")]);
    assert!(matches!(watched.next(), Event::Private));
    front.leave_front();
    assert_eq!(*asked.lock().unwrap(), ["TARGETS"]);
}

#[test]
fn a_window_is_cut_down_to_its_panes() {
    let Some(_screen) = screen() else { return };
    let program = Program::start();
    let native = Native::new(&program, 1.).unwrap();
    native.place(Frame { x: 0, y: 0, width: 300, height: 200 });
    assert_eq!(program.cut(), None);

    let pane = |x: f32, width: f32| Pane { x, y: 10., width, height: 50., radius: 8. };
    native.cut_out(Some(&[pane(20., 100.), pane(130., 90.)]));
    // Asks on the same connection, so what came before is done.
    native.frame();
    assert_eq!(program.cut(), Some((20, 10, 200, 50)));
    native.cut_out(None);
    native.frame();
    assert_eq!(program.cut(), None);
}

#[test]
fn a_compositor_can_come_and_go() {
    let Some(_screen) = screen() else { return };
    let compositor = Program::start();
    assert!(!can_see_through());
    compositor.own("_NET_WM_CM_S0", compositor.window);
    let with_one = can_see_through();
    compositor.own("_NET_WM_CM_S0", x11rb::NONE);
    assert!(with_one && !can_see_through());
}

#[test]
fn shortcuts_work_with_caps_lock_too() {
    let Some(_screen) = screen() else { return };
    let (sender, pressed) = mpsc::channel();
    let hotkeys = Hotkeys::new(move |slot| {
        let _ = sender.send(slot);
    })
    .unwrap();
    let user = Program::start();
    hotkeys.set(7, shortcut("ctrl+alt+k")).unwrap();
    let keys = [CONTROL, ALT, u32::from('k')];
    user.press(&keys);
    assert_eq!(pressed.recv_timeout(PATIENCE), Ok(7));
    user.press(&[CAPS_LOCK]);
    user.press(&keys);
    let with_caps_lock = pressed.recv_timeout(PATIENCE);
    user.press(&[CAPS_LOCK]);
    assert_eq!(with_caps_lock, Ok(7));

    hotkeys.set(7, None).unwrap();
    user.press(&keys);
    assert!(pressed.recv_timeout(QUIET).is_err());
}

#[test]
fn a_shortcut_of_another_program_is_taken() {
    let Some(_screen) = screen() else { return };
    let hotkeys = Hotkeys::new(|_| {}).unwrap();
    let other = Program::start();
    let modifiers = ModMask::CONTROL | ModMask::M1;
    let (code, mode) = (other.key('j'.into()), GrabMode::ASYNC);
    other.conn.grab_key(false, other.root, modifiers, code, mode, mode).unwrap().check().unwrap();
    assert_eq!(hotkeys.set(1, shortcut("ctrl+alt+j")), Err(HotkeyError::Taken));

    hotkeys.set(1, shortcut("ctrl+alt+k")).unwrap();
    assert_eq!(hotkeys.set(2, shortcut("ctrl+alt+k")), Err(HotkeyError::Taken));
}

#[test]
fn presses_paste_in_the_window_in_front() {
    let Some(_screen) = screen() else { return };
    let program = Program::start();
    program.come_to_front("Copyard-Test");
    let target = Target::current().expect("a window is in front");
    assert_eq!(target.app().map(|app| app.key).as_deref(), Some("copyard-test"));
    let pasted = paste::paste_into(&target);
    program.leave_front();
    pasted.unwrap();
    program.wait_for_paste_keys();
}

/// Ctrl+V is no paste in a terminal, and Ctrl+Shift+V would only open Copyard again.
#[test]
fn terminals_paste_what_is_selected() {
    let Some(_screen) = screen() else { return };
    let (sender, pressed) = mpsc::channel();
    let hotkeys = Hotkeys::new(move |slot| {
        let _ = sender.send(slot);
    })
    .unwrap();
    hotkeys.set(1, shortcut("ctrl+shift+v")).unwrap();
    let (program, user) = (Program::start(), Program::start());
    program.come_to_front("XTerm");
    let target = Target::current().expect("a window is in front");

    clipboard::write(&[Payload::text("ls")]).unwrap();
    assert_eq!(program.paste_from("PRIMARY", "UTF8_STRING"), None);
    user.hold(&[CONTROL]);
    let pasted = paste::paste_into(&target);
    user.let_go(&[CONTROL]);
    program.leave_front();
    pasted.unwrap();
    assert_eq!(program.wait_for_key(INSERT), [ModMask::SHIFT]);
    assert_eq!(program.paste_from("PRIMARY", "UTF8_STRING").as_deref(), Some(&b"ls"[..]));
    assert_eq!(program.paste_text("UTF8_STRING"), "ls");
    assert!(pressed.recv_timeout(QUIET).is_err());

    clipboard::write(&[Payload::text("next")]).unwrap();
    assert_eq!(program.paste_from("PRIMARY", "UTF8_STRING"), None);
}

/// While a stack is pasted, Ctrl+V belongs to Copyard. The clip is ready faster than anybody
/// can let go of the keys.
#[test]
fn pastes_while_the_shortcut_is_still_held() {
    let Some(_screen) = screen() else { return };
    let program = Program::start();
    program.come_to_front("Copyard-Test");
    let target = Target::current().expect("a window is in front");
    let (sender, pressed) = mpsc::channel();
    let hotkeys = Hotkeys::new(move |slot| {
        let _ = sender.send(slot);
    })
    .unwrap();
    let (user, keys) = (Program::start(), [CONTROL, u32::from('v')]);

    hotkeys.set(1, shortcut("ctrl+v")).unwrap();
    user.hold(&keys);
    let first = pressed.recv_timeout(PATIENCE);
    hotkeys.set(1, None).unwrap();
    let pasted = paste::paste_into(&target);
    hotkeys.set(1, shortcut("ctrl+v")).unwrap();
    user.let_go(&keys);
    program.leave_front();
    assert_eq!(first, Ok(1));
    pasted.unwrap();
    program.wait_for_paste_keys();

    assert!(pressed.recv_timeout(QUIET).is_err());
    user.press(&keys);
    assert_eq!(pressed.recv_timeout(PATIENCE), Ok(1));
}

#[test]
fn brings_the_target_back_before_it_pastes() {
    let Some(_screen) = screen() else { return };
    let (program, other) = (Program::start(), Program::start());
    program.come_to_front("Copyard-Test");
    let target = Target::current().expect("a window is in front");
    other.come_to_front("Other");

    // Window managers hear of such a wish through the root window.
    let manager = Program::start();
    manager.listen(manager.root, EventMask::SUBSTRUCTURE_NOTIFY);
    let pasting = thread::spawn(move || paste::paste_into(&target));
    let wanted = manager.wait_for(|event| match event {
        XEvent::ClientMessage(message) => Some(message.window),
        _ => None,
    });
    assert_eq!(wanted, program.window);
    program.come_to_front("Copyard-Test");
    let pasted = pasting.join().unwrap();
    program.leave_front();
    pasted.unwrap();
    program.wait_for_paste_keys();
}
