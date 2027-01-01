//! What the app knows and what can be done with it, without any window.
//!
//! Views read from [`Model`] directly and change things only through its methods. After a
//! change it emits a [`Change`], and views load what they show again.

pub mod damaged;
pub mod devices;
pub mod exchange;
pub mod job;
pub mod lent;
pub mod pictures;
mod saving;
pub mod shortcuts;
pub mod speed;
pub mod stack;
// The feature brings the test platform of GPUI.
#[cfg(all(test, feature = "snapshots"))]
mod tests;
pub mod updates;
pub mod words;
pub mod worker;

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};

use copyard_core::{
    App as SourceProgram, AppId, ClipDetail, ClipId, ClipRow, Counts, Group, GroupColor, GroupId, Kind, Page,
    Payload, Query, Rule, Scope, SourceApp, Store, StoreError, lang,
    meaning::{self, Meaning},
    settings::{History, Settings, SettingsFile},
    smart::{self, Features, Learner, Suggestion},
    store::{Close, DeletedGroup, Result as StoreResult, SkipReason},
    t, time,
    topics::Topic,
};
use futures::{
    FutureExt, StreamExt,
    future::{Shared, join_all},
};
use gpui::{AppContext, AsyncApp, Context, EventEmitter, RenderImage, Subscription, Task, WeakEntity};

use crate::clip::{fate, when, words::capitalized};
use devices::Devices;
use pictures::{Picture, Pictures};
use saving::Saving;
use stack::{Entry, Stack, Then};
use updates::Updates;
use words::Words;
use worker::{Event, Worker};

use crate::{groups::is_within, request::Request};

/// Something changed that views may show.
#[derive(Clone, Debug)]
pub enum Change {
    /// Clips were added, removed or edited, or moved to another place.
    Clips,
    /// A new copy arrived. Comes in addition to [`Change::Clips`].
    Copied {
        row: Box<ClipRow>,
        new: bool,
    },
    /// A copy was not kept.
    Skipped(SkipReason),
    Settings,
    /// The settings of the user are known now. The app had to begin without them, because
    /// their file could not be read. Comes before [`Change::Settings`].
    SettingsRead,
    /// The global shortcuts have to be let go or taken again.
    Shortcuts,
    /// The panel was opened, and it is known how long that took.
    Opened,
    Stack,
    /// There is a newer version, or none any more.
    Update,
    /// Something went wrong that the user should know about.
    Problem(Arc<str>),
}

/// How to take back the last change.
enum Undo {
    Deleted(DeletedClips),
    Filed(Vec<(ClipId, Option<GroupId>)>),
    Pinned(Vec<ClipId>, bool),
    Group(Taken<DeletedGroup>),
}

/// What a change takes away. The clip thread leaves it here once it is done. Undo comes after
/// that, so nobody has to wait for it.
type Taken<T> = Arc<OnceLock<T>>;

pub type DeletedClips = Taken<Vec<ClipId>>;

pub struct Model {
    settings: Settings,
    saving: Option<Saving>,
    reader: Store,
    worker: Worker,
    groups: Vec<Group>,
    apps: HashMap<AppId, SourceProgram>,
    counts: Counts,
    pictures: Pictures,
    /// Previews that are being decoded.
    decoding: Vec<(ClipId, Shared<Task<Picture>>)>,
    undo: Vec<Undo>,
    stack: Option<Stack>,
    /// What was pasted from the stack last, and when.
    pasted: Option<(Instant, Entry)>,
    shortcuts: shortcuts::Shortcuts,
    openings: speed::Openings,
    rules: Vec<Rule>,
    learner: Learner,
    /// How often the learner was told something.
    lessons: u32,
    words: Words,
    updates: Updates,
    devices: Devices,
    suggestions: HashMap<ClipId, Suggestion>,
    exchange: exchange::Exchange,
    /// Where a damaged history is that the user does not know of.
    damaged: Option<PathBuf>,
    _events: Task<()>,
    _end: Subscription,
}

impl EventEmitter<Change> for Model {}

/// Views without a line of their own to the shell pass their requests on here.
impl EventEmitter<Request> for Model {}

/// Clips per group the learner looks at.
const SAMPLES_PER_GROUP: usize = 200;

/// Steps that can be undone.
const MAX_UNDO: usize = 30;

/// Some programs put back on the clipboard what they find there, for example without its
/// formats. They do it within this time.
const ECHO: Duration = Duration::from_millis(1500);

