//! Watching and writing the clipboard. macOS does not tell when it changes, so Copyard looks
//! at its change counter four times a second.

use std::{
    iter,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::Duration,
};

use copyard_core::{Format, Payload, SourceApp};
use objc2::{
    rc::{Retained, autoreleasepool},
    runtime::{NSObjectProtocol, ProtocolObject},
};
use objc2_app_kit::NSPasteboardItem;
use objc2_foundation::{NSActivityOptions, NSData, NSProcessInfo, NSString, NSURL};

use super::{
    APP_ID, foreground,
    pasteboard::Pasteboard,
    types,
    unix::{
        capture::{self, Source},
        text,
    },
};
use crate::{
    Error, Result,
    clipboard::{Event, WatchOptions},
};

const INTERVAL: Duration = Duration::from_millis(250);
/// Programs put the types of a copy on the clipboard one by one, and the mark that it is
/// private is often the last.
const SETTLE: Duration = Duration::from_millis(50);

/// The thread ends when this is gone.
pub struct Watcher {
    options: mpsc::Sender<WatchOptions>,
}

impl Watcher {
    pub fn start(options: WatchOptions, on_event: impl Fn(Event) + Send + 'static) -> Result<Watcher> {
        let (sender, changes) = mpsc::channel();
        let watch = Watch { options, seen: Pasteboard::open().changes() };
        thread::Builder::new()
            .name("copyard-clipboard".to_owned())
            .spawn(move || watch.run(&changes, &on_event))
            .map_err(|error| Error::System(error.to_string()))?;
        Ok(Watcher { options: sender })
    }

    pub fn set_options(&self, options: WatchOptions) {
        // The thread lives as long as this sender.
        let _ = self.options.send(options);
    }
}

struct Watch {
    options: WatchOptions,
    /// The change counter of the last copy that was looked at.
    seen: isize,
}

impl Watch {
    fn run(mut self, changes: &mpsc::Receiver<WatchOptions>, on_event: &impl Fn(Event)) {
        let _awake = Awake::new();
        loop {
            match changes.recv_timeout(INTERVAL) {
                Ok(options) => self.options = options,
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let event = autoreleasepool(|_| self.look());
            event.into_iter().for_each(on_event);
        }
    }

    /// Reads the copy that is there now, unless it was read before.
    fn look(&mut self) -> Option<Event> {
        if Pasteboard::open().changes() == self.seen {
            return None;
        }
        // Before anything else: the user may switch to another app while the data arrives.
        let in_front = foreground::app_in_front();
        thread::sleep(SETTLE);

        let clipboard = Pasteboard::open();
        self.seen = clipboard.changes();
        let types = clipboard.types();
        let source =
            Source { offer: types::shared_offer(&types), app: source_app(&clipboard, &types, in_front) };
        let event = capture::read(source, &self.options, &mut |name, max| clipboard.fetch(name, max));
        // Something new may have come while this one was read. Then what was read can be half
        // of one copy and half of the next, and the next look reads the new one.
        event.filter(|_| clipboard.changes() == self.seen)
    }
}

/// Keeps macOS from slowing Copyard down, which it does with apps that have no window to look
/// at. Copies would be noticed late then, and only the last one of several.
struct Awake(Retained<ProtocolObject<dyn NSObjectProtocol>>);

impl Awake {
    fn new() -> Awake {
        // The computer itself may still go to sleep.
        let options = NSActivityOptions::UserInitiatedAllowingIdleSystemSleep;
        let reason = NSString::from_str("Keeping what is copied");
        Awake(NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, &reason))
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        // SAFETY: this is the activity that was begun above.
        unsafe { NSProcessInfo::processInfo().endActivity(&self.0) };
    }
}

/// The app that made a copy: the one the copy names itself, or the one in front.
fn source_app(clipboard: &Pasteboard, types: &[String], in_front: Option<SourceApp>) -> Option<SourceApp> {
    let has = |kind: &str| types.iter().any(|name| name == kind);
    if has(types::REMOTE) {
        return None;
    }
    let named = has(types::SOURCE).then(|| clipboard.text(types::SOURCE)).flatten();
    named.and_then(|id| foreground::app_by_id(&id)).or(in_front)
}

/// While another thread reads, there is no answer, and nothing to complain about either.
pub fn is_allowed() -> bool {
    Pasteboard::try_open().is_none_or(|clipboard| clipboard.is_allowed())
}

/// Everybody can read at the same time here.
pub fn wait_for_readers() {}

pub fn plain_text() -> Result<Option<Vec<Payload>>> {
    Ok(autoreleasepool(|_| {
        let clipboard = Pasteboard::open();
        let types = clipboard.types();
        // The text next to copied files is only their names. The history has the paths.
        if types.iter().any(|kind| kind == types::FILE) {
            return None;
        }
        let text = clipboard.text(types::TEXT).filter(|text| !text.is_empty())?;
        let text = Payload::text(&text::with_unix_lines(text));
        Some(iter::once(text).chain(types::marks(&types)).collect())
    }))
}

pub fn write(payloads: &[Payload]) -> Result<()> {
    autoreleasepool(|_| {
        let items = items(payloads);
        let Some(first) = items.first() else {
            return Ok(());
        };
        for mark in [types::OWN, types::SOURCE] {
            first.setString_forType(&NSString::from_str(APP_ID), &NSString::from_str(mark));
        }
        if Pasteboard::open().write(&items) { Ok(()) } else { Err(Error::ClipboardBusy) }
    })
}

/// Files are one item each, like Finder writes them. Everything else is one item together.
fn items(payloads: &[Payload]) -> Vec<Retained<NSPasteboardItem>> {
    let files = payloads.iter().find(|payload| payload.format == Format::Files).and_then(Payload::as_str);
    if let Some(files) = files {
        return files.lines().map(file).collect();
    }
    let contents: Vec<_> = payloads.iter().filter_map(types::to_write).collect();
    if contents.is_empty() {
        return Vec::new();
    }
    let item = NSPasteboardItem::new();
    for (kind, content) in contents {
        item.setData_forType(&NSData::with_bytes(&content), &NSString::from_str(kind));
    }
    vec![item]
}

fn file(path: &str) -> Retained<NSPasteboardItem> {
    let item = NSPasteboardItem::new();
    let path = NSString::from_str(path);
    if let Some(address) = NSURL::fileURLWithPath(&path).absoluteString() {
        item.setString_forType(&address, &NSString::from_str(types::FILE));
    }
    // For programs that take no files, such as text editors.
    item.setString_forType(&path, &NSString::from_str(types::TEXT));
    item
}
