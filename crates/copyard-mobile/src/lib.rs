//! What the Android app needs of Copyard.
//!
//! The app is written in Kotlin and draws everything itself. It asks for things in JSON with
//! [`Mobile::call`] and gets JSON back, so a new request needs no new function on both sides.
//! Only pictures go across as bytes. `android.rs` connects this with the app.

#[cfg(target_os = "android")]
mod android;
mod glide;
mod translation;
mod words;

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicI32, Ordering},
    },
};

use copyard_core::{
    App, AppId, Capture, ClipId, ClipRow, Format, Group, GroupColor, GroupId, Kind, KindSet, Millis, Payload,
    Query, Scope, SourceApp, Store, StoreError,
    face::Face,
    lang,
    meaning::{self, Calendar},
    pieces::pieces,
    search,
    settings::{History, Settings},
    split::splits,
    store::Ingested,
    time,
    topics::Topic,
    transform::Transform,
};
use copyard_sync::{AddError, Devices, Event, Home, Job, Me, Reach, Status};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use translation::Translator;
use words::{Learned, Lexicon, Tongue};

const SETTINGS: &str = "settings.json";
const KEY: &str = "device.key";

/// Deleted clips can be brought back for this long.
const UNDO_TIME: Millis = 10 * 60 * 1000;

/// The limits are checked again after this many new clips.
const PRUNE_EVERY: u32 = 50;

/// A longer text is cut before it goes to a field in which it can be edited.
const MAX_TEXT: usize = 400_000;

/// Hears about changes, as JSON, on any thread.
pub type Listener = Box<dyn Fn(&str) + Send + Sync>;

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
}

type Result<T> = std::result::Result<T, Error>;

/// Everything the app asks for. The name of the request is in `do`.
#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
enum Request {
    /// Translates with the models in these folders, one after the other.
    Translate {
        folders: Vec<PathBuf>,
        text: String,
    },
    /// What may be meant by the text before the cursor.
    Guess {
        #[serde(flatten)]
        lists: Lists,
        text: String,
    },
    /// What a finger has written without being lifted. `places` has x and y of each of the `letters`, and `path`
    /// x and y of the finger, all in pixels. A key is `width` wide.
    Glide {
        #[serde(flatten)]
        lists: Lists,
        text: String,
        letters: String,
        places: Vec<f32>,
        path: Vec<f32>,
        width: f32,
        large: bool,
    },
    /// The text ends with a word that is finished, and the user wants the keyboard to learn.
    Learn {
        #[serde(flatten)]
        lists: Lists,
        text: String,
    },
    /// The words only the user has.
    OwnWords {
        #[serde(flatten)]
        lists: Lists,
    },
    /// Without a word, everything that was learned in every language.
    Unlearn {
        #[serde(flatten)]
        lists: Lists,
        word: Option<String>,
    },
    /// The keyboard is closed: what was learned goes to the disk, and the lists and models leave the memory.
    Rest,
    /// The language of the few words that come from here, such as the names of the topics.
    Language {
        code: String,
    },
    /// Folders, topics and numbers.
    Overview,
    List {
        #[serde(default)]
        text: String,
        #[serde(default)]
        scope: Where,
        #[serde(default)]
        kinds: Vec<u8>,
        #[serde(default)]
        offset: usize,
        limit: usize,
    },
    Detail {
        id: i64,
    },
    /// What is in the text of a clip that can be used on its own, and how the text can be changed.
    Parts {
        id: i64,
    },
    /// The text of a clip, changed. `way` is its place in `Transform::ALL`.
    Changed {
        id: i64,
        way: usize,
    },
    /// Something was copied or shared. `app` is the package and the name of the app.
    Add {
        #[serde(default)]
        text: Option<String>,
        #[serde(default)]
        html: Option<String>,
        #[serde(default)]
        app: Option<(String, String)>,
        #[serde(default)]
        title: Option<String>,
        #[serde(default)]
        group: Option<i64>,
        /// The user wants to have exactly this, even if it looks like a password.
        #[serde(default)]
        on_purpose: bool,
    },
    Used {
        id: i64,
    },
    Pin {
        ids: Vec<i64>,
        on: bool,
    },
    File {
        ids: Vec<i64>,
        group: Option<i64>,
    },
    Title {
        id: i64,
        text: String,
    },
    Note {
        id: i64,
        text: String,
    },
    Text {
        id: i64,
        text: String,
    },
    Delete {
        ids: Vec<i64>,
    },
    Restore {
        ids: Vec<i64>,
    },
    AddGroup {
        name: String,
        color: Option<u8>,
        parent: Option<i64>,
    },
    ChangeGroup {
        id: i64,
        name: String,
        color: u8,
    },
    DeleteGroup {
        id: i64,
    },
    Settings,
    ChangeSettings {
        settings: Chosen,
    },
    /// Connects to the other devices while the app is in use, or lets go of them.
    Connect {
        on: bool,
    },
    Devices,
    AddDevice {
        on: bool,
    },
    UseTicket {
        ticket: String,
    },
    PickDevice {
        key: String,
    },
    ConfirmDevice {
        same: bool,
    },
    RenameDevice {
        key: String,
        name: String,
    },
    RemoveDevice {
        key: String,
    },
    LeaveDevices,
    /// Erases what was deleted or is beyond the limits.
    Tidy,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Where {
    #[default]
    All,
    Pinned,
    Group(i64),
    Topic(u8),
}

/// The settings that exist on a phone. What is missing stays as it is.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Chosen {
    name: Option<String>,
    anywhere: Option<bool>,
    skip_secrets: Option<bool>,
    max_clips: Option<u32>,
    max_days: Option<u32>,
}

