//! Newer versions of Copyard. They are only looked for when the user wants that, by hand or
//! once a day.

use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

use copyard_core::{Millis, exchange::Progress, time};
use copyard_platform::{download, setup};
use gpui::{AppContext, AsyncApp, Context, Task, WeakEntity};
use serde::Deserialize;

use super::{
    Change, Model,
    job::{Job, Report, in_background},
};

/// Where Copyard lives on the internet.
pub const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// The version that is running, as people read it.
pub const THIS: &str = env!("CARGO_PKG_VERSION");

/// Where people read what is new in this version.
pub const PAGE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/tag/v", env!("CARGO_PKG_VERSION"));

/// Everything that was published. The newest entry alone would not do: the word list has a
/// release of its own, which is no version of Copyard.
const LIST: &str = "https://api.github.com/repos/umutkocak/copyard/releases?per_page=30";
const MOST: u64 = 4 << 20;

/// The last answer. The file is as old as the answer is.
const ANSWER: &str = "releases.json";
/// The installer among the files of a release. Its name is the same in every version.
const SETUP: &str = "Copyard-windows-x64-setup.exe";

/// The version that was last tried without the user.
const TRIED: &str = "tried";

const DAY: Millis = 24 * 60 * 60 * 1000;

/// How often Copyard looks whether a day is over, and how long it lets the start alone.
const PAUSE: Duration = Duration::from_hours(1);
const AFTER_START: Duration = Duration::from_secs(20);

#[derive(Default)]
pub struct Updates {
    /// Where the answers are kept. Tests and pictures have no place for them and never ask.
    folder: Option<PathBuf>,
    /// When the last answer came.
    pub answered: Option<Millis>,
    /// The newest version, if it is newer than this one.
    pub newer: Option<Release>,
    /// The question of the user, until it is answered.
    pub question: Option<Job<(), Trouble>>,
    /// The installer of the newer version on its way here.
    pub arrival: Option<Job<(), Trouble>>,
    /// Whether this version has just taken the place of an older one.
    pub is_new: bool,
    daily: Option<Task<()>>,
}

impl Updates {
    pub fn new(folder: Option<PathBuf>) -> Updates {
        Updates { folder, ..Updates::default() }
    }

    pub fn is_asking(&self) -> bool {
        self.question.as_ref().is_some_and(Job::is_running)
    }

    /// Whether the last answer is older than a day. One from a time that is yet to come is from a
    /// clock that was wrong.
    fn is_due(&self, now: Millis) -> bool {
        self.answered.is_none_or(|then| !(0..DAY).contains(&(now - then)))
    }
}

/// A version like 0.2.0. One with an addition, like 0.2.0-rc.1, comes right before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    numbers: [u32; 3],
    is_finished: bool,
}

impl Version {
    fn read(text: &str) -> Option<Version> {
        let (numbers, is_finished) = match text.split_once('-') {
            Some((numbers, _)) => (numbers, false),
            None => (text, true),
        };
        let mut parts = numbers.split('.').map(|part| part.parse().ok());
        let numbers = [parts.next()??, parts.next()??, parts.next()??];
        parts.next().is_none().then_some(Version { numbers, is_finished })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let [major, minor, patch] = self.numbers;
        write!(f, "{major}.{minor}.{patch}")
    }
}

/// A finished version that was published.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    tag: String,
    /// Its installer, where Copyard can use it without the user.
    setup: Option<Setup>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Setup {
    bytes: u64,
    sha256: [u8; 32],
}

impl Release {
    /// Where people read what is new in it, and get it.
    pub fn page(&self) -> String {
        format!("{REPOSITORY}/releases/tag/{}", self.tag)
    }

    pub fn installs_itself(&self) -> bool {
        self.setup.is_some()
    }

