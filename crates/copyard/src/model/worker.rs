//! The one thread that changes the clip database.
//!
//! Captures come in straight from the clipboard watcher and changes from the interface.
//! Both are done in order, away from the interface thread, so a slow disk or a large
//! image never makes the panel stutter.

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, Weak, mpsc},
    thread,
    time::Duration,
};

use copyard_core::{
    Capture, ClipId, ClipRow, Format, Millis, Store, StoreError,
    settings::Settings,
    store::{Ingested, NewClip, Result as StoreResult, SkipReason},
    time,
};
use futures::channel::{mpsc as events, oneshot};

use super::lent::Lent;

/// What the worker tells the interface without being asked.
#[derive(Debug)]
pub enum Event {
    /// Something was copied and is stored now.
    Stored {
        row: ClipRow,
        new: bool,
    },
    /// Something was copied that the store did not take.
    Skipped(SkipReason),
    /// This is on the clipboard now, because the user copied it. `None` when it is not in the
    /// history. Comes in addition to the events above.
    OnClipboard(Option<ClipId>),
    /// The icon of an app is known now, a moment after the first copy from it.
    Icon,
    /// Clips were erased: deleted ones after a while, or old ones to stay within the limits.
    Pruned,
    /// It was remembered which app clips were pasted into.
    Pasted,
    /// Older clips are in their groups now.
    Sorted,
    Failed(StoreError),
}

type Job = Box<dyn FnOnce(&mut Store) + Send>;

enum Message {
    Capture(Box<Capture>),
    PassedBy(Option<SkipReason>),
    Keep(Box<Capture>),
    Save(Box<NewClip>),
    Settings(Box<Settings>),
    Pasted(Vec<ClipId>, copyard_core::SourceApp),
    /// Clips are dragged out, and a program may ask for them as files.
    Dragged,
    Job(Job),
    /// The same for another device. Nobody has to tell that one what it changed.
    JobOfDevice(Job),
    /// The app ends and waits for the answer.
    End(mpsc::Sender<()>),
}

/// Sends work to the thread. Cheap to clone. The thread ends when all clones are gone.
#[derive(Clone)]
pub struct Worker {
    messages: mpsc::Sender<Message>,
    lent: Lent,
    devices: Listener,
}

/// Who tells the other devices that something changed, while there are any.
type Listener = Arc<Mutex<Weak<copyard_sync::Devices>>>;

impl Worker {
    pub fn start(
        store: Store,
        settings: Settings,
        lent: Lent,
        app_icon: impl Fn(&copyard_core::SourceApp) -> Option<Vec<u8>> + Send + 'static,
    ) -> std::io::Result<(Worker, events::UnboundedReceiver<Event>)> {
        let (messages, inbox) = mpsc::channel();
        let (events, receiver) = events::unbounded();
        let devices = Listener::default();
        let mut state = State {
            store,
            settings,
            devices: devices.clone(),
            lent: lent.clone(),
            lent_until: None,
            events,
            app_icon: Box::new(app_icon),
            since_prune: 0,
            tidied: 0,
        };
        // Nobody may see it any more if the last run ended without this, for example in a crash.
        state.clear_history();
        thread::Builder::new().name("clips".into()).spawn(move || state.run(inbox))?;
        Ok((Worker { messages, lent, devices }, receiver))
    }

    /// Without its thread, as if that were busy all the time. Tests of the interface have to go
    /// the same way every time, and a thread comes and goes when it wants.
    #[cfg(all(test, feature = "snapshots"))]
    pub fn without_thread() -> (Worker, events::UnboundedReceiver<Event>) {
        let (messages, inbox) = mpsc::channel();
        let (events, receiver) = events::unbounded();
        // The other ends stay open.
        std::mem::forget((inbox, events));
        (Worker { messages, lent: Lent::new("nowhere".into()), devices: Listener::default() }, receiver)
    }

    /// Stores what is on the clipboard now.
    pub fn capture(&self, capture: Capture) {
        self.send(Message::Capture(Box::new(capture)));
    }

    /// Something is on the clipboard now that is not recorded. The user hears of it when there
    /// is a reason to tell.
    pub fn pass_by(&self, reason: Option<SkipReason>) {
        self.send(Message::PassedBy(reason));
    }