impl Model {
    /// `reader` and the store of `worker` must be two connections to the same database. What
    /// comes from the internet is kept in `folder`. Without one, nothing is ever asked for.
    pub fn new(
        settings: Settings,
        settings_file: Option<SettingsFile>,
        folder: Option<PathBuf>,
        reader: Store,
        worker: Worker,
        mut events: futures::channel::mpsc::UnboundedReceiver<Event>,
        cx: &mut Context<Self>,
    ) -> Model {
        let listener = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            while let Some(event) = events.next().await {
                if this.update(cx, |this, cx| this.on_event(event, cx)).is_err() {
                    break;
                }
            }
        });
        // Quitting gets here, and so does the system when it shuts down.
        let end = cx.on_app_quit(|this, cx| {
            this.finish_saving(cx);
            this.worker.end();
            async {}
        });
        let mut model = Model {
            settings,
            saving: settings_file.map(Saving::new),
            reader,
            worker,
            groups: Vec::new(),
            apps: HashMap::new(),
            counts: Counts::default(),
            pictures: Pictures::default(),
            decoding: Vec::new(),
            undo: Vec::new(),
            stack: None,
            pasted: None,
            shortcuts: shortcuts::Shortcuts::default(),
            openings: speed::Openings::default(),
            rules: Vec::new(),
            learner: Learner::new(),
            lessons: 0,
            words: Words::new(folder.as_ref().map(|folder| folder.join("words.bin"))),
            updates: Updates::new(folder.as_ref().map(|folder| folder.join("updates"))),
            devices: Devices::new(folder),
            suggestions: HashMap::new(),
            exchange: exchange::Exchange::default(),
            damaged: None,
            _events: listener,
            _end: end,
        };
        model.reload_overview(cx);
        model.open_words(cx);
        model.open_updates(cx);
        model.open_devices(cx);
        model
    }

    pub fn worker(&self) -> &Worker {
        &self.worker
    }

    pub fn openings(&self) -> &speed::Openings {
        &self.openings
    }

    pub fn note_opening(&mut self, took: Duration, cx: &mut Context<Self>) {
        self.openings.add(took);
        self.devices.look();
        cx.emit(Change::Opened);
    }

    pub fn set_damaged(&mut self, folder: Option<PathBuf>) {
        self.damaged = folder;
    }

    /// Whether a damaged history was put aside and nobody looked at it since.
    pub fn has_damaged(&self) -> bool {
        self.damaged.is_some()
    }

    /// Shows the folder of the damaged history, and does not speak of it any more.
    pub fn show_damaged(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.damaged.take() else { return };
        cx.reveal_path(&folder);
        cx.background_spawn(async move {
            if let Err(error) = damaged::set_seen(&folder) {
                log::warn!("the damaged history stays unseen: {error}");
            }
        })
        .detach();
    }

    fn on_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Stored { row, new } => self.on_copied(row, new, cx),
            Event::Skipped(reason) => cx.emit(Change::Skipped(reason)),
            Event::OnClipboard(clip) => self.take_on_stack(clip, cx),
            Event::Icon => {
                self.pictures.retry_missing_icons();
                cx.notify();
            }
            Event::Pruned | Event::Sorted => self.clips_changed(cx),
            Event::Pasted => {
                self.pictures.retry_missing_icons();
                self.clips_changed(cx);
            }
            Event::Failed(error) => self.report(&error, cx),
        }
    }

    fn on_copied(&mut self, mut row: ClipRow, new: bool, cx: &mut Context<Self>) {
        self.pictures.retry_missing_icons();
        self.clips_changed(cx);
        if new && row.group.is_none() {
            row.group = self.consider_group(&row, cx);
        }
        cx.emit(Change::Copied { row: Box::new(row), new });
    }

    fn report(&mut self, error: &StoreError, cx: &mut Context<Self>) {
        log::error!("{error}");
        cx.emit(Change::Problem(capitalized(&error.to_string()).into()));
    }

    /// Reads one value and reports a failure instead of returning it.
    fn read<R: Default>(&mut self, result: StoreResult<R>, cx: &mut Context<Self>) -> R {
        result.unwrap_or_else(|error| {
            self.report(&error, cx);
            R::default()
        })
    }

    fn reload_overview(&mut self, cx: &mut Context<Self>) {
        self.groups = self.read(self.reader.groups(), cx);
        self.counts = self.read(self.reader.counts(), cx);
        self.rules = self.read(self.reader.rules(), cx);
        let apps = self.read(self.reader.apps(), cx);
        self.apps = apps.into_iter().map(|app| (app.id, app)).collect();
    }

    fn clips_changed(&mut self, cx: &mut Context<Self>) {
        self.forget_meanings();
        self.reload_overview(cx);
        cx.emit(Change::Clips);
        cx.notify();
    }

    /// Runs a change on the clip thread, then tells everyone.
    fn change<R: Send + 'static>(
        &mut self,
        job: impl FnOnce(&mut Store) -> StoreResult<R> + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Task<Option<R>> {
        let result = self.worker.run(job);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let result = result.await.ok()?;
            this.update(cx, |this, cx| match result {
                Ok(value) => {
                    this.clips_changed(cx);
                    Some(value)
                }
                Err(error) => {
                    this.report(&error, cx);
                    None
                }
            })
            .ok()
            .flatten()
        })
    }

    /// Runs a change that takes something away.
    fn take_away<T: Send + Sync + 'static>(
        &mut self,
        job: impl FnOnce(&mut Store) -> StoreResult<T> + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Taken<T> {
        let taken = Taken::default();
        let result = taken.clone();
        let job = move |store: &mut Store| {
            let _ = result.set(job(store)?);
            Ok(())
        };
        self.change(job, cx).detach();
        taken
    }

    fn bring_back<T: Send + Sync + 'static>(
        &mut self,
        taken: Taken<T>,
        job: impl FnOnce(&mut Store, &T) -> StoreResult<()> + Send + 'static,
        cx: &mut Context<Self>,
    ) -> Task<Option<()>> {
        self.change(move |store| taken.get().map_or(Ok(()), |taken| job(store, taken)), cx)
    }

    // Settings

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Changes settings, saves them and lets every part of the app follow.
    pub fn update_settings(&mut self, update: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        self.change_settings(update, true, cx);
    }

    /// The same for what the app remembers without being asked, like the size of the panel.
    /// That is no reason to give up settings that could not be read.
    pub fn note_settings(&mut self, update: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        self.change_settings(update, false, cx);
    }

    fn change_settings(
        &mut self,
        update: impl FnOnce(&mut Settings),
        on_purpose: bool,
        cx: &mut Context<Self>,
    ) {
        let mut settings = self.settings.clone();
        update(&mut settings);
        if settings != self.settings {
            self.use_settings(settings, cx);
            self.save_settings(on_purpose, cx);
        }
    }

    fn use_settings(&mut self, settings: Settings, cx: &mut Context<Self>) {
        self.settings = settings;
        self.worker.set_settings(self.settings.clone());
        self.devices.set_limits(&self.settings.history);
        cx.emit(Change::Settings);
        cx.notify();
        if self.settings.capture.paused {
            self.stop_collecting(cx);
        }
        self.look_daily(Duration::ZERO, cx);
    }

    // Reading

    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    pub fn group(&self, id: GroupId) -> Option<&Group> {
        self.groups.iter().find(|group| group.id == id)
    }

    pub fn app(&self, id: AppId) -> Option<&SourceProgram> {
        self.apps.get(&id)
    }

    pub fn app_by_key(&self, key: &str) -> Option<&SourceProgram> {
        self.apps.values().find(|app| &*app.key == key)
    }

    /// Apps with clips, the ones with most clips first.
    pub fn apps_by_count(&self) -> Vec<&SourceProgram> {
        let mut apps: Vec<_> = self.apps.values().filter(|app| app.count > 0).collect();
        apps.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));
        apps
    }

    /// What clips are about, with how many there are. The most come first.
    pub fn topics(&self) -> impl Iterator<Item = (Topic, u32)> + '_ {
        self.counts.topics.iter().copied().filter(|_| self.settings.smart.topics)
    }

    pub fn counts(&self) -> &Counts {
        &self.counts
    }

    /// Turns what is in the search field into a query within `base`.
    pub fn parse(&self, input: &str, base: &Query) -> Query {
        let apps: Vec<_> = self.apps.values().cloned().collect();
        copyard_core::search::parse(input, base, &apps, &self.groups, time::now())
    }

    /// What the words in the search field could mean.
    pub fn understand(&self, input: &str) -> Meaning {
        meaning::read(input, &self.used_apps(), &self.groups, &when::calendar(time::now()))
    }

    /// The same while the last words are not typed to their end. `None` when they are, or when
    /// they are on their way to nothing Copyard knows.
    pub fn understand_unfinished(&self, input: &str) -> Option<Meaning> {
        let calendar = when::calendar(time::now());
        meaning::read_unfinished(input, &self.used_apps(), &self.groups, &calendar)
    }

    fn used_apps(&self) -> Vec<SourceProgram> {
        self.apps.values().filter(|app| app.count > 0).cloned().collect()
    }

    /// Words close to one that nothing contains.
    pub fn close_to(&mut self, query: &Query, cx: &mut Context<Self>) -> Option<Close> {
        self.read(self.reader.close_to(query), cx)
    }

    /// How many clips are newer than this one.
    pub fn place(&mut self, clip: ClipId, cx: &mut Context<Self>) -> Option<usize> {
        self.read(self.reader.place(clip), cx)
    }

    pub fn page(&mut self, query: &Query, offset: usize, limit: usize, cx: &mut Context<Self>) -> Page {
        self.read(self.reader.page(query, offset, limit), cx)
    }

    /// How many clips these limits would take away.
    pub fn beyond_limits(&mut self, limits: &History, cx: &mut Context<Self>) -> u32 {
        self.read(self.reader.beyond_limits(limits, time::now()), cx)
    }

    pub fn detail(&self, id: ClipId) -> Option<ClipDetail> {
        self.reader.detail(id).ok()
    }

    pub fn payloads(&self, id: ClipId) -> StoreResult<Vec<Payload>> {
        self.reader.payloads(id)
    }

    pub fn text(&self, id: ClipId) -> StoreResult<String> {
        self.reader.text(id)
    }

    // Pictures

    /// The icon of an app. Loads it when needed and notifies once it is there.
    pub fn icon(&mut self, app: AppId, side: u32, cx: &mut Context<Self>) -> Option<Arc<RenderImage>> {
        if let Some(picture) = self.pictures.icon(app) {
            return picture.ready();
        }
        let Some(png) = self.reader.app_icon(app).ok().flatten() else {
            self.pictures.set_icon(app, Picture::Missing);
            return None;
        };
        // Small enough to decode right here, which avoids a flash of a missing icon.
        let picture = pictures::decode(&png, Some(side));
        self.pictures.set_icon(app, picture.clone());
        cx.notify();
        picture.ready()
    }

    /// The small version of an image clip. Decodes in the background and notifies when
    /// it is there.
    pub fn preview(&mut self, clip: ClipId, cx: &mut Context<Self>) -> Picture {
        if let Some(picture) = self.pictures.preview(clip) {
            return picture.clone();
        }
        let Some(png) = self.reader.thumbnail(clip).ok().flatten() else {
            self.pictures.set_preview(clip, Picture::Missing, cx);
            return Picture::Missing;
        };
        self.pictures.set_preview(clip, Picture::Loading, cx);
        let decoded = cx.background_spawn(async move { pictures::decode(&png, None) }).shared();
        self.decoding.push((clip, decoded.clone()));
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            decoded.await;
            let _ = this.update(cx, |this, cx| {
                if this.take_previews(cx) {
                    cx.notify();
                }
            });
        })
        .detach();
        Picture::Loading
    }

    /// Lets the previews that were asked for come first, but not for longer than this. A window
    /// that appears without them looks broken for a moment.
    pub fn wait_for_previews(&mut self, patience: Duration, cx: &mut Context<Self>) {
        if !self.decoding.is_empty() {
            let all = join_all(self.decoding.iter().map(|(_, preview)| preview.clone()));
            let _ = cx.foreground_executor().block_with_timeout(patience, all);
            self.take_previews(cx);
        }
    }

    /// Takes the previews that are ready. Returns whether there were any.
    fn take_previews(&mut self, cx: &mut Context<Self>) -> bool {
        let count = self.decoding.len();
        self.decoding.retain(|(clip, preview)| match preview.peek() {
            Some(picture) => {
                self.pictures.set_preview(*clip, picture.clone(), cx);
                false
            }
            None => true,
        });
        self.decoding.len() < count
    }

    /// Shows the picture of a clip in the image viewer of the system.
    pub fn open_picture(&mut self, clip: ClipId, cx: &mut Context<Self>) {
        let written = self.worker.open_picture(clip);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let Ok(written) = written.await else { return };
            let _ = this.update(cx, |this, cx| match written {
                Ok(file) => cx.open_with_system(&file),
                Err(error) => this.report(&error, cx),
            });
        })
        .detach();
    }

    /// Frees what only matters while a window is open.
    pub fn release_pictures(&mut self, cx: &mut Context<Self>) {
        self.decoding.clear();
        self.pictures.clear_previews(cx);
    }

    // Changing clips

    pub fn touch(&mut self, id: ClipId, cx: &mut Context<Self>) {
        self.change(move |store| store.touch(id, time::now()), cx).detach();
    }

    /// Says so when files that are about to be pasted are not there any more. The app that gets
    /// them often says nothing.
    pub fn look_for_files(&self, clips: &[ClipId], cx: &mut Context<Self>) {
        let is_files = |clip: &ClipId| self.reader.row(*clip).is_ok_and(|row| row.kind == Kind::Files);
        // Together with anything else their paths are pasted, as text.
        if !clips.iter().all(is_files) {
            return;
        }
        let details = clips.iter().filter_map(|clip| self.detail(*clip));
        let paths: Vec<String> = details.flat_map(|detail| detail.files).collect();
        let missing = cx.background_spawn(async move { fate::missing(&paths) });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            if let Some(text) = missing.await {
                let _ = this.update(cx, |_, cx| cx.emit(Change::Problem(text.into())));
            }
        })
        .detach();
    }

    /// Remembers which app clips were pasted into, to offer them there first.
    pub fn note_pastes(&self, ids: &[ClipId], into: SourceApp) {
        self.worker.pasted(ids.to_vec(), into);
    }

    /// Returns how many clips were not like that before. Undo leaves the others alone.
    pub fn set_pinned(&mut self, ids: Vec<ClipId>, pinned: bool, cx: &mut Context<Self>) -> usize {
        let changes = |id: &ClipId| self.reader.row(*id).is_ok_and(|row| row.pinned != pinned);
        let changed: Vec<_> = ids.iter().copied().filter(changes).collect();
        let number = changed.len();
        if number > 0 {
            self.remember(Undo::Pinned(changed, !pinned));
        }
        self.change(move |store| store.set_pinned(&ids, pinned), cx).detach();
        number
    }

    /// Puts clips into a group, or takes them out with `None`.
    pub fn file(&mut self, ids: Vec<ClipId>, group: Option<GroupId>, cx: &mut Context<Self>) {
        let before = ids.iter().filter_map(|id| Some((*id, self.reader.row(*id).ok()?.group)));
        self.remember(Undo::Filed(before.collect()));
        self.file_without_undo(ids, group, cx);
    }

    fn file_without_undo(&mut self, ids: Vec<ClipId>, group: Option<GroupId>, cx: &mut Context<Self>) {
        for id in &ids {
            self.suggestions.remove(id);
            match group {
                Some(group) => self.learn(*id, group),
                None => self.learner.forget(*id),
            }
        }
        self.lessons += 1;
        self.change(move |store| store.set_group(&ids, group), cx).detach();
    }

    pub fn delete(&mut self, ids: Vec<ClipId>, cx: &mut Context<Self>) {
        let deleted = self.take_away(move |store| store.delete(&ids, time::now()).map(|()| ids), cx);
        self.remember(Undo::Deleted(deleted));
    }

    /// Removes everything that is neither pinned nor in a group.
    pub fn clear_history(&mut self, cx: &mut Context<Self>) -> DeletedClips {
        let deleted = self.take_away(|store| store.clear_history(time::now()), cx);
        self.remember(Undo::Deleted(deleted.clone()));
        deleted
    }

    /// Whether these clips are deleted and can still come back.
    pub fn can_restore(&self, deleted: &DeletedClips) -> bool {
        // The clip thread has not deleted them yet when it left nothing there.
        deleted.get().is_none_or(|ids| self.reader.can_restore(ids).unwrap_or(true))
    }

    pub fn restore(&mut self, deleted: DeletedClips, cx: &mut Context<Self>) {
        self.undo.retain(|undo| !matches!(undo, Undo::Deleted(other) if Arc::ptr_eq(other, &deleted)));
        self.bring_back(deleted, |store, ids| store.restore(ids), cx).detach();
    }

    pub fn set_title(&mut self, id: ClipId, title: String, cx: &mut Context<Self>) {
        self.change(move |store| store.set_title(id, &title), cx).detach();
    }

    pub fn set_note(&mut self, id: ClipId, note: String, cx: &mut Context<Self>) {
        self.change(move |store| store.set_note(id, &note), cx).detach();
    }

    pub fn set_text(&mut self, id: ClipId, text: String, cx: &mut Context<Self>) {
        self.change(move |store| store.set_text(id, &text), cx).detach();
    }

    /// Remembers the text found in a picture.
    pub fn set_image_text(&mut self, id: ClipId, text: String, cx: &mut Context<Self>) {
        self.change(move |store| store.set_image_text(id, &text), cx).detach();
    }

    /// Joins clips into a new one, a line each.
    pub fn merge(&mut self, ids: Vec<ClipId>, cx: &mut Context<Self>) -> Task<Option<ClipRow>> {
        self.change(move |store| store.merge(&ids, "\n", time::now()), cx)
    }

    fn remember(&mut self, undo: Undo) {
        if self.undo.len() == MAX_UNDO {
            self.undo.remove(0);
        }
        self.undo.push(undo);
    }

    /// Takes back the last change. Returns what was done, or `None` when there is nothing.
    pub fn undo(&mut self, cx: &mut Context<Self>) -> Option<&'static str> {
        let undo = self.undo.pop()?;
        if self.is_too_late(&undo) {
            return Some(t!("Too late, it was erased for good"));
        }
        Some(match undo {
            Undo::Deleted(deleted) => {
                self.restore(deleted, cx);
                t!("Brought back")
            }
            Undo::Filed(before) => {
                for (id, group) in before {
                    self.file_without_undo(vec![id], group, cx);
                }
                t!("Moved back")
            }
            Undo::Pinned(ids, pinned) => {
                self.change(move |store| store.set_pinned(&ids, pinned), cx).detach();
                if pinned { t!("Pinned again") } else { t!("Unpinned again") }
            }
            Undo::Group(deleted) => {
                self.restore_group(deleted, cx);
                t!("Brought back")
            }
        })
    }

    /// Whether nothing is left of the clips.
    fn is_too_late(&self, undo: &Undo) -> bool {
        let is_erased = |id: &ClipId| self.reader.is_erased(*id).unwrap_or(false);
        match undo {
            Undo::Deleted(deleted) => !self.can_restore(deleted),
            Undo::Filed(before) => before.iter().all(|(id, _)| is_erased(id)),
            Undo::Pinned(ids, _) => ids.iter().all(is_erased),
            Undo::Group(_) => false,
        }
    }

    // Groups

    pub fn add_group(
        &mut self,
        name: String,
        color: GroupColor,
        parent: Option<GroupId>,
        cx: &mut Context<Self>,
    ) -> Task<Option<GroupId>> {
        self.change(move |store| store.add_group(&name, color, parent), cx)
    }

    /// Makes a group and puts `clips` into it.
    pub fn add_group_for(
        &mut self,
        name: String,
        color: GroupColor,
        parent: Option<GroupId>,
        clips: Vec<ClipId>,
        cx: &mut Context<Self>,
    ) {
        let added = self.add_group(name, color, parent, cx);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let Some(group) = added.await else { return };
            let _ = this.update(cx, |this, cx| {
                if !clips.is_empty() {
                    this.file(clips, Some(group), cx);
                }
            });
        })
        .detach();
    }

    /// Makes a folder with everything about something that is in no folder yet. From then on it learns
    /// like any other.
    pub fn add_group_from(&mut self, topic: Topic, cx: &mut Context<Self>) -> usize {
        let query = Query { scope: Scope::Topic(topic), ..Query::default() };
        let found = self.reader.page(&query, 0, usize::MAX);
        let rows = self.read(found, cx).rows;
        let clips: Vec<ClipId> = rows.iter().filter(|row| row.group.is_none()).map(|row| row.id).collect();
        let number = clips.len();
        let name = lang::text(topic.label()).to_owned();
        self.add_group_for(name, crate::clip::parts::topic_look(topic).1, None, clips, cx);
        number
    }

    pub fn update_group(&mut self, id: GroupId, name: String, color: GroupColor, cx: &mut Context<Self>) {
        self.change(move |store| store.update_group(id, &name, color), cx).detach();
    }

    pub fn move_group(
        &mut self,
        id: GroupId,
        parent: Option<GroupId>,
        position: u32,
        cx: &mut Context<Self>,
    ) {
        self.change(move |store| store.move_group(id, parent, position), cx).detach();
    }

    /// Removes a group and the groups in it. Their clips stay in the history.
    pub fn delete_group(&mut self, id: GroupId, cx: &mut Context<Self>) {
        for group in self.groups.iter().filter(|group| is_within(group.id, id, &self.groups)) {
            self.learner.forget_group(group.id);
            self.suggestions.retain(|_, suggestion| suggestion.group != group.id);
        }
        self.lessons += 1;
        let deleted = self.take_away(move |store| store.delete_group(id), cx);
        self.remember(Undo::Group(deleted));
    }

    fn restore_group(&mut self, deleted: Taken<DeletedGroup>, cx: &mut Context<Self>) {
        let restored = self.bring_back(deleted, |store, group| store.restore_group(group), cx);
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            restored.await;
            // The learner knows nothing about the group any more.
            let _ = this.update(cx, |this, cx| this.learn_from_history(cx));
        })
        .detach();
    }

    pub fn set_group_auto(&mut self, id: GroupId, auto: bool, cx: &mut Context<Self>) {
        self.change(move |store| store.set_group_auto(id, auto), cx).detach();
    }

    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    pub fn add_rule(&mut self, group: GroupId, when: copyard_core::Condition, cx: &mut Context<Self>) {
        self.change(move |store| store.add_rule(group, &when), cx).detach();
    }

    pub fn delete_rule(&mut self, id: i64, cx: &mut Context<Self>) {
        self.change(move |store| store.delete_rule(id), cx).detach();
    }

    // Suggestions

    /// The group Copyard would put this clip into, if it is fairly sure.
    pub fn suggestion(&self, id: ClipId) -> Option<&Suggestion> {
        self.suggestions.get(&id)
    }

    #[cfg(feature = "snapshots")]
    pub fn dismiss_suggestion(&mut self, id: ClipId, cx: &mut Context<Self>) {
        self.suggestions.remove(&id);
        cx.notify();
    }

    /// Learns from everything that is in folders, and forgets what it knew before.
    fn learn_from_history(&mut self, cx: &mut Context<Self>) {
        let (lessons, words) = (self.lessons, self.words.list().cloned());
        // The clip thread gets to it after everything that was filed until now.
        let samples = self.worker.run(|store| store.samples(SAMPLES_PER_GROUP));
        let learned = cx.background_spawn(async move {
            let samples = samples.await.ok()?;
            let samples = samples.inspect_err(|error| log::warn!("nothing is learned: {error}")).ok()?;
            let mut learner = Learner::new();
            learner.set_vectors(words);
            for sample in samples.into_iter().rev() {
                let features = Features::new(
                    sample.kind,
                    &sample.text,
                    sample.app.as_deref(),
                    sample.source_url.as_deref(),
                );
                learner.learn(sample.id, sample.group, features);
            }
            Some(learner)
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let Some(learner) = learned.await else { return };
            let _ = this.update(cx, |this, cx| match this.lessons == lessons {
                true => this.learner = learner,
                // Something was filed in the meantime.
                false => this.learn_from_history(cx),
            });
        })
        .detach();
    }

    fn learn(&mut self, id: ClipId, group: GroupId) {
        if let Some(features) = self.clue(id).map(|clue| clue.features()) {
            self.learner.learn(id, group, features);
        }
    }

    fn clue(&self, id: ClipId) -> Option<Clue> {
        let detail = self.reader.detail(id).ok()?;
        let app = detail.row.app.and_then(|app| self.app(app)).map(|app| app.key.clone());
        let text = detail.text.chars().take(2_000).collect();
        Some(Clue { kind: detail.row.kind, text, app, url: detail.source_url })
    }

    /// Files a new clip by the user's rules and returns its group, or suggests one for it.
    fn consider_group(&mut self, row: &ClipRow, cx: &mut Context<Self>) -> Option<GroupId> {
        if self.groups.is_empty() || row.sensitive {
            return None;
        }
        let clue = self.clue(row.id)?;
        let (app, url) = (clue.app.as_deref(), clue.url.as_deref());
        if let Some(group) = smart::match_rules(&self.rules, clue.kind, &clue.text, app, url) {
            self.file_without_undo(vec![row.id], Some(group), cx);
            return Some(group);
        }
        let smart = &self.settings.smart;
        if !smart.suggest {
            return None;
        }
        let suggestion = self.learner.suggest(&clue.features())?;
        let group = self.group(suggestion.group)?;
        if group.auto || (smart.file_automatically && suggestion.confidence >= 0.95) {
            self.file_without_undo(vec![row.id], Some(suggestion.group), cx);
            return Some(suggestion.group);
        }
        self.suggestions.insert(row.id, suggestion);
        None
    }

    #[cfg(feature = "snapshots")]
    pub fn demo_suggest(&mut self, id: ClipId, suggestion: Suggestion) {
        self.suggestions.insert(id, suggestion);
    }

    // The stack

    pub fn stack(&self) -> Option<&Stack> {
        self.stack.as_ref()
    }

    /// The stack, unless it fell asleep.
    pub fn stack_in_use(&self) -> Option<&Stack> {
        self.stack().filter(|stack| !stack.is_sleeping())
    }

    pub fn set_stack(&mut self, stack: Option<Stack>, cx: &mut Context<Self>) {
        self.stack = stack;
        cx.emit(Change::Stack);
        cx.notify();
    }

    /// Changes the stack, if there is one.
    pub fn with_stack(&mut self, change: impl FnOnce(&mut Stack), cx: &mut Context<Self>) {
        if let Some(stack) = &mut self.stack {
            change(stack);
            cx.emit(Change::Stack);
            cx.notify();
        }
    }

    /// Starts collecting copies, or ends the stack.
    pub fn toggle_stack(&mut self, cx: &mut Context<Self>) {
        let stack = if self.stack_in_use().is_some() {
            None
        } else if self.settings.capture.paused {
            // Whoever wants to collect copies wants them recorded.
            self.update_settings(|settings| settings.capture.paused = false, cx);
            Some(Stack::after_pause())
        } else {
            Some(Stack::collecting())
        };
        self.set_stack(stack, cx);
    }

    /// Copies are no longer recorded, so there is nothing to wait for. What was collected can still
    /// be pasted.
    fn stop_collecting(&mut self, cx: &mut Context<Self>) {
        match self.stack.as_ref().filter(|stack| stack.is_collecting()) {
            Some(stack) if stack.is_empty() => self.set_stack(None, cx),
            Some(_) => self.with_stack(Stack::stop_collecting, cx),
            None => {}
        }
    }

    /// Something new is on the clipboard. `None` when it is not in the history.
    pub fn take_on_stack(&mut self, clip: Option<ClipId>, cx: &mut Context<Self>) {
        if self.stack_in_use().is_some() && !self.is_echo(clip) {
            self.with_stack(|stack| stack.take(clip), cx);
        }
    }

    /// Whether this only is what was just pasted from the stack. The stack would never end if
    /// it took that as a new copy.
    fn is_echo(&self, clip: Option<ClipId>) -> bool {
        let (Some(clip), Some((at, pasted))) = (clip, &self.pasted) else { return false };
        at.elapsed() < ECHO
            && match pasted {
                Entry::Clip(last) | Entry::Fresh(Some(last)) => *last == clip,
                Entry::Part(_, part) => self.text(clip).is_ok_and(|text| text.trim() == part.trim()),
                Entry::Fresh(None) => false,
            }
    }

    /// What to paste next, and the key to press after it. The stack ends after the last one.
    pub fn next_in_stack(&mut self, cx: &mut Context<Self>) -> Option<(Entry, Then)> {
        let stack = self.stack.as_mut()?;
        let next = stack.advance().map(|entry| (entry, stack.then()));
        if stack.is_done() {
            self.stack = None;
        }
        self.pasted = next.as_ref().map(|(entry, _)| (Instant::now(), entry.clone()));
        if let Some((Entry::Clip(clip), _)) = &next {
            self.look_for_files(&[*clip], cx);
        }
        cx.emit(Change::Stack);
        cx.notify();
        next
    }
}