#[derive(Serialize)]
struct Card {
    id: i64,
    kind: Kind,
    face: Face,
    title: Option<Arc<str>>,
    noted: bool,
    pinned: bool,
    secret: bool,
    used_at: Millis,
    copied_at: Millis,
    group: Option<i64>,
    app: Option<i64>,
    /// The other device it was copied on.
    device: Option<Arc<str>>,
    site: Option<Arc<str>>,
    image: Option<(u32, u32)>,
    chars: u32,
    lines: u32,
    size: u64,
}

impl Card {
    fn new(row: ClipRow) -> Card {
        Card {
            id: row.id.0,
            kind: row.kind,
            face: Face::of(row.kind, row.language.as_deref(), row.sensitive, &row.preview),
            title: row.title,
            noted: row.has_note,
            pinned: row.pinned,
            secret: row.sensitive,
            used_at: row.used_at,
            copied_at: row.copied_at,
            group: row.group.map(|group| group.0),
            app: row.app.map(|app| app.0),
            device: row.device,
            site: row.site,
            image: row.image,
            chars: row.chars,
            lines: row.lines,
            size: row.size,
        }
    }
}

/// The clips of the phone, and the connection to the other devices.
pub struct Mobile {
    shared: Arc<Shared>,
    devices: Mutex<Option<Devices>>,
    translator: Translator,
    words: Mutex<Vec<Words>>,
}

/// The languages somebody types in, the main one first, and the files with their lists of words.
#[derive(Debug, Deserialize)]
struct Lists {
    languages: Vec<String>,
    files: Vec<PathBuf>,
}

fn tongues(words: &[Words]) -> Vec<Tongue<'_>> {
    words.iter().map(|Words { language, lexicon, learned }| Tongue { language, lexicon, learned }).collect()
}

/// What the keyboard knows of a language somebody types in.
struct Words {
    language: String,
    lexicon: Lexicon,
    learned: Learned,
}

/// The files with what was learned begin like this. They end with the language.
const LEARNED: &str = "learned.";

impl Words {
    fn save(&mut self) {
        if let Err(error) = self.learned.save() {
            log::warn!("what the keyboard learned was not stored: {error}");
        }
    }
}

struct Shared {
    dir: PathBuf,
    /// The name the maker gave the phone.
    model: String,
    writer: Mutex<Store>,
    reader: Mutex<Store>,
    settings: Mutex<Settings>,
    status: Mutex<Status>,
    fresh: Mutex<u32>,
    listener: Listener,
}

/// Minutes between local time and UTC. The app knows them, and says so when it starts.
static OFFSET: AtomicI32 = AtomicI32::new(0);

pub fn set_utc_offset(minutes: i32) {
    OFFSET.store(minutes, Ordering::Relaxed);
}