    /// Stores something that never was on the clipboard. Everyone hears of it like of a copy.
    pub fn keep(&self, capture: Capture) {
        self.send(Message::Keep(Box::new(capture)));
    }

    /// The same for a text that may have a title and a folder.
    pub fn save(&self, clip: NewClip) {
        self.send(Message::Save(Box::new(clip)));
    }

    pub fn set_settings(&self, settings: Settings) {
        self.send(Message::Settings(Box::new(settings)));
    }

    /// Clips were pasted into an app.
    pub fn pasted(&self, clips: Vec<ClipId>, into: copyard_core::SourceApp) {
        self.send(Message::Pasted(clips, into));
    }

    /// Writes the picture of a clip to a file for an image viewer. Nothing else erases clips
    /// meanwhile, so no file is left without its clip.
    pub fn open_picture(&self, clip: ClipId) -> oneshot::Receiver<StoreResult<PathBuf>> {
        let lent = self.lent.clone();
        self.run(move |store| {
            let formats = store.payloads(clip)?;
            let png = formats.iter().find(|payload| payload.format == Format::Png);
            Ok(lent.write_picture(clip, &png.ok_or(StoreError::Missing)?.data)?)
        })
    }

    /// Where the files of a drag that begins now are made. They stay for a day.
    pub fn drag_folder(&self) -> PathBuf {
        self.send(Message::Dragged);
        self.lent.drag_folder()
    }

    /// Runs `job` on the store and hands back what it returns.
    pub fn run<R: Send + 'static>(
        &self,
        job: impl FnOnce(&mut Store) -> StoreResult<R> + Send + 'static,
    ) -> oneshot::Receiver<StoreResult<R>> {
        let (reply, result) = oneshot::channel();
        self.send(Message::Job(Box::new(move |store| {
            // The interface may have lost interest in the answer.
            let _ = reply.send(job(store));
        })));
        result
    }

    /// Runs what another device wants to read or change.
    pub fn run_for_device(&self, job: Job) {
        self.send(Message::JobOfDevice(job));
    }

    /// Tells `devices` about changes from now on, until it is gone.
    pub fn tell_devices(&self, devices: &Arc<copyard_sync::Devices>) {
        *self.devices.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Arc::downgrade(devices);
    }

    /// Does what is left to do before the process ends. The system does not wait for long when
    /// it shuts down, so this does not either.
    pub fn end(&self) {
        let (done, wait) = mpsc::channel();
        self.send(Message::End(done));
        if wait.recv_timeout(TIME_TO_END).is_err() {
            log::warn!("the clip thread was not ready in time");
        }
    }

    fn send(&self, message: Message) {
        if self.messages.send(message).is_err() {
            log::error!("the clip thread is gone");
        }
    }
}

struct State {
    store: Store,
    settings: Settings,
    devices: Listener,
    lent: Lent,
    /// When files have to go that were dragged out.
    lent_until: Option<Millis>,
    events: events::UnboundedSender<Event>,
    app_icon: AppIcon,
    since_prune: u32,
    /// When the limits were last checked.
    tidied: Millis,
}

/// Reads the icon of an app from the system, as PNG.
type AppIcon = Box<dyn Fn(&copyard_core::SourceApp) -> Option<Vec<u8>> + Send>;

/// Limits are checked again after this many new clips.
const PRUNE_EVERY: u32 = 50;

/// Deleted clips can be brought back for this long.
pub const UNDO_TIME: Millis = 10 * 60 * 1000;

/// Files that were dragged out stay this long. The program may read them long after the drop, for
/// example when the message is sent that they were dropped on.
const LENT_TIME: Millis = 24 * 60 * MINUTE;

const MINUTE: Millis = 60 * 1000;

/// Windows ends programs that need more than five seconds.
const TIME_TO_END: Duration = Duration::from_secs(3);

