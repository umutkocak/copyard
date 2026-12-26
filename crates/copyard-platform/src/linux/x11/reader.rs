//! Reading the clipboard from the program that owns it, as the ICCCM describes: ask for a
//! type, wait until the program has put it into a property, take it from there. Large data
//! comes in pieces.

use std::time::{Duration, Instant};

use x11rb::{
    connection::Connection,
    protocol::{
        Event,
        xfixes::SelectionNotifyEvent as OwnerChange,
        xproto::{Atom, ConnectionExt, EventMask, GetPropertyReply, GetPropertyType, Property, Window},
    },
};

use super::Display;

/// How long a program may take for one answer, or for one piece of it. Office programs only
/// render a large selection when it is asked for.
const PATIENCE: Duration = Duration::from_secs(3);
const MAX_TARGETS: u64 = 4096;

/// One attempt to read the clipboard. It ends early when something else is copied, because
/// the remaining answers would come from another program.
pub struct Reader<'a> {
    display: &'a Display,
    change: OwnerChange,
    /// The offered types, with the numbers and in the order the program gave them.
    targets: Vec<(Atom, String)>,
    /// What was copied in the meantime.
    pub newer: Option<OwnerChange>,
}

impl<'a> Reader<'a> {
    pub fn new(display: &'a Display, change: OwnerChange) -> Reader<'a> {
        Reader { display, change, targets: Vec::new(), newer: None }
    }

    /// The names of the types the program offers.
    pub fn offer(&mut self) -> Vec<String> {
        let targets: Vec<Atom> = self
            .convert(self.display.atoms.TARGETS, MAX_TARGETS * 4)
            .and_then(|reply| Some(reply.value32()?.collect()))
            .unwrap_or_default();
        self.targets = self.names(&targets);
        self.targets.iter().map(|(_, name)| name.clone()).collect()
    }

    fn names(&self, atoms: &[Atom]) -> Vec<(Atom, String)> {
        // All questions first and the answers after that make one round trip.
        let cookies: Vec<_> = atoms
            .iter()
            .filter_map(|atom| Some((*atom, self.display.conn.get_atom_name(*atom).ok()?)))
            .collect();
        cookies
            .into_iter()
            .filter_map(|(atom, cookie)| Some((atom, String::from_utf8(cookie.reply().ok()?.name).ok()?)))
            .collect()
    }

    /// The content of one offered type. `None` when it has more than `max_bytes`, or the
    /// program does not deliver it.
    pub fn fetch(&mut self, name: &str, max_bytes: u64) -> Option<Vec<u8>> {
        let (target, _) = self.targets.iter().find(|(_, offered)| offered == name)?;
        self.convert(*target, max_bytes).map(|reply| reply.value)
    }

    fn convert(&mut self, target: Atom, max_bytes: u64) -> Option<GetPropertyReply> {
        if self.newer.is_some() {
            return None;
        }
        let display = self.display;
        let atoms = &display.atoms;
        let mailbox = Mailbox::new(display)?;
        let time = self.change.timestamp;
        display
            .conn
            .convert_selection(mailbox.window, atoms.CLIPBOARD, target, atoms.COPYARD_DATA, time)
            .ok()?;
        let property = self.wait(|event| match event {
            Event::SelectionNotify(event) if event.requestor == mailbox.window => Some(event.property),
            _ => None,
        })?;
        if property == x11rb::NONE {
            return None;
        }
        // The mark for data in pieces has four bytes itself.
        let reply = mailbox.take(max_bytes.max(4))?;
        if reply.type_ == atoms.INCR { self.collect_pieces(&mailbox, max_bytes) } else { Some(reply) }
    }

    /// Taking a piece asks for the next one. An empty piece is the end.
    fn collect_pieces(&mut self, mailbox: &Mailbox, max_bytes: u64) -> Option<GetPropertyReply> {
        let mut data: Vec<u8> = Vec::new();
        loop {
            self.wait(|event| mailbox.is_filled_by(event).then_some(()))?;
            let mut piece = mailbox.take(max_bytes.saturating_sub(data.len() as u64))?;
            if piece.value.is_empty() {
                piece.value = data;
                return Some(piece);
            }
            data.append(&mut piece.value);
        }
    }

    fn wait<T>(&mut self, wanted: impl Fn(&Event) -> Option<T>) -> Option<T> {
        let deadline = Instant::now() + PATIENCE;
        loop {
            match self.display.next_event(deadline) {
                Ok(Some(Event::XfixesSelectionNotify(change))) => {
                    self.newer = Some(change);
                    return None;
                }
                Ok(Some(event)) => {
                    if let Some(found) = wanted(&event) {
                        return Some(found);
                    }
                }
                Ok(None) => {
                    log::info!("the program that copied did not answer in time");
                    return None;
                }
                Err(error) => {
                    log::warn!("cannot read the clipboard: {error}");
                    return None;
                }
            }
        }
    }
}

/// The window that receives one answer. Each has its own, so that the rest of an answer
/// Copyard gave up on cannot get into the next one.
struct Mailbox<'a> {
    display: &'a Display,
    window: Window,
}

impl<'a> Mailbox<'a> {
    fn new(display: &'a Display) -> Option<Mailbox<'a>> {
        let window = display.create_window(EventMask::PROPERTY_CHANGE).ok()?;
        Some(Mailbox { display, window })
    }

    fn is_filled_by(&self, event: &Event) -> bool {
        matches!(event, Event::PropertyNotify(event)
            if event.window == self.window
                && event.atom == self.display.atoms.COPYARD_DATA
                && event.state == Property::NEW_VALUE)
    }

    /// Takes what has arrived, unless it has more than `max_bytes`.
    fn take(&self, max_bytes: u64) -> Option<GetPropertyReply> {
        let get = |delete: bool, words: u32| {
            let property = self.display.atoms.COPYARD_DATA;
            let cookie =
                self.display.conn.get_property(delete, self.window, property, GetPropertyType::ANY, 0, words);
            cookie.ok()?.reply().ok().filter(|reply| reply.type_ != x11rb::NONE)
        };
        if u64::from(get(false, 0)?.bytes_after) > max_bytes {
            return None;
        }
        get(true, u32::MAX / 4)
    }
}

impl Drop for Mailbox<'_> {
    fn drop(&mut self) {
        let _ = self.display.conn.destroy_window(self.window);
        let _ = self.display.conn.flush();
    }
}
