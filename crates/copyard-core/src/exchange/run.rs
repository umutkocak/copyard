//! Bringing the clips of a [`Source`] into the history.
//!
//! Clips are read one by one and stored by the hundreds. In between, several threads do what
//! takes long: recognising them, decoding images and making thumbnails. The store is only
//! busy for moments, so new copies get in between.

use std::{
    collections::VecDeque,
    num::NonZero,
    ops::ControlFlow,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use super::{Error, Item, Picture, Result, Source, formats, rtf};
use crate::{
    Format, ImportId, Millis, Payload, Store,
    store::{Arrived, NewFolder, Newcomer, Prepared, Preparer, SkipReason, StoreError},
    transform::Transform,
};

/// So many clips are stored at once, or fewer if they are large.
const BATCH: usize = 200;
const BATCH_BYTES: usize = 48 << 20;

/// More threads would only make the computer slow for whoever uses it.
const MAX_THREADS: usize = 4;

/// Where prepared clips go: a store, or the thread that has it.
pub trait Writer {
    fn start(&mut self, source: &str, folders: Vec<NewFolder>) -> Result<ImportId>;
    fn write(&mut self, import: ImportId, clips: Vec<Prepared>) -> Result<Arrived>;
}

/// A store and the time of the import.
impl Writer for (&mut Store, Millis) {
    fn start(&mut self, source: &str, folders: Vec<NewFolder>) -> Result<ImportId> {
        Ok(self.0.start_import(source, &folders, self.1)?)
    }

    fn write(&mut self, import: ImportId, clips: Vec<Prepared>) -> Result<Arrived> {
        Ok(self.0.take_over(import, &clips)?)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub done: u64,
    pub total: u64,
}

/// Clips that stayed behind, by reason.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Skipped {
    pub empty: usize,
    /// The user turned this type off.
    pub type_off: usize,
    pub too_large: usize,
    /// They look like passwords and the user does not want to keep those.
    pub secret: usize,
    pub broken: usize,
}

impl Skipped {
    pub fn all(&self) -> usize {
        self.empty + self.type_off + self.too_large + self.secret + self.broken
    }

    fn count(&mut self, reason: SkipReason) {
        match reason {
            SkipReason::Empty => self.empty += 1,
            SkipReason::TypeOff => self.type_off += 1,
            SkipReason::TooLarge => self.too_large += 1,
            SkipReason::Secret => self.secret += 1,
        }
    }
}

/// How an import ended.
#[derive(Debug)]
pub enum End {
    Finished,
    /// The user stopped it. What came in until then stays.
    Stopped,
    /// The rest could not be read or stored.
    Failed(Error),
}

/// What an import brought.
#[derive(Debug)]
pub struct Outcome {
    /// For [`Store::remove_import`].
    pub import: ImportId,
    pub added: usize,
    /// They were in the history already.
    pub known: usize,
    pub skipped: Skipped,
    pub end: End,
}

/// Brings everything in. An error means that nothing came in; what goes wrong later is in
/// [`Outcome::end`].
///
/// `now` is the time for clips that have none, and no clip gets a later one.
pub fn run(
    source: &mut dyn Source,
    writer: &mut dyn Writer,
    preparer: &Preparer,
    now: Millis,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(Progress),
) -> Result<Outcome> {
    let found = source.found()?;
    let folders = source.folders()?;
    let import = writer.start(found.app.name(), folders)?;
    let mut state = State {
        writer,
        preparer,
        now,
        batch: Vec::new(),
        bytes: 0,
        progress: Progress { done: 0, total: found.clips },
        report: progress,
        outcome: Outcome { import, added: 0, known: 0, skipped: Skipped::default(), end: End::Finished },
    };
    (state.report)(state.progress);

    let mut problem = None;
    let read = source.clips(&mut |item| {
        if stop.load(Ordering::Relaxed) {
            state.outcome.end = End::Stopped;
            return ControlFlow::Break(());
        }
        match state.take(item) {
            Ok(()) => ControlFlow::Continue(()),
            Err(error) => {
                problem = Some(error);
                ControlFlow::Break(())
            }
        }
    });
    let ended = match problem {
        Some(error) => Err(error),
        // Clips that were read before something broke are still good.
        None => state.flush().and(read),
    };
    if let Err(error) = ended {
        state.outcome.end = End::Failed(error);
    }
    Ok(state.outcome)
}

struct State<'a> {
    writer: &'a mut dyn Writer,
    preparer: &'a Preparer,
    now: Millis,
    batch: Vec<(Newcomer, Option<Picture>)>,
    bytes: usize,
    progress: Progress,
    report: &'a mut dyn FnMut(Progress),
    outcome: Outcome,
}

