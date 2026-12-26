//! The file the settings live in.
//!
//! Programs that check, copy or sync files hold them for a moment, and until they let go, a
//! file can be neither read nor replaced. So one failure means little, and a file that could
//! not be read is never written over: it is the only place with the settings of the user.

use std::{
    fs,
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use serde_json::Value;

use super::{History, Settings};

/// Nearly every program lets go of a file sooner.
pub const PATIENCE: Duration = Duration::from_secs(1);

/// What a file is called from then on when it could not be used.
const BROKEN: &str = "settings.broken.json";
const OLD: &str = "settings.old.json";

/// The settings on the disk, and what is known about them.
#[derive(Debug)]
pub struct SettingsFile {
    path: PathBuf,
    /// The settings that are used because the file is there but could not be read so far.
    stopgap: Option<Settings>,
    /// The new name of a file that could not be used.
    kept: Option<&'static str>,
}

impl SettingsFile {
    /// Reads the settings, for as long as `patience` if something is in the way. A missing
    /// file gives the defaults. A broken one is kept as `settings.broken.json`.
    ///
    /// Without the settings of the user nothing in the history has a limit. Theirs may be
    /// wider than the defaults, and what is deleted does not come back.
    pub fn open(path: PathBuf, patience: Duration) -> (SettingsFile, Settings) {
        let mut file = SettingsFile { path, stopgap: None, kept: None };
        let settings = match file.read(patience) {
            Ok(Found::Settings(settings)) => *settings,
            Ok(Found::Nothing) => Settings::default(),
            Ok(Found::Broken) => stopgap(),
            Err(error) => {
                log::error!("the settings could not be read: {error}");
                file.stopgap = Some(stopgap());
                stopgap()
            }
        };
        (file, settings)
    }

    /// Whether the file is there, but nobody knows what is in it.
    pub fn is_unread(&self) -> bool {
        self.stopgap.is_some()
    }

    /// The name of a file next to this one that has the settings of the user, because they
    /// could not be used. It is told only once.
    pub fn take_kept(&mut self) -> Option<&'static str> {
        self.kept.take()
    }

    /// Writes the settings, if nothing is in the way right now.
    pub fn save(&self, settings: &Settings) -> io::Result<()> {
        if self.is_unread() {
            return Err(io::Error::other("the settings in the file are not known yet"));
        }
        settings.save(&self.path)
    }

    /// Brings the settings in use and the file together, for as long as `patience` if
    /// something is in the way. Returns the settings to go on with, and whether they are in
    /// the file. They are other ones than before if the file could be read only now: the
    /// ones in the file, with everything that was changed in the meantime.
    ///
    /// A file that still cannot be read stays as it is. Only if the user wants something
    /// else by now, `replace` makes room for it, and the file is kept as `settings.old.json`.
    pub fn sync(
        &mut self,
        mut settings: Settings,
        replace: bool,
        patience: Duration,
    ) -> (Settings, io::Result<()>) {
        if let Some(stopgap) = self.stopgap.take() {
            match self.read(patience) {
                Ok(Found::Settings(stored)) => {
                    settings = stored.with_changes(&stopgap, &settings);
                    if settings == *stored {
                        return (settings, Ok(()));
                    }
                }
                Ok(Found::Nothing | Found::Broken) => {}
                Err(unread) => {
                    let result = if replace { self.put_aside(OLD, patience) } else { Err(unread) };
                    if let Err(error) = result {
                        self.stopgap = Some(stopgap);
                        return (settings, Err(error));
                    }
                }
            }
        }
        let saved = write(&settings, &self.path, patience);
        (settings, saved)
    }

    /// An error means that the file is there and must stay as it is.
    fn read(&mut self, patience: Duration) -> io::Result<Found> {
        let json = match patiently(patience, || fs::read(&self.path)) {
            Ok(json) => json,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Found::Nothing),
            Err(error) => return Err(error),
        };
        match parse(&json) {
            Ok(settings) => Ok(Found::Settings(Box::new(settings))),
            Err(error) => {
                log::error!("the settings are broken: {error}");
                self.put_aside(BROKEN, patience)?;
                Ok(Found::Broken)
            }
        }
    }

    fn put_aside(&mut self, name: &'static str, patience: Duration) -> io::Result<()> {
        patiently(patience, || fs::rename(&self.path, self.path.with_file_name(name)))?;
        self.kept = Some(name);
        Ok(())
    }
}