#[cfg(all(test, feature = "snapshots"))]
impl Model {
    /// A model without clips and without files, and an interface that can show it.
    pub fn empty(cx: &mut gpui::App) -> gpui::Entity<Model> {
        Model::without_clips(None, Settings::default(), cx)
    }

    /// The same with a file for the settings.
    pub fn with_settings_in(path: &std::path::Path, cx: &mut gpui::App) -> gpui::Entity<Model> {
        let (file, settings) = SettingsFile::open(path.to_owned(), Duration::ZERO);
        Model::without_clips(Some(file), settings, cx)
    }

    fn without_clips(
        file: Option<SettingsFile>,
        settings: Settings,
        cx: &mut gpui::App,
    ) -> gpui::Entity<Model> {
        gpui_base::init(cx);
        cx.set_reduce_motion(true);
        crate::theme::apply(&Default::default(), cx.window_appearance(), true, cx);
        let (worker, events) = Worker::without_thread();
        cx.new(|cx| Model::new(settings, file, None, Store::in_memory().unwrap(), worker, events, cx))
    }
}

/// What the learner needs to know about a clip.
struct Clue {
    kind: Kind,
    text: String,
    app: Option<Arc<str>>,
    url: Option<String>,
}

impl Clue {
    fn features(&self) -> Features {
        Features::new(self.kind, &self.text, self.app.as_deref(), self.url.as_deref())
    }
}