fn start_of(day: i64) -> Millis {
    day * 86_400_000 - Millis::from(OFFSET.load(Ordering::Relaxed)) * 60_000
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn ids(ids: Vec<i64>) -> Vec<ClipId> {
    ids.into_iter().map(ClipId).collect()
}

impl Home for Shared {
    fn run(&self, job: Job) {
        job(&mut lock(&self.writer));
        self.tidy_sometimes();
    }

    fn limits(&self) -> History {
        lock(&self.settings).history.clone()
    }

    fn tell(&self, event: Event) {
        match event {
            Event::Changed => self.say("clips"),
            Event::Status(status) => {
                *lock(&self.status) = status;
                self.say("devices");
            }
            Event::Joined => {
                self.change_settings(|settings| settings.devices.on = true);
                self.say("devices");
            }
            Event::Removed => {
                self.forget_devices();
                self.say("removed");
            }
        }
    }
}

impl Shared {
    fn say(&self, what: &str) {
        (self.listener)(what);
    }

    fn change_settings(&self, change: impl FnOnce(&mut Settings)) {
        let settings = {
            let mut settings = lock(&self.settings);
            change(&mut settings);
            settings.clone()
        };
        if let Err(error) = settings.save(&self.dir.join(SETTINGS)) {
            log::warn!("the settings were not saved: {error}");
        }
    }

    fn forget_devices(&self) {
        *lock(&self.status) = Status::default();
        if let Err(error) = fs::remove_file(self.dir.join(KEY)) {
            log::warn!("the key of this device is still there: {error}");
        }
        self.change_settings(|settings| settings.devices.on = false);
    }

    fn tidy_sometimes(&self) {
        {
            let mut fresh = lock(&self.fresh);
            *fresh += 1;
            if *fresh < PRUNE_EVERY {
                return;
            }
        }
        if let Err(error) = self.tidy() {
            log::warn!("old clips were not removed: {error}");
        }
    }

    fn tidy(&self) -> Result<()> {
        *lock(&self.fresh) = 0;
        let limits = self.limits();
        let now = time::now();
        let mut store = lock(&self.writer);
        store.purge_deleted(now - UNDO_TIME)?;
        store.forget_deleted(now)?;
        store.prune(&limits, now)?;
        while store.sort_by_topic(200)?.0 == 200 {}
        Ok(())
    }

    fn device_name(&self) -> String {
        let name = lock(&self.settings).devices.name.trim().to_owned();
        if name.is_empty() { self.model.clone() } else { name }
    }
}

impl Mobile {
    /// Opens the clips in `dir`. `model` is the name of the phone.
    pub fn open(dir: &Path, model: &str, listener: Listener) -> std::result::Result<Mobile, String> {
        let open = || -> Result<Mobile> {
            let writer = Store::open(dir)?;
            let reader = Store::open_reader(dir)?;
            let shared = Shared {
                dir: dir.to_owned(),
                model: model.to_owned(),
                writer: Mutex::new(writer),
                reader: Mutex::new(reader),
                settings: Mutex::new(Settings::peek(&dir.join(SETTINGS)).unwrap_or_default()),
                status: Mutex::default(),
                fresh: Mutex::new(0),
                listener,
            };
            shared.tidy()?;
            Ok(Mobile {
                shared: Arc::new(shared),
                devices: Mutex::new(None),
                translator: Translator::default(),
                words: Mutex::default(),
            })
        };
        open().map_err(|error| error.to_string())
    }

    /// Answers a request. Something that went wrong is told in `error`.
    pub fn call(&self, request: &str) -> String {
        let answer =
            serde_json::from_str(request).map_err(Error::from).and_then(|request| self.answer(request));
        let answer = answer.unwrap_or_else(|error| {
            log::warn!("a request failed: {error}");
            json!({ "error": error.to_string() })
        });
        answer.to_string()
    }

    /// The small picture of a clip as PNG.
    pub fn thumbnail(&self, id: i64) -> Option<Vec<u8>> {
        lock(&self.shared.reader).thumbnail(ClipId(id)).ok().flatten()
    }

    /// The whole picture of a clip as PNG.
    pub fn picture(&self, id: i64) -> Option<Vec<u8>> {
        lock(&self.shared.reader).payload(ClipId(id), &Format::Png).ok().flatten()
    }

    pub fn icon(&self, app: i64) -> Option<Vec<u8>> {
        lock(&self.shared.reader).app_icon(AppId(app)).ok().flatten()
    }

    pub fn set_icon(&self, key: &str, name: &str, png: &[u8]) {
        let app = SourceApp { key: key.to_owned(), name: name.to_owned() };
        if let Err(error) = lock(&self.shared.writer).set_app_icon(&app, png) {
            log::warn!("an icon was not stored: {error}");
        }
    }

    /// Stores a picture, which has to be a PNG. Returns the number of its clip.
    pub fn add_picture(&self, png: Vec<u8>, app: Option<(String, String)>) -> Option<i64> {
        match self.store(vec![Payload::new(Format::Png, png)], app, false) {
            Ok(Ingested::Added(row) | Ingested::Bumped(row)) => Some(row.id.0),
            Ok(Ingested::Skipped(_)) => None,
            Err(error) => {
                log::warn!("a picture was not stored: {error}");
                None
            }
        }
    }

    fn store(
        &self,
        payloads: Vec<Payload>,
        app: Option<(String, String)>,
        on_purpose: bool,
    ) -> Result<Ingested> {
        let source = app.map(|(key, name)| SourceApp { key, name });
        let capture = Capture { payloads, source, source_url: None, at: time::now() };
        let mut settings = lock(&self.shared.settings).capture.clone();
        settings.skip_secrets &= !on_purpose;
        let stored = {
            let mut store = lock(&self.shared.writer);
            let stored = store.ingest(&capture, &settings)?;
            store.sort_by_topic(1)?;
            stored
        };
        self.shared.tidy_sometimes();
        self.changed();
        Ok(stored)
    }

    /// The app shows something else now, and the other devices hear of it.
    fn changed(&self) {
        self.shared.say("clips");
        if let Some(devices) = &*lock(&self.devices) {
            devices.changed();
        }
    }

    fn change<R>(&self, change: impl FnOnce(&mut Store) -> copyard_core::store::Result<R>) -> Result<R> {
        let result = change(&mut lock(&self.shared.writer))?;
        self.changed();
        Ok(result)
    }

    /// `missing` says that the list of a language is not there yet.
    fn with_words(&self, lists: &Lists, act: impl FnOnce(&mut [Words]) -> Value) -> Value {
        let mut words = lock(&self.words);
        if !words.iter().map(|words| &words.language).eq(&lists.languages) {
            words.drain(..).for_each(|mut words| words.save());
            for (language, file) in lists.languages.iter().zip(&lists.files) {
                let Ok(lexicon) = Lexicon::load(file) else {
                    words.clear();
                    return json!({ "missing": true });
                };
                let learned = Learned::load(&self.shared.dir.join(format!("{LEARNED}{language}")));
                words.push(Words { language: language.clone(), lexicon, learned });
            }
        }
        if words.is_empty() { Value::Null } else { act(&mut words) }
    }

    fn answer(&self, request: Request) -> Result<Value> {
        let done = Value::Null;
        Ok(match request {
            Request::Language { code } => {
                lang::choose(&code, &[]);
                done
            }
            Request::Translate { folders, text } => match self.translator.translate(folders, text) {
                Ok(text) => json!({ "text": text }),
                Err(error) => json!({ "refused": error }),
            },
            Request::Guess { lists, text } => self.with_words(&lists, |words| {
                let guess = words::guess(&tongues(words), &text);
                json!({ "typed": guess.typed, "words": guess.words, "fix": guess.fix })
            }),
            Request::Glide { lists, text, letters, places, path, width, large } => {
                let keys = glide::Keys::new(&letters, &places, width);
                self.with_words(
                    &lists,
                    |words| json!({ "words": words::glide(&tongues(words), &text, &keys, &path, large) }),
                )
            }
            Request::Learn { lists, text } => self.with_words(&lists, |words| {
                // A word belongs to the language that knows it, and otherwise to the main one.
                let at =
                    words.iter().position(|words| words::knows_last(&words.lexicon, &text, &words.language));
                let words = &mut words[at.unwrap_or(0)];
                words::learn(&mut words.learned, &text, &words.language);
                Value::Null
            }),
            Request::OwnWords { lists } => self.with_words(&lists, |words| {
                let own =
                    words.iter().flat_map(|words| words.learned.own_words(&words.lexicon, &words.language));
                json!({ "words": own.collect::<Vec<_>>() })
            }),
            Request::Unlearn { word: None, .. } => {
                lock(&self.words).clear();
                for file in fs::read_dir(&self.shared.dir).into_iter().flatten().flatten() {
                    if file.file_name().to_string_lossy().starts_with(LEARNED) {
                        let _ = fs::remove_file(file.path());
                    }
                }
                done
            }
            Request::Unlearn { lists, word: Some(word) } => self.with_words(&lists, |words| {
                words.iter_mut().for_each(|words| words.learned.forget(&word, &words.language));
                Value::Null
            }),
            Request::Rest => {
                self.translator.forget();
                lock(&self.words).drain(..).for_each(|mut words| words.save());
                done
            }
            Request::Overview => self.overview()?,
            Request::List { text, scope, kinds, offset, limit } => {
                self.list(&text, scope, &kinds, offset, limit)?
            }
            Request::Detail { id } => self.detail(ClipId(id))?,
            Request::Parts { id } => self.parts(ClipId(id))?,
            Request::Changed { id, way } => {
                let text = lock(&self.shared.reader).text(ClipId(id))?;
                match Transform::ALL.get(way).map(|way| way.apply(&text)) {
                    Some(Ok(text)) => json!({ "text": text }),
                    Some(Err(error)) => json!({ "refused": error.to_string() }),
                    None => done,
                }
            }
            Request::Add { text, html, app, title, group, on_purpose } => {
                let mut payloads = Vec::new();
                payloads.extend(text.map(|text| Payload::text(&text.replace("\r\n", "\n"))));
                payloads.extend(html.map(|html| Payload::new(Format::Html, html.into_bytes())));
                match self.store(payloads, app, on_purpose)? {
                    Ingested::Added(row) | Ingested::Bumped(row) => {
                        if let Some(title) = title {
                            self.change(|store| store.set_title(row.id, &title))?;
                        }
                        if let Some(group) = group {
                            self.change(|store| store.set_group(&[row.id], Some(GroupId(group))))?;
                        }
                        json!({ "id": row.id, "secret": row.sensitive })
                    }
                    Ingested::Skipped(reason) => json!({ "skipped": format!("{reason:?}") }),
                }
            }
            Request::Used { id } => {
                self.change(|store| store.touch(ClipId(id), time::now()))?;
                done
            }
            Request::Pin { ids: clips, on } => {
                self.change(|store| store.set_pinned(&ids(clips), on))?;
                done
            }
            Request::File { ids: clips, group } => {
                self.change(|store| store.set_group(&ids(clips), group.map(GroupId)))?;
                done
            }
            Request::Title { id, text } => {
                self.change(|store| store.set_title(ClipId(id), &text))?;
                done
            }
            Request::Note { id, text } => {
                self.change(|store| store.set_note(ClipId(id), &text))?;
                done
            }
            Request::Text { id, text } => {
                if !text.trim().is_empty() {
                    self.change(|store| store.set_text(ClipId(id), &text))?;
                }
                done
            }
            Request::Delete { ids: clips } => {
                self.change(|store| store.delete(&ids(clips), time::now()))?;
                done
            }
            Request::Restore { ids: clips } => {
                self.change(|store| store.restore(&ids(clips)))?;
                done
            }
            Request::AddGroup { name, color, parent } => {
                let id = self.change(|store| {
                    let used: Vec<GroupColor> = store.groups()?.iter().map(|group| group.color).collect();
                    let color = color.map_or_else(|| GroupColor::next(&used), GroupColor::from_u8);
                    store.add_group(&name, color, parent.map(GroupId))
                })?;
                json!({ "id": id })
            }
            Request::ChangeGroup { id, name, color } => {
                self.change(|store| store.update_group(GroupId(id), &name, GroupColor::from_u8(color)))?;
                done
            }
            Request::DeleteGroup { id } => {
                self.change(|store| store.delete_group(GroupId(id)))?;
                done
            }
            Request::Settings => self.settings()?,
            Request::ChangeSettings { settings } => {
                self.choose(settings);
                self.settings()?
            }
            Request::Connect { on } => {
                if on && lock(&self.shared.settings).devices.on {
                    self.connect()?;
                    if let Some(devices) = &*lock(&self.devices) {
                        devices.look();
                    }
                } else if !on {
                    self.disconnect();
                }
                done
            }
            Request::Devices => self.status(),
            Request::AddDevice { on } => {
                if on {
                    self.connect()?;
                }
                self.with_devices(|devices| devices.add(on));
                if !on && !lock(&self.shared.settings).devices.on {
                    self.disconnect();
                }
                self.status()
            }
            Request::UseTicket { ticket } => {
                self.with_devices(|devices| devices.use_ticket(ticket));
                done
            }
            Request::PickDevice { key } => {
                self.with_devices(|devices| devices.pick(key));
                done
            }
            Request::ConfirmDevice { same } => {
                self.with_devices(|devices| devices.confirm(same));
                done
            }
            Request::RenameDevice { key, name } => {
                self.with_devices(|devices| devices.rename(key, name));
                done
            }
            Request::RemoveDevice { key } => {
                self.with_devices(|devices| devices.remove(key));
                done
            }
            Request::LeaveDevices => {
                let devices = lock(&self.devices).take();
                if let Some(devices) = devices {
                    let _ = devices.leave().blocking_recv();
                }
                self.shared.forget_devices();
                self.shared.say("devices");
                done
            }
            Request::Tidy => {
                self.shared.tidy()?;
                done
            }
        })
    }

    fn overview(&self) -> Result<Value> {
        let store = lock(&self.shared.reader);
        let (groups, counts, apps) = (store.groups()?, store.counts()?, store.apps()?);
        let depth = |group: &Group| {
            let mut depth = 0;
            let mut parent = group.parent;
            while let Some(outer) = parent.and_then(|parent| groups.iter().find(|group| group.id == parent)) {
                depth += 1;
                parent = outer.parent;
            }
            depth
        };
        let groups: Vec<Value> = groups
            .iter()
            .map(|group| {
                json!({
                    "id": group.id, "name": &*group.name, "color": group.color as u8, "count": group.count,
                    "parent": group.parent, "depth": depth(group),
                })
            })
            .collect();
        let topics = counts.topics.iter();
        let topics: Vec<Value> = topics
            .map(|(topic, count)| json!({ "id": *topic as u8, "name": lang::text(topic.label()), "count": count }))
            .collect();
        let apps: Vec<Value> =
            apps.iter().map(|app| json!({ "id": app.id, "key": &*app.key, "name": &*app.name })).collect();
        Ok(json!({
            "groups": groups, "topics": topics, "apps": apps, "all": counts.all, "pinned": counts.pinned,
            "kinds": counts.kinds, "bytes": counts.bytes,
        }))
    }

    fn list(&self, text: &str, scope: Where, kinds: &[u8], offset: usize, limit: usize) -> Result<Value> {
        let store = lock(&self.shared.reader);
        let (apps, groups) = (store.apps()?, store.groups()?);
        let scope = match scope {
            Where::All => Scope::All,
            Where::Pinned => Scope::Pinned,
            Where::Group(id) => Scope::Group(GroupId(id)),
            Where::Topic(number) => Topic::from_u8(number).map_or(Scope::All, Scope::Topic),
        };
        let kinds: Vec<Kind> = kinds.iter().map(|kind| Kind::from_u8(*kind)).collect();
        let base = Query { scope, kinds: KindSet::of(&kinds), ..Query::default() };
        let mut query = search::parse(text, &base, &apps, &groups, time::now());
        let mut page = store.page(&query, offset, limit)?;
        // Nothing has these words, but they may say something: “links from yesterday”.
        if page.total == 0
            && !text.trim().is_empty()
            && let Some(other) = meant(text, &base, &apps, &groups)
        {
            page = store.page(&other, offset, limit)?;
            query = other;
        }
        let close = if page.total == 0 { store.close_to(&query)? } else { None };
        let cards: Vec<Card> = page.rows.into_iter().map(Card::new).collect();
        let close = close.and_then(|close| close.words.into_iter().next()).map(|(word, _)| word);
        Ok(json!({ "total": page.total, "clips": cards, "close": close }))
    }

    fn detail(&self, id: ClipId) -> Result<Value> {
        let detail = lock(&self.shared.reader).detail(id)?;
        let end = detail.text.floor_char_boundary(MAX_TEXT);
        Ok(json!({
            "text": &detail.text[..end],
            "whole": end == detail.text.len(),
            "html": detail.row.rich,
            "note": detail.note,
            "url": detail.source_url,
            "card": Card::new(detail.row),
        }))
    }

    fn parts(&self, id: ClipId) -> Result<Value> {
        let detail = lock(&self.shared.reader).detail(id)?;
        let is_text = !matches!(detail.row.kind, Kind::Image | Kind::Files);
        let text = if is_text && !detail.row.sensitive { &*detail.text } else { "" };
        let pieces: Vec<Value> = pieces(text)
            .iter()
            .map(|piece| {
                json!({ "kind": piece.kind, "name": lang::text(piece.kind.label()), "text": piece.to_paste() })
            })
            .collect();
        let splits: Vec<Value> = splits(text, detail.row.kind == Kind::Code)
            .into_iter()
            .map(|split| json!({ "part": split.part.name(), "parts": split.parts }))
            .collect();
        let ways: Vec<Value> = Transform::ALL
            .iter()
            .enumerate()
            .filter(|(_, way)| !text.is_empty() && way.suits(text))
            .map(|(place, way)| {
                json!({ "way": place, "name": lang::text(way.label()), "section": lang::text(way.section()) })
            })
            .collect();
        Ok(json!({ "pieces": pieces, "splits": splits, "ways": ways }))
    }

    /// The formatted version of a clip, for apps that can take it.
    pub fn html(&self, id: i64) -> Option<String> {
        let html = lock(&self.shared.reader).payload(ClipId(id), &Format::Html).ok().flatten()?;
        String::from_utf8(html).ok()
    }

    fn settings(&self) -> Result<Value> {
        let settings = lock(&self.shared.settings).clone();
        let chosen = Chosen {
            name: Some(self.shared.device_name()),
            anywhere: Some(settings.devices.anywhere),
            skip_secrets: Some(settings.capture.skip_secrets),
            max_clips: Some(settings.history.max_clips),
            max_days: Some(settings.history.max_days),
        };
        Ok(serde_json::to_value(chosen)?)
    }

    fn choose(&self, chosen: Chosen) {
        let before = lock(&self.shared.settings).devices.clone();
        self.shared.change_settings(|settings| {
            let (devices, history) = (&mut settings.devices, &mut settings.history);
            devices.name = chosen.name.unwrap_or(std::mem::take(&mut devices.name));
            devices.anywhere = chosen.anywhere.unwrap_or(devices.anywhere);
            settings.capture.skip_secrets = chosen.skip_secrets.unwrap_or(settings.capture.skip_secrets);
            history.max_clips = chosen.max_clips.unwrap_or(history.max_clips);
            history.max_days = chosen.max_days.unwrap_or(history.max_days);
        });
        let after = lock(&self.shared.settings).devices.clone();
        if before.name != after.name
            && let Ok(secret) = secret(&self.shared.dir)
        {
            let name = self.shared.device_name();
            let me = Me { secret, name: String::new(), system: String::new() };
            self.with_devices(|devices| devices.rename(me.key(), name));
        }
        if before.anywhere != after.anywhere && lock(&self.devices).is_some() {
            self.disconnect();
            if let Err(error) = self.connect() {
                log::warn!("the other devices cannot be reached: {error}");
            }
        }
    }

    fn connect(&self) -> Result<()> {
        let mut devices = lock(&self.devices);
        if devices.is_some() {
            return Ok(());
        }
        let chosen = lock(&self.shared.settings).devices.clone();
        let reach = match (chosen.anywhere, chosen.relay.trim()) {
            (false, _) => Reach::Nearby,
            (true, "") => Reach::Anywhere,
            (true, relay) => Reach::Relay(relay.to_owned()),
        };
        let me = Me {
            secret: secret(&self.shared.dir)?,
            name: self.shared.device_name(),
            system: "android".to_owned(),
        };
        *devices = Some(Devices::start(me, reach, self.shared.clone())?);
        Ok(())
    }

    fn disconnect(&self) {
        *lock(&self.devices) = None;
        let mut status = lock(&self.shared.status);
        for device in &mut status.devices {
            (device.is_connected, device.coming) = (false, 0);
        }
        status.adding = None;
        drop(status);
        self.shared.say("devices");
    }

    fn with_devices(&self, act: impl FnOnce(&Devices)) {
        if let Some(devices) = &*lock(&self.devices) {
            act(devices);
        }
    }

    fn status(&self) -> Value {
        let status = lock(&self.shared.status).clone();
        let on = lock(&self.shared.settings).devices.on;
        let devices: Vec<Value> = status
            .devices
            .iter()
            .map(|device| {
                json!({
                    "key": device.key, "name": device.name, "system": device.system,
                    "connected": device.is_connected, "seen_at": device.seen_at, "coming": device.coming,
                })
            })
            .collect();
        let adding = status.adding.map(|adding| {
            let nearby: Vec<Value> = adding
                .nearby
                .iter()
                .map(|device| json!({ "key": device.key, "name": device.name, "system": device.system }))
                .collect();
            let asking = adding.asking.map(|asking| {
                json!({
                    "name": asking.name, "system": asking.system, "code": asking.code,
                    "confirmed": asking.is_confirmed,
                })
            });
            let (added, failed) = match adding.result {
                Some(Ok(name)) => (Some(name), None),
                Some(Err(error)) => (None, Some(word_for(error))),
                None => (None, None),
            };
            json!({ "ticket": adding.ticket, "nearby": nearby, "asking": asking, "added": added, "failed": failed })
        });
        json!({ "on": on, "devices": devices, "adding": adding, "problem": status.problem })
    }
}

fn word_for(error: AddError) -> &'static str {
    match error {
        AddError::NoTicket => "no_ticket",
        AddError::Unreachable => "unreachable",
        AddError::Refused => "refused",
    }
}