/// What is in the place of the settings.
enum Found {
    Settings(Box<Settings>),
    Nothing,
    /// It was no use to anyone and is out of the way now.
    Broken,
}

/// The defaults, but nothing goes away by itself.
fn stopgap() -> Settings {
    let history =
        History { max_clips: 0, max_days: 0, max_bytes: 0, max_secret_minutes: 0, clear_on_quit: false };
    Settings { history, ..Settings::default() }
}

impl Settings {
    /// Reads the file of a Copyard that may be running, and never touches it. `None` when it
    /// is broken or cannot be read; a missing one gives the defaults.
    pub fn peek(path: &Path) -> Option<Settings> {
        match patiently(PATIENCE, || fs::read(path)) {
            Ok(json) => parse(&json).ok(),
            Err(error) => (error.kind() == ErrorKind::NotFound).then(Settings::default),
        }
    }

    /// Writes the file, if nothing is in the way right now.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        write(self, path, Duration::ZERO)
    }

    /// These settings with everything that is not the same in `before` and `after`.
    #[must_use]
    pub fn with_changes(&self, before: &Settings, after: &Settings) -> Settings {
        if before == after {
            return self.clone();
        }
        let changed = || -> serde_json::Result<Settings> {
            let mut settings = serde_json::to_value(self)?;
            carry_over(&serde_json::to_value(before)?, &serde_json::to_value(after)?, &mut settings);
            serde_json::from_value(settings)
        };
        let mut settings = changed().unwrap_or_else(|error| {
            log::error!("changed settings could not be carried over: {error}");
            self.clone()
        });
        // One app more must not bring back the others.
        let (old, new) = (&before.capture.ignored_apps, &after.capture.ignored_apps);
        let mut apps = self.capture.ignored_apps.clone();
        apps.retain(|app| new.contains(app) || !old.contains(app));
        for app in new {
            if !old.contains(app) && !apps.contains(app) {
                apps.push(app.clone());
            }
        }
        settings.capture.ignored_apps = apps;
        settings
    }
}

/// Puts what is not the same in `before` and `after` into `settings`.
fn carry_over(before: &Value, after: &Value, settings: &mut Value) {
    match (before, after, settings) {
        (Value::Object(before), Value::Object(after), Value::Object(settings)) => {
            for (key, value) in after {
                if let (Some(old), Some(place)) = (before.get(key), settings.get_mut(key))
                    && old != value
                {
                    carry_over(old, value, place);
                }
            }
        }
        (_, after, settings) => *settings = after.clone(),
    }
}

fn parse(json: &[u8]) -> serde_json::Result<Settings> {
    // Some editors on Windows put a byte order mark in front.
    serde_json::from_slice(json.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(json))
}

/// Writes to a temporary file first, so a crash never leaves half a file.
fn write(settings: &Settings, path: &Path, patience: Duration) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let mut json = serde_json::to_vec_pretty(settings)?;
    json.push(b'\n');

    let unfinished = path.with_extension("tmp");
    patiently(patience, || {
        let mut file = fs::File::create(&unfinished)?;
        file.write_all(&json)?;
        // Otherwise a power cut could leave the new name with nothing behind it.
        file.sync_all()
    })?;
    patiently(patience, || fs::rename(&unfinished, path))
}

