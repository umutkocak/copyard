//! Bringing clips in from elsewhere and writing them all into a file, while the app goes on.
//!
//! Reading and preparing happens on a thread of its own. What it brings goes through the
//! clip thread in small portions, so new copies get in between.

use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
};

use copyard_core::{
    Import, ImportId, Millis, Scope, Store,
    exchange::{self, App, Error, Export, Exported, Found, Homes, Outcome, Progress, Ready, Source, Writer},
    settings,
    store::{Arrived, NewFolder, Newcomer, Prepared, Result as StoreResult},
    time,
};
use copyard_platform::{clock, others};
use futures::{channel::oneshot, executor::block_on};
use gpui::{AppContext, AsyncApp, Context, Task, WeakEntity};

use super::{
    Model,
    job::{Job, Report, in_background},
    worker::Worker,
};

/// Where clips are brought in from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// A program that was found on this computer.
    Program(App, PathBuf),
    /// A file or folder the user chose.
    Chosen(PathBuf),
}

/// What came in or goes out at the moment, or did a moment ago.
#[derive(Default)]
pub struct Exchange {
    /// `None` until somebody looked.
    pub found: Option<Vec<Found>>,
    pub import: Option<(Origin, Job<Outcome>)>,
    pub export: Option<(PathBuf, Job<Exported>)>,
    /// This import is being taken out again.
    pub leaving: Option<ImportId>,
    looking: Option<Task<()>>,
}

impl Exchange {
    pub fn is_importing(&self) -> bool {
        self.import.as_ref().is_some_and(|(_, job)| job.is_running())
    }

    pub fn is_exporting(&self) -> bool {
        self.export.as_ref().is_some_and(|(_, job)| job.is_running())
    }

    pub fn stop_import(&self) {
        if let Some((_, job)) = &self.import {
            job.stop();
        }
    }

    pub fn stop_export(&self) {
        if let Some((_, job)) = &self.export {
            job.stop();
        }
    }

    /// Forgets how the last work ended. Work that goes on stays.
    fn clear_results(&mut self) {
        self.import.take_if(|(_, job)| !job.is_running());
        self.export.take_if(|(_, job)| !job.is_running());
    }
}

impl Model {
    pub fn exchange(&self) -> &Exchange {
        &self.exchange
    }

    #[cfg(feature = "snapshots")]
    pub fn exchange_mut(&mut self) -> &mut Exchange {
        &mut self.exchange
    }

