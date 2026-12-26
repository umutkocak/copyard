//! The Windows clipboard.

mod access;
pub(super) mod cf_html;
mod dib;
mod read;
mod write;

use std::{
    cell::Cell,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use copyard_core::{Millis, SourceApp, page, time};
use windows::{
    Win32::{
        Foundation::LRESULT,
        System::DataExchange::{
            AddClipboardFormatListener, GetClipboardOwner, IsClipboardFormatAvailable,
            RegisterClipboardFormatW,
        },
        UI::WindowsAndMessaging::{GetForegroundWindow, KillTimer, SetTimer, WM_CLIPBOARDUPDATE, WM_TIMER},
    },
    core::{PCWSTR, w},
};

use self::access::Clipboard;
pub(super) use self::{
    access::Memory,
    write::{bitmap, files_memory, prepare, wide_text},
};
pub use self::{
    access::{is_allowed, wait_for_readers},
    read::plain_text,
    write::write,
};
use super::{
    apps,
    message_window::{Kind, MessageWindow, WindowId},
    process,
};
use crate::{
    Result,
    clipboard::{Event, WatchOptions},
};

/// The time a program gets to finish before its copy is read. The Snipping Tool and Office
/// are still busy with the clipboard when Windows announces their copy.
const SETTLE: Duration = Duration::from_millis(40);
/// A program that keeps changing the clipboard cannot put off the reading for longer.
const LONGEST_SETTLE: Duration = Duration::from_millis(200);
/// How long to try when another program has the clipboard open.
const PATIENCE: Duration = Duration::from_millis(1500);
/// After that, Copyard looks again this often and gives up after this time. A program that
/// makes every format of a large table takes seconds.
const LOOK_AGAIN: Duration = Duration::from_millis(250);
const GIVE_UP: Duration = Duration::from_secs(60);

const TIMER: usize = 1;

/// Formats that have a name instead of a fixed number.
pub(super) struct Names {
    html: u32,
    rtf: u32,
    pub(super) png: u32,
    /// Copyard adds this to what it writes. The sequence number of the clipboard would not do
    /// to recognise that again: Windows raises it once more after the clipboard is closed.
    own: u32,
    /// These say that a copy is not for clipboard managers.
    exclude: u32,
    viewer_ignore: u32,
    /// Holds a number; zero means the copy does not belong into a history.
    include: u32,
    /// Chromium and the browsers made from it write the address of the page here.
    page: u32,
}

impl Names {
    pub(super) fn register() -> Names {
        let register = |name: PCWSTR| unsafe { RegisterClipboardFormatW(name) };
        Names {
            html: register(w!("HTML Format")),
            rtf: register(w!("Rich Text Format")),
            png: register(w!("PNG")),
            own: register(w!("Copyard Clip")),
            exclude: register(w!("ExcludeClipboardContentFromMonitorProcessing")),
            viewer_ignore: register(w!("Clipboard Viewer Ignore")),
            include: register(w!("CanIncludeInClipboardHistory")),
            page: register(w!("Chromium internal source URL")),
        }
    }
}

pub struct Watcher {
    options: Arc<Mutex<WatchOptions>>,
    _window: MessageWindow,
}

impl Watcher {
    pub fn start(options: WatchOptions, on_event: impl Fn(Event) + Send + 'static) -> Result<Watcher> {
        let options = Arc::new(Mutex::new(options));
        let shared = options.clone();
        let window = MessageWindow::spawn("copyard-clipboard", Kind::MessageOnly, move |window| {
            unsafe { AddClipboardFormatListener(window.hwnd())? };
            let listener = Listener {
                window,
                options: shared,
                names: Names::register(),
                pending: Cell::new(None),
                on_event: Box::new(on_event),
            };
            Ok(move |message, _, _| listener.handle(message))
        })?;
        Ok(Watcher { options, _window: window })
    }

    pub fn set_options(&self, options: WatchOptions) {
        *self.options.lock().unwrap_or_else(PoisonError::into_inner) = options;
    }
}

/// A copy that was announced but not read yet.
#[derive(Clone, Copy)]
struct Pending {
    since: Instant,
    at: Millis,
    /// The window in front when the first announcement came.
    foreground: WindowId,
    /// It should have been read, but another program had the clipboard open.
    is_late: bool,
}

struct Listener {
    window: WindowId,
    options: Arc<Mutex<WatchOptions>>,
    names: Names,
    pending: Cell<Option<Pending>>,
    on_event: Box<dyn Fn(Event)>,
}

impl Listener {
    fn handle(&self, message: u32) -> Option<LRESULT> {
        match message {
            WM_CLIPBOARDUPDATE => self.schedule(),
            WM_TIMER => self.read_pending(),
            _ => return None,
        }
        Some(LRESULT(0))
    }

    /// Starts the wait for the copy to settle, again for each further change.
    fn schedule(&self) {
        if self.options().paused {
            if !self.is_own() {
                (self.on_event)(Event::Private);
            }
            return;
        }
        let pending = self.pending.get().filter(|pending| !pending.is_late);
        let pending = pending.unwrap_or_else(|| Pending {
            since: Instant::now(),
            at: time::now(),
            foreground: WindowId::new(unsafe { GetForegroundWindow() }),
            is_late: false,
        });
        self.pending.set(Some(pending));
        let rest = LONGEST_SETTLE.saturating_sub(pending.since.elapsed());
        if !self.wait(SETTLE.min(rest)) {
            self.read_pending();
        }
    }

    /// Nobody announces it when the other program is done with the clipboard.
    fn read_later(&self, pending: Pending) {
        if pending.since.elapsed() > GIVE_UP {
            log::warn!("a copy could not be read, the clipboard stayed in use");
            return;
        }
        self.pending.set(Some(Pending { is_late: true, ..pending }));
        self.wait(LOOK_AGAIN);
    }

    fn wait(&self, time: Duration) -> bool {
        let time = time.as_millis() as u32;
        unsafe { SetTimer(Some(self.window.hwnd()), TIMER, time, None) != 0 }
    }

    fn read_pending(&self) {
        unsafe {
            let _ = KillTimer(Some(self.window.hwnd()), TIMER);
        }
        let Some(pending) = self.pending.take() else {
            return;
        };
        if let Some(event) = self.read(pending) {
            (self.on_event)(event);
        }
    }

    /// Whether Copyard put it there itself. The clipboard need not be opened for that.
    fn is_own(&self) -> bool {
        unsafe { IsClipboardFormatAvailable(self.names.own) }.is_ok()
    }

    fn options(&self) -> WatchOptions {
        self.options.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn read(&self, pending: Pending) -> Option<Event> {
        let options = self.options();
        // Asked before opening the clipboard: the app Copyard pastes into may need it now.
        if options.paused || self.is_own() {
            return None;
        }
        let Ok(clipboard) = Clipboard::open(self.window.hwnd(), PATIENCE) else {
            self.read_later(pending);
            return None;
        };
        let offered = clipboard.formats();
        if offered.contains(&self.names.own) {
            return None;
        }
        let source = match source_process(pending.foreground) {
            Some(id) if id == std::process::id() => return None,
            Some(id) => apps::of_process(id),
            None => None,
        };
        let page = offered
            .contains(&self.names.page)
            .then(|| clipboard.read(self.names.page, read::address))
            .flatten();
        if is_ignored(&options, source.as_ref())
            || self.is_private(&options, &clipboard, &offered)
            || options.respect_private && page.as_deref().is_some_and(page::is_vault)
        {
            return Some(Event::Private);
        }
        let contents = read::read(&clipboard, &options, &self.names, &offered, page);
        // Turning a bitmap into a PNG takes a while; other programs should not wait for it.
        drop(clipboard);
        let is_too_large = contents.is_too_large;
        match contents.into_capture(source, pending.at) {
            Some(capture) => Some(Event::Copied(Box::new(capture))),
            None => is_too_large.then_some(Event::TooLarge),
        }
    }

    fn is_private(&self, options: &WatchOptions, clipboard: &Clipboard, offered: &[u32]) -> bool {
        let names = &self.names;
        options.respect_private
            && (offered.contains(&names.exclude)
                || offered.contains(&names.viewer_ignore)
                || offered.contains(&names.include)
                    && !clipboard
                        .read(names.include, |data| data.iter().any(|byte| *byte != 0))
                        .unwrap_or(false))
    }
}

fn is_ignored(options: &WatchOptions, source: Option<&SourceApp>) -> bool {
    source.is_some_and(|source| options.ignored_apps.contains(&source.key))
}

/// The process a copy came from: the one that owns the clipboard, or else the one in front.
fn source_process(foreground: WindowId) -> Option<u32> {
    unsafe { GetClipboardOwner() }
        .ok()
        .and_then(process::id_of_window)
        .filter(|id| !acts_for_others(*id))
        .or_else(|| apps::process_behind(foreground.hwnd()))
}

/// Parts of Windows that put things on the clipboard on behalf of the app in front.
fn acts_for_others(process: u32) -> bool {
    const HELPERS: [&str; 5] =
        ["applicationframehost.exe", "rdpclip.exe", "runtimebroker.exe", "svchost.exe", "textinputhost.exe"];
    apps::program_of(process).is_some_and(|program| HELPERS.contains(&program.as_str()))
}