/// Tries at least once, and again with short pauses until it works or `patience` is over.
fn patiently<T>(patience: Duration, mut attempt: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let start = Instant::now();
    loop {
        match attempt() {
            Err(error) if error.kind() != ErrorKind::NotFound && start.elapsed() < patience => {
                thread::sleep(Duration::from_millis(25));
            }
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GroupId, store::tests::Folder};

    fn settings_in(folder: &Folder) -> PathBuf {
        folder.path().join("settings.json")
    }

    fn open(path: &Path) -> (SettingsFile, Settings) {
        SettingsFile::open(path.to_owned(), Duration::ZERO)
    }

    /// Settings that nobody wants to lose.
    fn mine() -> Settings {
        let mut settings = Settings::default();
        settings.general.welcomed = true;
        settings.history.max_clips = 0;
        settings.capture.ignored_apps.push("c:\\bank\\bank.exe".to_owned());
        settings.assistants.allowed = true;
        settings
    }

    #[test]
    fn a_missing_file_gives_the_defaults_and_stays_missing() {
        let folder = Folder::new();
        let path = settings_in(&folder);
        let (mut file, settings) = open(&path);
        assert_eq!((settings, file.is_unread(), file.take_kept()), (Settings::default(), false, None));
        assert!(!path.exists());
    }

    #[test]
    fn what_was_saved_comes_back() {
        let folder = Folder::new();
        let path = folder.path().join("new folder").join("settings.json");
        let (file, mut settings) = open(&path);
        file.save(&settings).unwrap();
        settings.history.max_clips = 70;
        settings.panel.place = Some((-12.5, 300.));
        settings.capture.ignored_apps.push("c:\\kasa\\şifre.exe".to_owned());
        file.save(&settings).unwrap();

        assert_eq!(open(&path).1, settings);
        let json = fs::read_to_string(&path).unwrap();
        assert!(json.contains("\n    \"max_clips\": 70,\n"), "{json}");
        assert!(json.contains("şifre.exe"), "{json}");
        assert_eq!(fs::read_dir(path.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn a_file_with_a_few_known_fields_is_fine() {
        let folder = Folder::new();
        let path = settings_in(&folder);
        let json = r#"{ "history": { "max_days": 30, "later": [1] }, "unknown": null }"#;
        fs::write(&path, format!("\u{feff}{json}")).unwrap();

        let mut expected = Settings::default();
        expected.history.max_days = 30;
        assert_eq!(open(&path).1, expected);
        assert!(path.exists());
    }

    #[test]
    fn a_broken_file_is_kept_aside() {
        let folder = Folder::new();
        let path = settings_in(&folder);
        for broken in ["{ \"history\": ", "", "7", r#"{ "history": { "max_days": "ten" } }"#] {
            fs::write(&path, broken).unwrap();
            let (mut file, settings) = open(&path);
            // The limits of the user were in it, so nothing may be deleted.
            assert_eq!((settings.history.max_clips, file.is_unread()), (0, false));
            assert!(!path.exists());
            let kept = file.take_kept().map(|name| fs::read_to_string(folder.path().join(name)).unwrap());
            assert_eq!(kept.as_deref(), Some(broken));
        }
        assert!(folder.path().join("settings.broken.json").exists());
    }

    #[test]
    fn a_file_that_cannot_be_read_is_not_written_over() {
        let folder = Folder::new();
        let path = settings_in(&folder);
        // A folder is something that nobody can read as a file.
        fs::create_dir(&path).unwrap();
        let (mut file, mut settings) = open(&path);
        assert_eq!((settings.history.max_clips, file.is_unread()), (0, true));
        settings.general.welcomed = true;
        settings.panel.width = 500.;
        assert!(file.save(&settings).is_err());
        let (same, saved) = file.sync(settings.clone(), false, Duration::ZERO);
        assert_eq!((saved.is_err(), file.is_unread(), &same), (true, true, &settings));
        assert!(path.is_dir());

        // As soon as it can be read, it counts again, with what was changed in the meantime.
        fs::remove_dir(&path).unwrap();
        mine().save(&path).unwrap();
        assert!(file.save(&settings).is_err());
        let (known, saved) = file.sync(settings, false, Duration::ZERO);
        let mut expected = mine();
        expected.panel.width = 500.;
        assert_eq!((saved.is_ok(), file.is_unread(), &known), (true, false, &expected));
        assert_eq!(Settings::peek(&path), Some(expected));
        assert_eq!(file.take_kept(), None);
    }

    #[test]
    fn a_file_that_cannot_be_read_is_kept_when_the_user_changes_something() {
        let folder = Folder::new();
        let path = settings_in(&folder);
        fs::create_dir(&path).unwrap();
        let (mut file, mut settings) = open(&path);
        settings.capture.paused = true;
        let (same, saved) = file.sync(settings.clone(), true, Duration::ZERO);
        assert_eq!((saved.is_ok(), file.is_unread(), &same), (true, false, &settings));
        assert_eq!(Settings::peek(&path), Some(settings));
        assert_eq!(file.take_kept(), Some("settings.old.json"));
        assert!(folder.path().join("settings.old.json").is_dir());
    }

    #[cfg(windows)]
    #[test]
    fn a_program_that_holds_the_file_for_a_moment_does_no_harm() {
        use std::os::windows::fs::OpenOptionsExt;

        const LONG: Duration = Duration::from_secs(60);
        let folder = Folder::new();
        let path = settings_in(&folder);
        mine().save(&path).unwrap();
        let hold = || {
            let held = fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(60));
                drop(held);
            })
        };

        let holder = hold();
        let (mut file, mut settings) = SettingsFile::open(path.clone(), LONG);
        holder.join().unwrap();
        assert_eq!(settings, mine());

        let holder = hold();
        settings.assistants.allowed = false;
        file.sync(settings.clone(), true, LONG).1.unwrap();
        holder.join().unwrap();
        assert_eq!(Settings::peek(&path), Some(settings));
    }

    #[cfg(windows)]
    #[test]
    fn a_broken_file_that_cannot_be_put_aside_is_not_written_over() {
        use std::os::windows::fs::OpenOptionsExt;

        /// Others may read and write, but not rename the file.
        const READ_AND_WRITE: u32 = 1 | 2;
        let folder = Folder::new();
        let path = settings_in(&folder);
        fs::write(&path, "{ \"history\": ").unwrap();
        let held = fs::OpenOptions::new().read(true).share_mode(READ_AND_WRITE).open(&path).unwrap();
        let (mut file, settings) = open(&path);
        assert!(file.is_unread() && file.save(&settings).is_err() && path.exists());
        drop(held);
        assert!(file.sync(settings, false, Duration::ZERO).1.is_ok());
        assert_eq!((file.is_unread(), file.take_kept()), (false, Some("settings.broken.json")));
    }

    #[test]
    fn changes_are_carried_over_to_other_settings() {
        let before = stopgap();
        let mut after = before.clone();
        after.assistants.folders = Some(vec![GroupId(3)]);
        after.panel.place = Some((-12.5, 300.));
        after.capture.paused = true;
        after.capture.ignored_apps.push("keys".to_owned());

        let mut expected = mine();
        expected.assistants.folders = Some(vec![GroupId(3)]);
        expected.panel.place = Some((-12.5, 300.));
        expected.capture.paused = true;
        expected.capture.ignored_apps.push("keys".to_owned());
        assert_eq!(mine().with_changes(&before, &after), expected);

        // The other way round, as far as it was changed: the app of the bank stays.
        assert_eq!(expected.with_changes(&after, &before), mine());
        assert_eq!(mine().with_changes(&after, &after), mine());
    }

    #[test]
    fn peeking_leaves_the_file_alone() {
        let folder = Folder::new();
        let path = settings_in(&folder);
        assert_eq!(Settings::peek(&path), Some(Settings::default()));
        fs::write(&path, "\u{feff}{ \"assistants\": { \"allowed\": true, \"folders\": [3] } }").unwrap();
        let assistants = Settings::peek(&path).unwrap().assistants;
        assert_eq!((assistants.allowed, assistants.folders), (true, Some(vec![GroupId(3)])));
        fs::write(&path, "{ \"assistants\": ").unwrap();
        assert_eq!(Settings::peek(&path), None);
        assert!(path.exists());
    }
}