impl State<'_> {
    fn take(&mut self, item: Item) -> Result<()> {
        self.progress.done += 1;
        match item {
            Item::Clip(clip, picture) => {
                self.bytes += clip.capture.payloads.iter().map(|payload| payload.data.len()).sum::<usize>();
                self.bytes += picture.as_ref().map_or(0, |picture| match picture {
                    Picture::Bitmap(data) | Picture::File(data) => data.len(),
                });
                self.batch.push((*clip, picture));
            }
            Item::Broken => self.outcome.skipped.broken += 1,
            Item::TooLarge => self.outcome.skipped.too_large += 1,
        }
        if self.batch.len() >= BATCH || self.bytes >= BATCH_BYTES {
            self.flush()?;
        }
        Ok(())
    }

    fn flush(&mut self) -> Result<()> {
        self.bytes = 0;
        let batch = std::mem::take(&mut self.batch);
        if batch.is_empty() {
            return Ok(());
        }
        let mut prepared = Vec::with_capacity(batch.len());
        for clip in prepare(batch, self.preparer, self.now) {
            match clip {
                Ok(Ok(clip)) => prepared.push(clip),
                Ok(Err(reason)) => self.outcome.skipped.count(reason),
                Err(StoreError::Image(_)) => self.outcome.skipped.broken += 1,
                Err(error) => return Err(error.into()),
            }
        }
        let arrived = self.writer.write(self.outcome.import, prepared)?;
        self.outcome.added += arrived.added;
        self.outcome.known += arrived.known;
        self.progress.total = self.progress.total.max(self.progress.done);
        (self.report)(self.progress);
        Ok(())
    }
}

type Ready = std::result::Result<std::result::Result<Prepared, SkipReason>, StoreError>;

/// Prepares clips on several threads and returns them in the order they came in.
fn prepare(batch: Vec<(Newcomer, Option<Picture>)>, preparer: &Preparer, now: Millis) -> Vec<Ready> {
    let threads = thread::available_parallelism().map_or(1, NonZero::get).div_ceil(2).min(MAX_THREADS);
    let mut ready: Vec<Option<Ready>> = Vec::new();
    ready.resize_with(batch.len(), || None);
    let work: Mutex<VecDeque<_>> = Mutex::new(batch.into_iter().zip(&mut ready).collect());
    let next = || work.lock().unwrap_or_else(PoisonError::into_inner).pop_front();
    thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                while let Some(((clip, picture), place)) = next() {
                    *place = Some(complete(clip, picture, now).and_then(|clip| preparer.prepare(clip)));
                }
            });
        }
    });
    drop(work);
    ready.into_iter().flatten().collect()
}

/// Turns what a source found into what the clipboard would have offered.
fn complete(
    mut clip: Newcomer,
    picture: Option<Picture>,
    now: Millis,
) -> std::result::Result<Newcomer, StoreError> {
    let capture = &mut clip.capture;
    capture.at = if capture.at > 0 { capture.at.min(now) } else { now };
    clip.used_at = clip.used_at.map(|at| at.min(now));
    if let Some(picture) = picture {
        match formats::png(picture) {
            Ok(png) => capture.payloads.push(Payload::new(Format::Png, png)),
            // The text next to a damaged image is still good.
            Err(_) if !capture.payloads.is_empty() => {}
            Err(error) => return Err(error.into()),
        }
    }
    let is_there = |format: &Format| capture.payload(format).is_some_and(|payload| !payload.data.is_empty());
    if ![Format::Text, Format::Files].iter().any(is_there) {
        let text = capture.payloads.iter().find_map(|payload| match payload.format {
            Format::Html => Transform::HtmlToText.apply(&String::from_utf8_lossy(&payload.data)).ok(),
            Format::Rtf => Some(rtf::to_text(&payload.data)),
            _ => None,
        });
        if let Some(text) = text.filter(|text| !text.trim().is_empty()) {
            capture.payloads.insert(0, Payload::text(&text));
        }
    }
    Ok(clip)
}
