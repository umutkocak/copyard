//! Offering a clip on an X server. X11 keeps no clipboard itself: the program that copied
//! answers every paste, so this runs on a thread until the app ends.

use std::{
    sync::{
        Arc, Mutex, Once, OnceLock, PoisonError,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

use x11rb::{
    connection::{Connection, RequestConnection},
    errors::ConnectionError,
    protocol::{
        Event,
        xproto::{
            Atom, AtomEnum, ChangeWindowAttributesAux, ConnectionExt as _, EventMask, PropMode, Property,
            PropertyNotifyEvent, SelectionNotifyEvent, SelectionRequestEvent, Timestamp, Window,
        },
    },
    wrapper::ConnectionExt as _,
};

use super::{Display, failed};
use crate::{Error, Result, linux::clip::Offered};

/// Data above this goes in pieces of this size. GNOME loses the end of large transfers from
/// XWayland when the pieces are 256 KiB or smaller.
const PIECE: usize = 1 << 20;
/// Room for the rest of a request that carries a piece.
const REQUEST_HEADER: usize = 64;
const CLAIM_TIME: Duration = Duration::from_secs(1);
/// A program that has not asked for its next piece for this long is not coming back.
const TRANSFER_TIME: Duration = Duration::from_secs(60);
/// How long quitting may wait for the desktop to take over the clipboard.
const HAND_OVER_TIME: Duration = Duration::from_millis(500);

static OWNER: OnceLock<Arc<Shared>> = OnceLock::new();

/// The window that owns Copyard's clips, so the watcher can tell them from others.
pub fn window() -> Window {
    OWNER.get().map_or(x11rb::NONE, |owner| owner.window)
}

/// Puts a clip on the clipboard and waits until it is there.
pub fn write(clip: Vec<Offered>) -> Result<()> {
    if ask(Wish::Copy(clip))? { Ok(()) } else { Err(Error::ClipboardBusy) }
}

/// Offers the clip of the clipboard as the selected text as well, until the clipboard changes
/// or the user selects something. X11 has this second clipboard for the middle mouse button.
/// Returns whether that worked: without a clip of Copyard there is nothing to offer.
pub fn select() -> Result<bool> {
    if OWNER.get().is_some() { ask(Wish::Select) } else { Ok(false) }
}

fn ask(wish: Wish) -> Result<bool> {
    let owner = owner()?;
    let (done, result) = mpsc::channel();
    *owner.next.lock().unwrap_or_else(PoisonError::into_inner) = Some((wish, done));
    owner.request_time().map_err(failed)?;
    match result.recv_timeout(CLAIM_TIME) {
        Ok(worked) => Ok(worked),
        Err(mpsc::RecvTimeoutError::Timeout) => Ok(false),
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(failed("the connection was closed")),
    }
}

fn owner() -> Result<&'static Arc<Shared>> {
    static START: Mutex<()> = Mutex::new(());
    let _one_at_a_time = START.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(owner) = OWNER.get() {
        return Ok(owner);
    }
    let display = Display::open()?;
    let window = display.create_window(EventMask::PROPERTY_CHANGE).map_err(failed)?;
    let shared = Arc::new(Shared {
        display,
        window,
        next: Mutex::new(None),
        leaving: AtomicBool::new(false),
        handed_over: AtomicBool::new(false),
    });
    let mut service = Service::new(shared.clone());
    thread::Builder::new()
        .name("copyard-owner".to_owned())
        .spawn(move || {
            if let Err(error) = service.run() {
                log::error!("clips can no longer be copied: {error}");
            }
        })
        .map_err(failed)?;
    hand_over_at_exit();
    Ok(OWNER.get_or_init(|| shared))
}

struct Shared {
    display: Display,
    window: Window,
    /// What to do next, and whom to tell whether that worked.
    next: Mutex<Option<(Wish, mpsc::Sender<bool>)>>,
    leaving: AtomicBool,
    handed_over: AtomicBool,
}

impl Shared {
    /// Changes a property of the own window. The event about that wakes the thread and
    /// brings the time of the server, which has to go with every claim.
    fn request_time(&self) -> std::result::Result<(), ConnectionError> {
        let Display { conn, atoms, .. } = &self.display;
        conn.change_property8(PropMode::APPEND, self.window, atoms.COPYARD_CLAIM, AtomEnum::STRING, &[])?;
        conn.flush()
    }
}

enum Wish {
    Copy(Vec<Offered>),
    Select,
}

/// What Copyard offers now.
#[derive(Clone)]
struct Clip {
    types: Vec<(Atom, Arc<[u8]>)>,
    since: Timestamp,
}

/// Data on its way to another program in pieces.
struct Transfer {
    receiver: Window,
    property: Atom,
    kind: Atom,
    data: Arc<[u8]>,
    sent: usize,
    last_step: Instant,
}

struct Service {
    shared: Arc<Shared>,
    piece: usize,
    clip: Option<Clip>,
    /// The same as selected text.
    selected: Option<Clip>,
    transfers: Vec<Transfer>,
}

type Served<T> = std::result::Result<T, ConnectionError>;

impl Service {
    fn new(shared: Arc<Shared>) -> Service {
        let largest = shared.display.conn.maximum_request_bytes();
        let piece = PIECE.min(largest.saturating_sub(REQUEST_HEADER));
        Service { shared, piece, clip: None, selected: None, transfers: Vec::new() }
    }

    fn run(&mut self) -> Served<()> {
        let atoms = self.shared.display.atoms;
        loop {
            match self.shared.display.conn.wait_for_event()? {
                Event::PropertyNotify(event) if event.window == self.shared.window => {
                    if event.atom == atoms.COPYARD_CLAIM {
                        self.on_time(event.time)?;
                    }
                }
                Event::PropertyNotify(event) if event.state == Property::DELETE => {
                    self.send_next_piece(&event)?;
                }
                Event::SelectionRequest(request) => self.answer(&request)?,
                Event::SelectionClear(event) => {
                    let is_clipboard = event.selection == atoms.CLIPBOARD;
                    let offered = if is_clipboard { &mut self.clip } else { &mut self.selected };
                    // An older clear can arrive after a newer claim.
                    offered.take_if(|clip| !is_before(event.time, clip.since));
                    if self.clip.is_none() {
                        self.deselect()?;
                    }
                }
                Event::SelectionNotify(event) if event.selection == atoms.CLIPBOARD_MANAGER => {
                    self.shared.handed_over.store(true, Ordering::Release);
                }
                Event::DestroyNotify(event) => {
                    self.transfers.retain(|transfer| transfer.receiver != event.window);
                }
                // Mostly programs that closed the window they wanted the answer in.
                Event::Error(error) => log::debug!("a paste failed: {error:?}"),
                _ => {}
            }
        }
    }

    fn on_time(&mut self, now: Timestamp) -> Served<()> {
        let next = self.shared.next.lock().unwrap_or_else(PoisonError::into_inner).take();
        if let Some((wish, done)) = next {
            let worked = match wish {
                Wish::Copy(clip) => self.copy(clip, now)?,
                Wish::Select => self.select(now)?,
            };
            let _ = done.send(worked);
        }
        if self.shared.leaving.load(Ordering::Acquire) {
            self.hand_over(now)?;
        }
        Ok(())
    }

    fn copy(&mut self, clip: Vec<Offered>, now: Timestamp) -> Served<bool> {
        let Display { conn, atoms, .. } = &self.shared.display;
        let cookies: Vec<_> = clip
            .iter()
            .map(|(name, _)| conn.intern_atom(false, name.as_bytes()))
            .collect::<std::result::Result<_, _>>()?;
        let names = cookies.into_iter().map(|cookie| cookie.reply().ok().map(|reply| reply.atom));
        let types = names.zip(clip).filter_map(|(atom, (_, data))| Some((atom?, data))).collect();

        let claimed = self.claim(atoms.CLIPBOARD, now)?;
        if claimed {
            self.clip = Some(Clip { types, since: now });
            self.deselect()?;
        }
        Ok(claimed)
    }

    fn select(&mut self, now: Timestamp) -> Served<bool> {
        let Some(clip) = self.clip.clone() else { return Ok(false) };
        let claimed = self.claim(AtomEnum::PRIMARY.into(), now)?;
        if claimed {
            self.selected = Some(Clip { since: now, ..clip });
        }
        Ok(claimed)
    }

    /// What was pasted into a terminal is not to come out of the middle mouse button for the
    /// rest of the day. The server ignores this when somebody else has selected something since.
    fn deselect(&mut self) -> Served<()> {
        let Some(clip) = self.selected.take() else { return Ok(()) };
        let conn = &self.shared.display.conn;
        conn.set_selection_owner(x11rb::NONE, AtomEnum::PRIMARY.into(), clip.since)?;
        conn.flush()
    }

    fn claim(&self, selection: Atom, now: Timestamp) -> Served<bool> {
        let (conn, window) = (&self.shared.display.conn, self.shared.window);
        conn.set_selection_owner(window, selection, now)?;
        let owner = conn.get_selection_owner(selection)?.reply().map(|reply| reply.owner);
        Ok(owner.is_ok_and(|owner| owner == window))
    }

    fn answer(&mut self, request: &SelectionRequestEvent) -> Served<()> {
        // Very old programs leave the property out and expect it to be named like the type.
        let property = if request.property == x11rb::NONE { request.target } else { request.property };
        let atoms = self.shared.display.atoms;
        let offered = if request.selection == atoms.CLIPBOARD { &self.clip } else { &self.selected };
        let is_current =
            |clip: &&Clip| request.time == x11rb::CURRENT_TIME || !is_before(request.time, clip.since);
        let answered = match offered.as_ref().filter(is_current).cloned() {
            Some(clip) if request.target == atoms.MULTIPLE => {
                self.put_many(&clip, request.requestor, property)?
            }
            Some(clip) => self.put(&clip, request.requestor, property, request.target)?,
            None => false,
        };
        let answer = SelectionNotifyEvent {
            response_type: x11rb::protocol::xproto::SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: request.time,
            requestor: request.requestor,
            selection: request.selection,
            target: request.target,
            property: if answered { property } else { x11rb::NONE },
        };
        let conn = &self.shared.display.conn;
        conn.send_event(false, request.requestor, EventMask::NO_EVENT, answer)?;
        conn.flush()
    }

    /// Answers several requests at once: the property holds pairs of a type and the property
    /// to put it into. Pairs that cannot be answered get no property.
    fn put_many(&mut self, clip: &Clip, receiver: Window, property: Atom) -> Served<bool> {
        let atoms = self.shared.display.atoms;
        let pairs = self.shared.display.property(receiver, property, AtomEnum::ANY, 4096);
        let Some(mut pairs) = pairs.and_then(|pairs| Some(pairs.value32()?.collect::<Vec<Atom>>())) else {
            return Ok(false);
        };
        for [kind, place] in pairs.as_chunks_mut().0 {
            if *kind == atoms.MULTIPLE || !self.put(clip, receiver, *place, *kind)? {
                *place = x11rb::NONE;
            }
        }
        let conn = &self.shared.display.conn;
        conn.change_property32(PropMode::REPLACE, receiver, property, atoms.ATOM_PAIR, &pairs)?;
        Ok(true)
    }

    /// Puts the clip as one type into a property of the program that asked. Returns whether
    /// that type is on offer.
    fn put(&mut self, clip: &Clip, receiver: Window, property: Atom, kind: Atom) -> Served<bool> {
        let Display { conn, atoms, .. } = &self.shared.display;
        let put32 = |kind: Atom, values: &[u32]| {
            conn.change_property32(PropMode::REPLACE, receiver, property, kind, values).map(|_| true)
        };
        if kind == atoms.TARGETS {
            let own = [atoms.TARGETS, atoms.TIMESTAMP, atoms.MULTIPLE, atoms.SAVE_TARGETS];
            let types: Vec<Atom> = own.into_iter().chain(clip.types.iter().map(|(kind, _)| *kind)).collect();
            return put32(AtomEnum::ATOM.into(), &types);
        }
        if kind == atoms.TIMESTAMP {
            return put32(AtomEnum::INTEGER.into(), &[clip.since]);
        }
        if kind == atoms.SAVE_TARGETS {
            // Only says that Copyard knows how to hand its clip over.
            return put32(atoms.NULL, &[]);
        }
        let Some((_, data)) = clip.types.iter().find(|(offered, _)| *offered == kind) else {
            return Ok(false);
        };
        if data.len() <= self.piece {
            conn.change_property8(PropMode::REPLACE, receiver, property, kind, data)?;
            return Ok(true);
        }
        let data = data.clone();
        self.start_transfer(receiver, property, kind, data)?;
        Ok(true)
    }

    /// Announces data in pieces. The first one goes out when the receiver has deleted the
    /// property with the announcement.
    fn start_transfer(
        &mut self,
        receiver: Window,
        property: Atom,
        kind: Atom,
        data: Arc<[u8]>,
    ) -> Served<()> {
        self.transfers.retain(|transfer| {
            transfer.last_step.elapsed() < TRANSFER_TIME
                && (transfer.receiver, transfer.property) != (receiver, property)
        });
        let Display { conn, atoms, .. } = &self.shared.display;
        let events = EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY;
        conn.change_window_attributes(receiver, &ChangeWindowAttributesAux::new().event_mask(events))?;
        let size = u32::try_from(data.len()).unwrap_or(u32::MAX);
        conn.change_property32(PropMode::REPLACE, receiver, property, atoms.INCR, &[size])?;
        self.transfers.push(Transfer { receiver, property, kind, data, sent: 0, last_step: Instant::now() });
        Ok(())
    }

    fn send_next_piece(&mut self, taken: &PropertyNotifyEvent) -> Served<()> {
        let place = (taken.window, taken.atom);
        let index =
            self.transfers.iter().position(|transfer| (transfer.receiver, transfer.property) == place);
        let Some(index) = index else { return Ok(()) };
        let conn = &self.shared.display.conn;
        let transfer = &mut self.transfers[index];
        let end = transfer.data.len().min(transfer.sent + self.piece);
        // After the last piece this is empty, which tells the receiver that it has all.
        let piece = &transfer.data[transfer.sent..end];
        let is_done = piece.is_empty();
        conn.change_property8(PropMode::REPLACE, transfer.receiver, transfer.property, transfer.kind, piece)?;
        transfer.sent = end;
        transfer.last_step = Instant::now();
        if is_done {
            self.transfers.swap_remove(index);
            if !self.transfers.iter().any(|transfer| transfer.receiver == taken.window) {
                let nothing = ChangeWindowAttributesAux::new().event_mask(EventMask::NO_EVENT);
                conn.change_window_attributes(taken.window, &nothing)?;
            }
        }
        conn.flush()
    }

    /// Asks the clipboard service of the desktop to keep the clip when Copyard is gone.
    fn hand_over(&mut self, now: Timestamp) -> Served<()> {
        let Display { conn, atoms, .. } = &self.shared.display;
        let window = self.shared.window;
        let service = conn.get_selection_owner(atoms.CLIPBOARD_MANAGER)?.reply();
        let Some(clip) = self.clip.as_ref().filter(|_| service.is_ok_and(|reply| reply.owner != x11rb::NONE))
        else {
            self.shared.handed_over.store(true, Ordering::Release);
            return Ok(());
        };
        let types: Vec<Atom> = clip.types.iter().map(|(kind, _)| *kind).collect();
        conn.change_property32(PropMode::REPLACE, window, atoms.COPYARD_DATA, AtomEnum::ATOM, &types)?;
        conn.convert_selection(window, atoms.CLIPBOARD_MANAGER, atoms.SAVE_TARGETS, atoms.COPYARD_DATA, now)?;
        conn.flush()
    }
}

/// Times of the server start again at zero every 49 days.
fn is_before(time: Timestamp, other: Timestamp) -> bool {
    (time.wrapping_sub(other) as i32) < 0
}

/// Without this the clipboard is empty as soon as Copyard quits. The thread that offers the
/// clip has to run while the desktop copies it, so the end of the process waits a moment.
fn hand_over_at_exit() {
    extern "C" fn at_exit() {
        let Some(owner) = OWNER.get() else { return };
        owner.leaving.store(true, Ordering::Release);
        if owner.request_time().is_err() {
            return;
        }
        let deadline = Instant::now() + HAND_OVER_TIME;
        while !owner.handed_over.load(Ordering::Acquire) && Instant::now() < deadline {
            thread::sleep(Duration::from_millis(5));
        }
    }

    static REGISTER: Once = Once::new();
    // SAFETY: the handler takes no arguments, does not unwind and only uses statics.
    REGISTER.call_once(|| unsafe {
        libc::atexit(at_exit);
    });
}