impl State {
    fn run(mut self, inbox: mpsc::Receiver<Message>) {
        self.erase_cleared();
        self.clear_lent();
        self.tidy();
        loop {
            let message = match (self.sort_some(), self.next_tidy()) {
                // There is more to sort. Nobody waits for that, so whatever comes goes first.
                (true, _) => match inbox.try_recv() {
                    Ok(message) => Ok(message),
                    Err(mpsc::TryRecvError::Empty) => continue,
                    Err(mpsc::TryRecvError::Disconnected) => Err(mpsc::RecvTimeoutError::Disconnected),
                },
                (false, None) => inbox.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected),
                (false, Some(due)) => inbox.recv_timeout(patience(due, self.tidied, time::now())),
            };
            match message {
                Ok(message) => self.handle(message),
                Err(mpsc::RecvTimeoutError::Timeout) => self.tidy(),
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn handle(&mut self, message: Message) {
        match message {
            Message::Capture(capture) => {
                let clip = self.ingest(&capture);
                self.tell(Event::OnClipboard(clip));
                self.tidy_sometimes();
            }
            Message::PassedBy(reason) => {
                if let Some(reason) = reason {
                    self.tell(Event::Skipped(reason));
                }
                self.tell(Event::OnClipboard(None));
            }
            Message::Keep(capture) => {
                self.ingest(&capture);
                self.tidy_sometimes();
            }
            Message::Save(clip) => {
                // Assistants ask the file of the settings, and it can be behind for a moment.
                let assistants = &self.settings.assistants;
                if clip.assistant.is_some() && !(assistants.allowed && assistants.can_save) {
                    return;
                }
                let stored = self.store.save(&clip, &self.settings);
                self.report(stored);
                self.tidy_sometimes();
            }
            Message::Settings(settings) => {
                let limits_changed = settings.history != self.settings.history;
                self.settings = *settings;
                if limits_changed {
                    self.tidy();
                }
            }
            Message::Pasted(clips, into) => self.note_pastes(&clips, &into),
            Message::Dragged => {
                self.lent_until.get_or_insert(time::now() + LENT_TIME);
            }
            Message::Job(job) => job(&mut self.store),
            Message::JobOfDevice(job) => {
                job(&mut self.store);
                // It may have brought a clip.
                self.since_prune += 1;
                return self.tidy_sometimes();
            }
            Message::End(done) => {
                self.clear_history();
                self.erase_cleared();
                self.clear_lent();
                let _ = done.send(());
            }
        }
        let devices = self.devices.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).upgrade();
        if let Some(devices) = devices {
            devices.changed();
        }
    }

    /// Clears the history if the user wants that whenever Copyard quits.
    fn clear_history(&mut self) {
        if self.settings.history.clear_on_quit
            && let Err(error) = self.store.clear_quietly(time::now())
        {
            log::error!("the history was not cleared: {error}");
        }
    }

    /// Erases at once what was cleared that way, because nobody can bring it back.
    fn erase_cleared(&mut self) {
        if self.settings.history.clear_on_quit {
            self.purge(Millis::MAX);
        }
    }

    /// Removes the files that nobody needs before the next start.
    fn clear_lent(&self) {
        let all = self.settings.history.clear_on_quit;
        self.lent.clear(if all { Millis::MAX } else { time::now() - LENT_TIME });
    }

    /// When something has to be erased although nothing new was copied. Deleted clips and
    /// passwords have their minute, for clips that are too many days old any hour will do.
    fn next_tidy(&self) -> Option<Millis> {
        let limits = &self.settings.history;
        let deleted = self.store.first_deleted().ok().flatten().map(|at| at + UNDO_TIME + 1);
        let secret = self.store.next_secret_due(limits).ok().flatten();
        let days = (limits.max_days > 0).then_some(self.tidied + 60 * MINUTE);
        [deleted, secret, days, self.lent_until].into_iter().flatten().min()
    }

    fn tell(&self, event: Event) {
        let _ = self.events.unbounded_send(event);
    }

    /// Finds out what some clips are about. Returns whether there may be more of them.
    fn sort_some(&mut self) -> bool {
        const SOME: usize = 100;
        if !self.settings.smart.topics {
            return false;
        }
        match self.store.sort_by_topic(SOME) {
            Ok((clips, has_topics)) => {
                if has_topics {
                    self.tell(Event::Sorted);
                }
                clips == SOME
            }
            Err(error) => {
                log::warn!("the clips were not sorted into groups: {error}");
                false
            }
        }
    }

    fn ingest(&mut self, capture: &Capture) -> Option<ClipId> {
        let stored = self.store.ingest(capture, &self.settings.capture);
        // Before anyone hears of the clip, so that it is in its group at once.
        if self.settings.smart.topics
            && let Err(error) = self.store.sort_by_topic(1)
        {
            log::warn!("the clip was not sorted into a group: {error}");
        }
        let clip = self.report(stored);
        if let Some(source) = &capture.source {
            self.remember_icon(source);
        }
        clip
    }

    /// Tells what became of a clip, and returns it if it was stored.
    fn report(&mut self, stored: StoreResult<Ingested>) -> Option<ClipId> {
        let (clip, event) = match stored {
            Ok(Ingested::Added(row)) => {
                self.since_prune += 1;
                (Some(row.id), Event::Stored { row, new: true })
            }
            Ok(Ingested::Bumped(row)) => (Some(row.id), Event::Stored { row, new: false }),
            Ok(Ingested::Skipped(reason)) => (None, Event::Skipped(reason)),
            Err(error) => (None, Event::Failed(error)),
        };
        self.tell(event);
        clip
    }

    fn tidy_sometimes(&mut self) {
        if self.since_prune >= PRUNE_EVERY {
            self.tidy();
        }
    }

    /// Leaves out what the user does not want to have recorded.
    fn note_pastes(&mut self, clips: &[ClipId], into: &copyard_core::SourceApp) {
        let capture = &self.settings.capture;
        if capture.paused || capture.ignored_apps.contains(&into.key) {
            return;
        }
        match self.store.note_pastes(clips, into, time::now()) {
            Ok(true) => {
                self.remember_icon(into);
                self.tell(Event::Pasted);
            }
            Ok(false) => {}
            Err(error) => log::warn!("a paste was not remembered: {error}"),
        }
    }

    fn remember_icon(&mut self, source: &copyard_core::SourceApp) {
        if self.store.has_app_icon(&source.key).unwrap_or(true) {
            return;
        }
        let Some(png) = (self.app_icon)(source) else { return };
        match self.store.set_app_icon(source, &png) {
            Ok(_) => self.tell(Event::Icon),
            Err(error) => log::warn!("an app icon was not stored: {error}"),
        }
    }

    fn tidy(&mut self) {
        self.since_prune = 0;
        let now = time::now();
        self.tidied = now;
        self.purge(now - UNDO_TIME);
        if let Err(error) = self.store.forget_deleted(now) {
            log::warn!("old deletions were not forgotten: {error}");
        }
        let pruned = self.store.prune(&self.settings.history, now);
        self.tell_erased(pruned.map(|pruned| pruned.clips));
        self.lent.retain_pictures(|clip| !self.store.is_erased(clip).unwrap_or(false));
        self.lent_until = self.lent.sweep(now - LENT_TIME).map(|made| made + LENT_TIME + 1);
    }

    /// Erases clips that were deleted before `before`.
    fn purge(&mut self, before: Millis) {
        let erased = self.store.purge_deleted(before);
        self.tell_erased(erased);
    }

    fn tell_erased(&self, erased: StoreResult<Vec<ClipId>>) {
        match erased {
            Ok(clips) if clips.is_empty() => {}
            Ok(_) => self.tell(Event::Pruned),
            Err(error) => log::warn!("old clips were not removed: {error}"),
        }
    }
}

/// How long the thread may sleep when something is due at `due`.
///
/// Never long at a time, because this clock stands still while the computer sleeps. And
/// at least for a moment, so that it does not try all the time when erasing fails.
fn patience(due: Millis, tidied: Millis, now: Millis) -> Duration {
    let due = due.max(tidied + MINUTE / 2);
    Duration::from_millis((due - now).clamp(0, 10 * MINUTE) as u64)
}

#[cfg(test)]
mod tests {
    use copyard_core::{App, SourceApp};
    use futures::{StreamExt, executor::block_on};