    /// A version for pictures, as an installed or a portable copy sees it.
    #[cfg(feature = "snapshots")]
    pub fn demo(is_installed: bool) -> Release {
        let version = Version { numbers: [0, 2, 0], is_finished: true };
        let setup = Setup { bytes: 9 << 20, sha256: [0; 32] };
        Release { version, tag: "v0.2.0".to_owned(), setup: is_installed.then_some(setup) }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum Trouble {
    #[error(transparent)]
    Download(#[from] download::Error),
    #[error("no version was published yet")]
    NoneYet,
    #[error("github.com has answered too often")]
    TooOften,
    #[error("the answer cannot be read: {0}")]
    Answer(#[from] serde_json::Error),
    #[error(transparent)]
    Setup(#[from] copyard_platform::Error),
    #[error(transparent)]
    Io(#[from] io::Error),
}

impl Model {
    pub fn updates(&self) -> &Updates {
        &self.updates
    }

    #[cfg(feature = "snapshots")]
    pub fn updates_mut(&mut self) -> &mut Updates {
        &mut self.updates
    }

    /// Reads the last answer and goes on looking once a day, if the user wants that.
    pub(super) fn open_updates(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.updates.folder.clone() else { return };
        let kept = cx.background_spawn(async move {
            remove_setups(&folder);
            let file = folder.join(ANSWER);
            let answered = fs::metadata(&file).ok()?.modified().ok()?;
            Some((time::from_system(answered), newer(&fs::read(file).ok()?, setup::is_installed()).ok()?))
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let Some((answered, newer)) = kept.await else { return };
            let _ = this.update(cx, |this, cx| this.note_answer(answered, newer, cx));
        })
        .detach();
        self.look_daily(AFTER_START, cx);
    }

    /// Follows the setting that lets Copyard look for a newer version once a day.
    pub(super) fn look_daily(&mut self, wait: Duration, cx: &mut Context<Self>) {
        let general = &self.settings.general;
        let wanted = (general.check_for_updates || general.install_updates) && self.updates.folder.is_some();
        if wanted == self.updates.daily.is_some() {
            return;
        }
        self.updates.daily = wanted.then(|| {
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                cx.background_executor().timer(wait).await;
                loop {
                    let looked = this.update(cx, |this, cx| {
                        if this.updates.is_due(time::now()) && !this.updates.is_asking() {
                            this.ask_for_versions(false, cx);
                        }
                    });
                    if looked.is_err() {
                        break;
                    }
                    cx.background_executor().timer(PAUSE).await;
                }
            })
        });
    }

    /// Asks for the newest version because the user wants to know.
    pub fn look_for_update(&mut self, cx: &mut Context<Self>) {
        if !self.updates.is_asking() {
            self.ask_for_versions(true, cx);
        }
    }

    fn ask_for_versions(&mut self, by_hand: bool, cx: &mut Context<Self>) {
        let Some(folder) = self.updates.folder.clone() else { return };
        if by_hand {
            let progress = Progress { done: 0, total: 0 };
            self.updates.question = Some(Job::Running { progress, stop: Arc::default() });
            cx.notify();
        }
        let work = move |_: &mut dyn FnMut(Progress)| ask(&folder);
        in_background("updates", work, cx, move |this, report: Report<_, Trouble>, cx| {
            let report = match report {
                Report::End(Ok(newer)) => {
                    this.note_answer(time::now(), newer, cx);
                    Report::End(Ok(()))
                }
                Report::End(Err(trouble)) => Report::End(Err(trouble)),
                Report::Progress(progress) => Report::Progress(progress),
            };
            // Nobody waits for an answer Copyard asked for on its own.
            if by_hand && let Some(question) = &mut this.updates.question {
                question.hear(report);
            }
            cx.notify();
        });
    }

    /// This version has just taken the place of an older one, because the user wanted that.
    pub fn note_arrived(&mut self, cx: &mut Context<Self>) {
        self.updates.is_new = true;
        cx.notify();
    }

    fn note_answer(&mut self, at: Millis, newer: Option<Release>, cx: &mut Context<Self>) {
        self.updates.answered = Some(at);
        if self.updates.newer != newer {
            self.updates.newer = newer;
            cx.emit(Change::Update);
            cx.notify();
        }
    }

    /// Whether a newer version can come now without anyone doing something. One that did not get here
    /// that way is not tried again. Otherwise Copyard would end and start for ever.
    pub fn has_update_to_install(&self) -> bool {
        let Some(newer) = self.updates.newer.as_ref().filter(|newer| newer.installs_itself()) else {
            return false;
        };
        let tried =
            self.updates.folder.as_ref().and_then(|folder| fs::read_to_string(folder.join(TRIED)).ok());
        self.settings.general.install_updates && tried.is_none_or(|tried| tried != newer.tag)
    }

    /// The same as [`Model::install_update`] while nobody looks.
    pub fn install_update_unseen(&mut self, cx: &mut Context<Self>) {
        let Some((folder, newer)) = self.updates.folder.as_ref().zip(self.updates.newer.as_ref()) else {
            return;
        };
        if let Err(error) = fs::write(folder.join(TRIED), &newer.tag) {
            return log::warn!("the update waits, because nothing can be noted: {error}");
        }
        self.install(true, cx);
    }

    /// Gets the installer of the newer version, which then takes the place of this one.
    pub fn install_update(&mut self, cx: &mut Context<Self>) {
        self.install(false, cx);
    }

    fn install(&mut self, unseen: bool, cx: &mut Context<Self>) {
        let is_busy = self.updates.arrival.as_ref().is_some_and(Job::is_running);
        let Some(folder) = self.updates.folder.clone().filter(|_| !is_busy) else { return };
        let Some(Release { tag, setup: Some(setup), .. }) = self.updates.newer.clone() else { return };
        let stop = Arc::new(AtomicBool::new(false));
        let progress = Progress { done: 0, total: setup.bytes };
        self.updates.arrival = Some(Job::Running { progress, stop: stop.clone() });
        cx.notify();
        let work =
            move |report: &mut dyn FnMut(Progress)| install(&folder, &tag, &setup, unseen, &stop, report);
        in_background("update", work, cx, |this, report, cx| {
            match report {
                Report::End(Err(Trouble::Download(download::Error::Stopped))) => this.updates.arrival = None,
                report => {
                    if let Some(arrival) = &mut this.updates.arrival {
                        arrival.hear(report);
                    }
                }
            }
            cx.notify();
            // The installer waits for that.
            if matches!(this.updates.arrival, Some(Job::Done(()))) {
                cx.quit();
            }
        });
    }
}

/// Gets the list of versions and keeps it.
fn ask(folder: &Path) -> Result<Option<Release>, Trouble> {
    fs::create_dir_all(folder)?;
    let part = folder.join("releases.part");
    let arrived = download::fetch(LIST, &part, MOST, &AtomicBool::new(false), &mut |_| ());
    let answer = match arrived {
        Ok(()) => fs::read(&part)?,
        Err(download::Error::NotThere(said)) if said.ends_with("404") => return Err(Trouble::NoneYet),
        Err(download::Error::NotThere(said)) if said.ends_with("403") || said.ends_with("429") => {
            return Err(Trouble::TooOften);
        }
        Err(error) => return Err(error.into()),
    };
    let newer = newer(&answer, setup::is_installed())?;
    fs::rename(part, folder.join(ANSWER))?;
    Ok(newer)
}

/// What the answer says about one release. All addresses are put together here, so nothing in
/// the answer can lead anywhere else.
#[derive(Deserialize)]
struct Entry {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    /// "sha256:" and the hash.
    digest: Option<String>,
}

/// The newest finished version in the answer, if it is newer than this one.
fn newer(answer: &[u8], is_installed: bool) -> Result<Option<Release>, Trouble> {
    let entries: Vec<Entry> = serde_json::from_slice(answer)?;
    let published = entries.into_iter().filter(|entry| !entry.draft && !entry.prerelease);
    let versions = published.filter_map(|entry| {
        let version = Version::read(entry.tag_name.strip_prefix('v')?)?;
        version.is_finished.then_some((version, entry))
    });
    let Some((version, entry)) = versions.max_by_key(|(version, _)| *version) else {
        return Err(Trouble::NoneYet);
    };
    if Version::read(THIS).is_some_and(|this| version <= this) {
        return Ok(None);
    }
    let setup = entry.assets.into_iter().find(|asset| is_installed && asset.name == SETUP);
    let setup = setup.and_then(|asset| {
        let sha256 = read_hash(asset.digest?.strip_prefix("sha256:")?)?;
        Some(Setup { bytes: asset.size, sha256 })
    });
    Ok(Some(Release { version, tag: entry.tag_name, setup }))
}

fn read_hash(text: &str) -> Option<[u8; 32]> {
    let mut hash = [0; 32];
    if text.len() != 64 || !text.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    for (index, byte) in hash.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[2 * index..2 * index + 2], 16).ok()?;
    }
    Some(hash)
}

fn install(
    folder: &Path,
    tag: &str,
    setup: &Setup,
    unseen: bool,
    stop: &AtomicBool,
    report: &mut dyn FnMut(Progress),
) -> Result<(), Trouble> {
    let file = folder.join(SETUP);
    let address = format!("{REPOSITORY}/releases/download/{tag}/{SETUP}");
    let mut report = |done| report(Progress { done, total: setup.bytes });
    download::fetch(&address, &file, setup.bytes, stop, &mut report)?;
    Ok(setup::run(&file, setup.sha256, unseen)?)
}

/// Installers have done their work once Copyard runs again.
fn remove_setups(folder: &Path) {
    let Ok(files) = fs::read_dir(folder) else { return };
    for file in files.flatten().map(|file| file.path()) {
        if file.extension().is_some_and(|extension| extension == "exe" || extension == "part") {
            // The one that has just started Copyard may still run. It goes the next time.
            let _ = fs::remove_file(file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::read(text).unwrap()
    }

    #[test]
    fn versions_have_an_order() {
        let sorted = ["0.1.0", "0.2.0-rc.1", "0.2.0", "0.10.0", "1.0.0"].map(version);
        assert!(sorted.is_sorted_by(|a, b| a < b), "{sorted:?}");
        assert_eq!(version("0.10.0").to_string(), "0.10.0");
        for wrong in ["", "1", "0.1", "0.1.0.0", "words-1", "0.x.0", "v0.1.0"] {
            assert_eq!(Version::read(wrong), None, "{wrong}");
        }
        assert!(Version::read(THIS).is_some());
    }

    fn entry(tag: &str, state: &str, assets: &str) -> String {
        format!(r#"{{"tag_name":"{tag}","name":"Copyard",{state},"assets":[{assets}],"body":"Fixes"}}"#)
    }

    const OUT: &str = r#""draft":false,"prerelease":false"#;

    #[test]
    fn the_newest_finished_version_counts() {
        let answer = |entries: &[String]| format!("[{}]", entries.join(","));
        let found = |entries: &[String]| newer(answer(entries).as_bytes(), true);
        let words = entry("words-1", OUT, "");
        let this = entry(&format!("v{THIS}"), OUT, "");
        assert!(matches!(found(&[]), Err(Trouble::NoneYet)));
        assert!(matches!(found(std::slice::from_ref(&words)), Err(Trouble::NoneYet)));
        assert_eq!(found(&[words.clone(), this.clone()]).unwrap(), None);
        let entries = [
            words,
            entry("v99.1.0", r#""draft":true,"prerelease":false"#, ""),
            entry("v98.0.0", r#""draft":false,"prerelease":true"#, ""),
            entry("v97.0.0-rc.1", OUT, ""),
            this,
            entry("v9.10.0", OUT, ""),
            entry("v9.9.0", OUT, ""),
        ];
        let release = found(&entries).unwrap().unwrap();
        assert_eq!((release.version, release.installs_itself()), (version("9.10.0"), false));
        assert_eq!(release.page(), "https://github.com/umutkocak/copyard/releases/tag/v9.10.0");
        assert!(matches!(newer(b"{\"message\":\"Not Found\"}", true), Err(Trouble::Answer(_))));
    }

    #[test]
    fn only_an_installer_with_a_hash_is_used_without_the_user() {
        let hash = "0f".repeat(32);
        let asset = |name: &str, digest: &str| {
            entry("v9.0.0", OUT, &format!(r#"{{"name":"{name}","size":7,"digest":{digest}}}"#))
        };
        let setup = |entry: String, is_installed| {
            newer(format!("[{entry}]").as_bytes(), is_installed).unwrap().unwrap().setup
        };
        let good = asset(SETUP, &format!("\"sha256:{hash}\""));
        assert_eq!(setup(good.clone(), true), Some(Setup { bytes: 7, sha256: [15; 32] }));
        // A portable copy leaves it to the user.
        assert_eq!(setup(good, false), None);
        assert_eq!(setup(asset(SETUP, "null"), true), None);
        assert_eq!(setup(asset(SETUP, "\"sha256:0f\""), true), None);
        assert_eq!(setup(asset(SETUP, &format!("\"md5:{hash}\"")), true), None);
        assert_eq!(setup(asset("..\\\\evil.exe", &format!("\"sha256:{hash}\"")), true), None);
    }

    #[test]
    fn a_day_passes_between_two_questions() {
        let is_due = |answered| Updates { answered, ..Updates::default() }.is_due(10 * DAY);
        assert!(is_due(None));
        assert!(!is_due(Some(10 * DAY)) && !is_due(Some(9 * DAY + 1)));
        assert!(is_due(Some(9 * DAY)));
        assert!(is_due(Some(11 * DAY)));
    }

    #[cfg(feature = "snapshots")]
    #[gpui::test]
    fn nobody_is_asked_before_the_user_wants_it(cx: &mut gpui::TestAppContext) {
        let model = cx.update(Model::empty);
        let want = |wanted, cx: &mut gpui::TestAppContext| {
            model.update(cx, |model, cx| {
                model.update_settings(|settings| settings.general.check_for_updates = wanted, cx);
            });
            cx.run_until_parked();
            model.read_with(cx, |model, _| (model.updates.daily.is_some(), model.updates.is_asking()))
        };
        assert_eq!(want(true, cx), (false, false), "tests have no place for an answer");
        assert_eq!(want(false, cx), (false, false));
        let folder = Some(PathBuf::from("nowhere"));
        model.update(cx, |model, _| {
            model.updates = Updates { folder, answered: Some(time::now()), ..Updates::default() };
        });
        assert_eq!(want(true, cx), (true, false), "the last answer is not a day old");
        assert_eq!(want(false, cx), (false, false));
    }

    #[test]
    fn installers_go_and_the_answer_stays() {
        let folder = std::env::temp_dir().join(format!("copyard-updates-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        for name in [ANSWER, "releases.part", SETUP] {
            fs::write(folder.join(name), "[]").unwrap();
        }
        remove_setups(&folder);
        let left: Vec<_> = fs::read_dir(&folder).unwrap().flatten().map(|file| file.file_name()).collect();
        fs::remove_dir_all(folder).unwrap();
        assert_eq!(left, [ANSWER]);
    }
}
