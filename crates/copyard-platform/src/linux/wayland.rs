//! The clipboard of a Wayland compositor, through the data control protocols.

use std::{
    io::{ErrorKind, Read},
    mem,
    sync::{Arc, Mutex, PoisonError},
    thread,
    time::Duration,
};

use wl_clipboard_rs::{
    copy::{self, MimeSource, MimeType},
    paste::{self, Seat},
    utils,
    watch::{self, CancelHandle, ClipboardEvent, ClipboardType, Offer},
};

use super::{
    clip::Offered,
    poll,
    unix::capture::{self, Source},
};
use crate::{
    Error, Result,
    clipboard::{Event, WatchOptions},
};

/// How long a program may take for one answer, or for one piece of it.
const PATIENCE: Duration = Duration::from_secs(3);
const PIECE: usize = 64 << 10;

pub fn has_data_control() -> bool {
    match utils::is_primary_selection_supported() {
        Ok(_) => true,
        Err(error) => {
            log::info!("the compositor keeps the clipboard to itself: {error}");
            false
        }
    }
}

pub struct Watcher {
    options: Arc<Mutex<WatchOptions>>,
    running: CancelHandle,
}

impl Watcher {
    pub fn start(options: WatchOptions, on_event: impl Fn(Event) + Send + 'static) -> Result<Watcher> {
        let mut clipboard = watch::Watcher::new(ClipboardType::Regular, Seat::Unspecified).map_err(failed)?;
        let running = clipboard.cancel_handle();
        let options = Arc::new(Mutex::new(options));
        let shared = options.clone();
        thread::Builder::new()
            .name("copyard-clipboard".to_owned())
            .spawn(move || {
                if let Err(error) = run(&mut clipboard, &shared, &on_event) {
                    log::error!("the clipboard is no longer watched: {error}");
                }
            })
            .map_err(failed)?;
        Ok(Watcher { options, running })
    }

    pub fn set_options(&self, options: WatchOptions) {
        *self.options.lock().unwrap_or_else(PoisonError::into_inner) = options;
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        self.running.cancel();
    }
}

fn run(
    clipboard: &mut watch::Watcher,
    options: &Mutex<WatchOptions>,
    on_event: &impl Fn(Event),
) -> std::result::Result<(), paste::Error> {
    // The first event tells what has been on the clipboard all along.
    let mut is_old = true;
    while let Some(change) = clipboard.next_event()? {
        let ClipboardEvent::Changed { mime_types, mut offer, .. } = change else {
            is_old = false;
            continue;
        };
        if mem::take(&mut is_old) {
            continue;
        }
        let options = options.lock().unwrap_or_else(PoisonError::into_inner).clone();
        // Wayland does not tell which program it was.
        let source = Source { offer: mime_types, app: None };
        let event = capture::read(source, &options, &mut |name, max| fetch(&mut offer, name, max));
        event.into_iter().for_each(on_event);
    }
    Ok(())
}

/// The content of one offered type. `None` when it has more than `max_bytes`, or the program
/// does not deliver it.
fn fetch(offer: &mut Offer, name: &str, max_bytes: u64) -> Option<Vec<u8>> {
    let mut pipe = offer.receive(name).ok()?;
    let mut data = Vec::new();
    let mut piece = vec![0; PIECE];
    while poll::readable(&pipe, PATIENCE) {
        match pipe.read(&mut piece) {
            Ok(0) => return Some(data),
            Ok(length) if (data.len() + length) as u64 > max_bytes => return None,
            Ok(length) => data.extend_from_slice(&piece[..length]),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(error) => {
                log::debug!("a copy could not be read: {error}");
                return None;
            }
        }
    }
    log::info!("the program that copied did not answer in time");
    None
}

/// Puts a clip on the clipboard. A thread of the library offers it until something else is
/// copied.
pub fn write(clip: Vec<Offered>) -> Result<()> {
    let sources = clip.into_iter().map(|(name, data)| MimeSource {
        source: copy::Source::Bytes(Box::from(&data[..])),
        mime_type: MimeType::Specific(name.into_owned()),
    });
    let mut options = copy::Options::new();
    // The clip already lists every name for text.
    options.omit_additional_text_mime_types(true);
    options.copy_multi(sources.collect()).map_err(failed)
}

fn failed(error: impl std::fmt::Display) -> Error {
    Error::System(format!("the Wayland clipboard failed: {error}"))
}