    use super::*;

    fn start(app_icon: fn(&SourceApp) -> Option<Vec<u8>>) -> (Worker, events::UnboundedReceiver<Event>) {
        let (store, lent) = (Store::in_memory().unwrap(), Lent::new("nowhere".into()));
        Worker::start(store, Settings::default(), lent, app_icon).unwrap()
    }

    #[test]
    fn it_sleeps_until_something_is_due() {
        let now = 1_000 * MINUTE;
        for (due, tidied, minutes) in [
            (now + MINUTE, 0, 1.),
            (now + 60 * MINUTE, 0, 10.),
            (now, 0, 0.),
            (now - 60 * MINUTE, 0, 0.),
            (now - 60 * MINUTE, now, 0.5),
        ] {
            assert_eq!(patience(due, tidied, now).as_secs_f32(), minutes * 60., "{due} {tidied}");
        }
    }

    #[test]
    fn it_says_what_is_on_the_clipboard() {
        let (worker, mut events) = start(|_| None);
        let mut on_clipboard = |clip: Option<&str>| {
            match clip {
                Some(text) => worker.capture(Capture::text(text, time::now())),
                None => worker.pass_by(None),
            }
            loop {
                match block_on(events.next()).unwrap() {
                    Event::OnClipboard(clip) => break clip,
                    Event::Stored { .. } | Event::Skipped(_) => {}
                    other => panic!("{other:?}"),
                }
            }
        };
        let first = on_clipboard(Some("Ada"));
        assert!(first.is_some());
        // Nobody finds it there, so nothing is said about it.
        worker.keep(Capture::text("only on the screen", time::now()));
        assert_ne!(on_clipboard(Some("Grace")), first);
        assert_eq!((on_clipboard(None), on_clipboard(Some("Ada"))), (None, first));
        assert_eq!(on_clipboard(Some("  ")), None, "blanks are not kept");
    }