/// What the words say, if they say something.
fn meant(text: &str, base: &Query, apps: &[App], groups: &[Group]) -> Option<Query> {
    let now = time::now();
    let today = (now + Millis::from(OFFSET.load(Ordering::Relaxed)) * 60_000).div_euclid(86_400_000);
    let meaning = meaning::read(text, apps, groups, &Calendar { now, today, start_of });
    if meaning.is_empty() {
        return None;
    }
    let mut query = Query { text: meaning.rest.clone(), ..base.clone() };
    for sense in &meaning.senses {
        sense.narrow(&mut query);
    }
    Some(query)
}

/// The key of this device. Android keeps the folder from other apps.
fn secret(dir: &Path) -> io::Result<[u8; 32]> {
    let file = dir.join(KEY);
    if let Ok(key) = fs::read(&file)
        && let Ok(key) = <[u8; 32]>::try_from(key)
    {
        return Ok(key);
    }
    let key = Me::new_secret();
    fs::write(&file, key)?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Phone {
        mobile: Mobile,
        dir: PathBuf,
        said: Arc<Mutex<Vec<String>>>,
    }

    impl Phone {
        fn new(name: &str) -> Phone {
            let dir = std::env::temp_dir().join(format!("copyard-phone-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            let said = Arc::new(Mutex::new(Vec::new()));
            let heard = said.clone();
            let listener = Box::new(move |what: &str| lock(&heard).push(what.to_owned()));
            Phone { mobile: Mobile::open(&dir, name, listener).unwrap(), dir, said }
        }

        fn ask(&self, request: Value) -> Value {
            let answer: Value = serde_json::from_str(&self.mobile.call(&request.to_string())).unwrap();
            assert!(answer.get("error").is_none(), "{request}: {answer}");
            answer
        }

        fn add(&self, text: &str) -> i64 {
            self.ask(json!({ "do": "add", "text": text, "app": ["org.chat", "Chat"] }))["id"]
                .as_i64()
                .unwrap()
        }

        fn list(&self, request: Value) -> Vec<Value> {
            let mut request = request;
            request["do"] = "list".into();
            request["limit"] = 50.into();
            self.ask(request)["clips"].as_array().unwrap().clone()
        }
    }

    impl Drop for Phone {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn clips_come_in_and_can_be_changed() {
        let phone = Phone::new("clips");
        let first = phone.add("Gate B7");
        let second = phone.add("https://github.com/umutkocak/copyard/pull/42");
        assert!(lock(&phone.said).contains(&"clips".to_owned()));

        let clips = phone.list(json!({}));
        assert_eq!(clips[0]["face"]["badge"], "PR #42");
        assert_eq!(clips[1]["face"], json!({ "face": "short", "text": "Gate B7" }));

        let group = phone.ask(json!({ "do": "add_group", "name": "Trip", "color": null, "parent": null }));
        phone.ask(json!({ "do": "file", "ids": [first], "group": group["id"] }));
        phone.ask(json!({ "do": "pin", "ids": [second], "on": true }));
        phone.ask(json!({ "do": "title", "id": first, "text": "My gate" }));
        let id = group["id"].as_i64().unwrap();
        assert_eq!(phone.list(json!({ "scope": { "group": id } }))[0]["title"], "My gate");
        assert_eq!(phone.list(json!({ "scope": "pinned" })).len(), 1);
        assert_eq!(phone.list(json!({ "kinds": [1] })).len(), 1);
        assert_eq!(phone.list(json!({ "text": "gate" })).len(), 1);
        assert_eq!(phone.list(json!({ "text": "links from today" })).len(), 1);

        let overview = phone.ask(json!({ "do": "overview" }));
        assert_eq!((&overview["all"], &overview["pinned"]), (&json!(2), &json!(1)));
        assert_eq!(overview["groups"][0]["name"], "Trip");
        assert_eq!(overview["apps"][0]["name"], "Chat");

        phone.ask(json!({ "do": "delete", "ids": [first] }));
        assert_eq!(phone.list(json!({})).len(), 1);
        phone.ask(json!({ "do": "restore", "ids": [first] }));
        assert_eq!(phone.ask(json!({ "do": "detail", "id": first }))["text"], "Gate B7");
    }

    #[test]
    fn a_password_never_leaves_in_a_list() {
        let phone = Phone::new("secrets");
        let id = phone.add("hT7#kQ9!xZ2pL");
        let clips = phone.list(json!({}));
        assert_eq!(clips[0]["secret"], true);
        assert!(!clips[0].to_string().contains("hT7"));
        // Whoever opens it gets to see it.
        assert_eq!(phone.ask(json!({ "do": "detail", "id": id }))["text"], "hT7#kQ9!xZ2pL");

        phone.ask(json!({ "do": "change_settings", "settings": { "skip_secrets": true } }));
        let skipped = phone.ask(json!({ "do": "add", "text": "9vT!x2@LmQ4zW" }));
        assert_eq!(skipped["skipped"], "Secret");
        let kept = phone.ask(json!({ "do": "add", "text": "9vT!x2@LmQ4zW", "on_purpose": true }));
        assert_eq!(kept["secret"], true);
    }

    #[test]
    fn a_clip_has_parts_and_can_be_changed() {
        let phone = Phone::new("parts");
        let text = "Name: Ada Lovelace\nPhone: +90 212 555 01 23\nMail: ada@example.org";
        let id = phone.add(text);
        let parts = phone.ask(json!({ "do": "parts", "id": id }));
        let pieces = parts["pieces"].as_array().unwrap().iter();
        let kinds: Vec<&str> = pieces.map(|piece| piece["kind"].as_str().unwrap()).collect();
        assert!(kinds.contains(&"phone") && kinds.contains(&"email"), "{parts}");
        assert!(!parts["splits"].as_array().unwrap().is_empty());
        assert!(parts["ways"].as_array().unwrap().iter().any(|way| way["way"] == 0));
        let changed = phone.ask(json!({ "do": "changed", "id": id, "way": 0 }));
        assert_eq!(changed["text"], text.to_uppercase());

        let secret = phone.add("hT7#kQ9!xZ2pL");
        let parts = phone.ask(json!({ "do": "parts", "id": secret }));
        assert_eq!(parts, json!({ "pieces": [], "splits": [], "ways": [] }));
    }

    #[test]
    fn a_bad_request_is_told() {
        let phone = Phone::new("bad");
        for request in ["", "{}", "{\"do\":\"nothing\"}", "{\"do\":\"detail\",\"id\":9}"] {
            let answer: Value = serde_json::from_str(&phone.mobile.call(request)).unwrap();
            assert!(answer["error"].is_string(), "{request}");
        }
    }

    #[test]
    fn two_phones_connect_by_ticket() {
        let phones = [Phone::new("one"), Phone::new("two")];
        phones[0].add("from the first");
        phones[1].add("from the second");
        for phone in &phones {
            phone.ask(json!({ "do": "add_device", "on": true }));
        }
        let until = |what: &str, is_done: &dyn Fn() -> bool| {
            for _ in 0..1000 {
                if is_done() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            panic!("waited too long for {what}");
        };
        let status = |phone: &Phone| phone.ask(json!({ "do": "devices" }));
        until("a ticket", &|| {
            status(&phones[0])["adding"]["ticket"].as_str().is_some_and(|text| !text.is_empty())
        });
        let ticket = status(&phones[0])["adding"]["ticket"].clone();
        phones[1].ask(json!({ "do": "use_ticket", "ticket": ticket }));
        until("the clips", &|| phones.iter().all(|phone| phone.list(json!({})).len() == 2));
        for phone in &phones {
            phone.ask(json!({ "do": "add_device", "on": false }));
            assert_eq!(status(phone)["on"], true);
        }
        let other = phones[0].list(json!({}));
        assert!(other.iter().any(|clip| clip["device"] == "two"));

        // Away from the app and back again.
        phones[1].ask(json!({ "do": "connect", "on": false }));
        phones[0].add("meanwhile");
        phones[1].ask(json!({ "do": "connect", "on": true }));
        until("the new clip", &|| phones[1].list(json!({})).len() == 3);

        phones[1].ask(json!({ "do": "leave_devices" }));
        assert_eq!(status(&phones[1])["on"], false);
        until("it is forgotten", &|| status(&phones[0])["devices"].as_array().unwrap().is_empty());
    }
}