    /// Looks for the clips of other programs. What an earlier import or export said is out
    /// of date by now and goes away.
    pub fn look_for_clips(&mut self, cx: &mut Context<Self>) {
        self.exchange.clear_results();
        // Tests and pictures have no settings file, and must not look around on this computer.
        if self.saving.is_none() {
            return;
        }
        let looked = cx.background_spawn(async { look_around() });
        self.exchange.looking = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let found = looked.await;
            let _ = this.update(cx, |this, cx| {
                this.exchange.found = Some(found);
                cx.notify();
            });
        }));
    }

    /// Earlier imports that still have clips here, the latest first.
    pub fn imports(&mut self, cx: &mut Context<Self>) -> Vec<Import> {
        self.read(self.reader.imports(), cx)
    }

    /// Brings in everything `from` has. Does nothing while another import is running.
    pub fn bring_in(&mut self, from: Origin, cx: &mut Context<Self>) {
        if self.exchange.is_importing() {
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let progress = Progress::default();
        self.exchange.import = Some((from.clone(), Job::Running { progress, stop: stop.clone() }));
        cx.notify();
        let (worker, capture) = (self.worker.clone(), self.settings.capture.clone());
        let work = move |report: &mut dyn FnMut(Progress)| import(&from, worker, capture, &stop, report);
        in_background("import", work, cx, |this, report, cx| {
            let Some((_, job)) = &mut this.exchange.import else { return };
            let came_in = matches!(report, Report::End(Ok(_)));
            job.hear(report);
            if came_in {
                this.look_again(cx);
            }
            cx.notify();
        });
    }

    /// Reads the history again after many clips came in, or another program added some.
    pub fn look_again(&mut self, cx: &mut Context<Self>) {
        self.clips_changed(cx);
        self.learn_from_history(cx);
    }

    /// Takes out what an import brought. The clips can be brought back for a while like every
    /// deleted one, but nothing in the interface does so.
    pub fn take_out(&mut self, import: ImportId, cx: &mut Context<Self>) {
        self.exchange.leaving = Some(import);
        cx.notify();
        let removed = self.change(move |store| store.remove_import(import, time::now()), cx);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let removed = removed.await;
            let _ = this.update(cx, |this, cx| {
                this.exchange.leaving = None;
                if removed.is_some() {
                    this.exchange.clear_result_of(import);
                    this.learn_from_history(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Writes the whole history into a ZIP file.
    pub fn export(&mut self, path: PathBuf, secrets: bool, cx: &mut Context<Self>) {
        let Some(dir) = self.reader.dir().filter(|_| !self.exchange.is_exporting()) else { return };
        let stop = Arc::new(AtomicBool::new(false));
        let progress = Progress::default();
        self.exchange.export = Some((path.clone(), Job::Running { progress, stop: stop.clone() }));
        cx.notify();
        let offset_minutes = clock::utc_offset_minutes_at(time::now());
        let options = Export { scope: Scope::All, secrets, offset_minutes };
        let work = move |report: &mut dyn FnMut(Progress)| {
            exchange::export(&Store::open_reader(&dir)?, &path, &options, &stop, report)
        };
        in_background("export", work, cx, |this, report, cx| {
            if matches!(report, Report::End(Err(Error::Stopped))) {
                this.exchange.export = None;
            } else if let Some((_, job)) = &mut this.exchange.export {
                job.hear(report);
            }
            cx.notify();
        });
    }
}

impl Exchange {
    fn clear_result_of(&mut self, import: ImportId) {
        self.import.take_if(|(_, job)| matches!(job, Job::Done(outcome) if outcome.import == import));
    }
}

fn look_around() -> Vec<Found> {
    let mut found = exchange::find(&Homes { ditto: others::ditto_database(), ..Homes::here() });
    match windows_history().and_then(|history| history.found()) {
        Ok(history) if history.clips > 0 => found.push(history),
        Ok(_) => {}
        Err(error) => log::info!("the clipboard history of the system cannot be read: {error}"),
    }
    found
}

fn windows_history() -> exchange::Result<Ready> {
    let clips = others::clipboard_history().map_err(io::Error::other)?;
    Ok(Ready { app: App::WindowsHistory, clips: clips.into_iter().map(Newcomer::new).collect() })
}

fn open(from: &Origin) -> exchange::Result<Box<dyn Source>> {
    match from {
        Origin::Program(App::WindowsHistory, _) => Ok(Box::new(windows_history()?)),
        Origin::Program(app, path) => exchange::open(*app, path),
        Origin::Chosen(path) => exchange::recognise(path),
    }
}

fn import(
    from: &Origin,
    worker: Worker,
    capture: settings::Capture,
    stop: &AtomicBool,
    report: &mut dyn FnMut(Progress),
) -> exchange::Result<Outcome> {
    let mut source = open(from)?;
    let now = time::now();
    let preparer = wait(worker.run(move |store| Ok(store.preparer(&capture))))?;
    exchange::run(&mut *source, &mut ClipThread { worker, now }, &preparer, now, stop, report)
}

/// Stores clips through the thread that has the store.
struct ClipThread {
    worker: Worker,
    now: Millis,
}

impl Writer for ClipThread {
    fn start(&mut self, source: &str, folders: Vec<NewFolder>) -> exchange::Result<ImportId> {
        let (source, now) = (source.to_owned(), self.now);
        wait(self.worker.run(move |store| store.start_import(&source, &folders, now)))
    }

    fn write(&mut self, import: ImportId, clips: Vec<Prepared>) -> exchange::Result<Arrived> {
        wait(self.worker.run(move |store| store.take_over(import, &clips)))
    }
}

fn wait<R>(result: oneshot::Receiver<StoreResult<R>>) -> exchange::Result<R> {
    // The clip thread only goes away when Copyard quits.
    Ok(block_on(result).map_err(|_| Error::Stopped)??)
}

/// A folder to offer for a new file: the documents, or the one everything of the user is in.
pub fn documents() -> PathBuf {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    let home = home.map(PathBuf::from).unwrap_or_default();
    let documents = home.join("Documents");
    if Path::is_dir(&documents) { documents } else { home }
}

#[cfg(all(test, feature = "snapshots"))]
mod tests {
    use std::fs;

    use copyard_core::settings::Settings;

    use super::{
        super::{lent::Lent, tests::Folder},
        *,
    };

    #[test]
    fn a_folder_comes_in_through_the_clip_thread_and_leaves_as_a_file() {
        let dir = std::env::temp_dir().join(format!("copyard-exchange-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let _folder = Folder(dir.clone());
        let notes = dir.join("notes");
        fs::create_dir_all(&notes).unwrap();
        for number in 0..450 {
            fs::write(notes.join(format!("{number}.txt")), format!("note number {number}")).unwrap();
        }
        let store = Store::open(&dir.join("clips")).unwrap();
        let lent = Lent::new(dir.join("lent"));
        let (worker, _events) = Worker::start(store, Settings::default(), lent, |_| None).unwrap();
        let mut seen = Vec::new();
        let outcome = import(
            &Origin::Chosen(notes),
            worker.clone(),
            settings::Capture::default(),
            &AtomicBool::new(false),
            &mut |progress| seen.push(progress.done),
        )
        .unwrap();
        assert_eq!((outcome.added, outcome.known, outcome.skipped.all()), (450, 0, 0));
        assert_eq!(seen, [0, 200, 400, 450]);

        let reader = Store::open_reader(&dir.join("clips")).unwrap();
        // The folder for temporary files has two names on macOS.
        let real = |path: PathBuf| path.canonicalize().unwrap();
        assert_eq!(reader.dir().map(real), Some(real(dir.join("clips"))));
        let options = Export { scope: Scope::All, secrets: false, offset_minutes: 0 };
        let zip = dir.join("all.zip");
        let exported =
            exchange::export(&reader, &zip, &options, &AtomicBool::new(false), &mut |_| {}).unwrap();
        assert_eq!(exported.clips, 450);
        assert!(zip.is_file());

        let removed = wait(worker.run(move |store| store.remove_import(outcome.import, time::now())));
        assert_eq!(removed.unwrap(), 450);
    }
}