    #[test]
    fn it_says_that_a_copy_was_too_large_to_read() {
        let (worker, events) = start(|_| None);
        worker.pass_by(Some(SkipReason::TooLarge));
        let told: Vec<Event> = block_on(events.take(2).collect());
        let expected = matches!(told[..], [Event::Skipped(SkipReason::TooLarge), Event::OnClipboard(None)]);
        assert!(expected, "{told:?}");
    }

    fn apps(worker: &Worker) -> Vec<(App, usize)> {
        let read = |store: &mut Store| {
            let usual = |app: App| Ok((app.clone(), store.usual(app.id, time::now(), 9)?.len()));
            store.apps()?.into_iter().map(usual).collect()
        };
        block_on(worker.run(read)).unwrap().unwrap()
    }

    #[test]
    fn assistants_add_nothing_once_the_user_has_said_no() {
        let mut settings = Settings::default();
        (settings.assistants.allowed, settings.assistants.can_save) = (true, true);
        let lent = Lent::new("nowhere".into());
        let (worker, _events) =
            Worker::start(Store::in_memory().unwrap(), settings.clone(), lent, |_| None).unwrap();
        let save = |text: &str, assistant: Option<&str>| {
            let assistant = assistant.map(str::to_owned);
            worker.save(NewClip { text: text.to_owned(), assistant, at: time::now(), ..NewClip::default() });
            block_on(worker.run(|store| store.counts())).unwrap().unwrap().all
        };
        assert_eq!(save("one", Some("Claude")), 1);
        settings.assistants.can_save = false;
        worker.set_settings(settings.clone());
        assert_eq!(save("two", Some("Claude")), 1);
        (settings.assistants.allowed, settings.assistants.can_save) = (false, true);
        worker.set_settings(settings);
        assert_eq!(save("three", Some("Claude")), 1);
        assert_eq!(save("four", None), 2);
    }

    #[test]
    fn pastes_are_remembered_only_while_clips_are_recorded() {
        let (worker, _events) = start(|_| Some(b"png".to_vec()));
        let ingest = |store: &mut Store| {
            store.ingest(&Capture::text("address", time::now()), &Settings::default().capture)
        };
        let Ingested::Added(clip) = block_on(worker.run(ingest)).unwrap().unwrap() else { panic!() };
        let paste = |name: &str| {
            worker.pasted(vec![clip.id], SourceApp { key: name.into(), name: name.into() });
            apps(&worker)
        };

        let mut settings = Settings::default();
        settings.capture.paused = true;
        worker.set_settings(settings.clone());
        assert_eq!(paste("browser"), []);
        settings.capture.paused = false;
        settings.capture.ignored_apps.push("bank".into());
        worker.set_settings(settings);
        assert_eq!(paste("bank"), []);

        let known = paste("browser");
        assert_eq!((known.len(), &*known[0].0.name, known[0].1), (1, "browser", 1));
        let icon = block_on(worker.run(move |store| store.app_icon(known[0].0.id))).unwrap().unwrap();
        assert_eq!(icon.as_deref(), Some(&b"png"[..]));
    }
}
