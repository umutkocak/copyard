//! How the settings get into their file, also while another program holds it.

use std::{io, time::Duration};

use copyard_core::{
    lang::text,
    mark,
    settings::{self, Settings, SettingsFile},
    t,
};
use gpui::{AppContext, AsyncApp, Context, Task, WeakEntity};

use super::{Change, Model};

/// For one try on another thread. Tests do not wait.
const PATIENCE: Duration = if cfg!(test) { Duration::ZERO } else { settings::PATIENCE };

/// The first and the longest pause between two tries that did not work.
const PAUSE: Duration = Duration::from_secs(2);
const LONGEST_PAUSE: Duration = Duration::from_secs(60);

const UNREAD: &str =
    mark!("The settings cannot be read right now. Until they can, Copyard uses the standard ones.");
const UNSAVED: &str = mark!("This change is not saved yet. Copyard keeps trying to write the settings file.");

/// The file of the settings, and what still has to be done with it.
pub(super) struct Saving {
    /// Not here while another thread works with it.
    file: Option<SettingsFile>,
    /// The file is there, but nobody knows what is in it.
    is_unread: bool,
    /// The user changed something that is not in the file.
    is_pending: bool,
    /// What the user should know for as long as it is true.
    trouble: Option<&'static str>,
    /// Goes on trying.
    retry: Option<Task<()>>,
}

impl Saving {
    pub fn new(file: SettingsFile) -> Saving {
        let is_unread = file.is_unread();
        let trouble = is_unread.then_some(UNREAD);
        Saving { file: Some(file), is_unread, is_pending: false, trouble, retry: None }
    }
}

/// What came out of one try.
struct Round {
    file: SettingsFile,
    /// The settings at its beginning.
    before: Settings,
    /// The ones to go on with.
    after: Settings,
    saved: io::Result<()>,
}

enum Next {
    Nothing,
    /// The settings were changed in the meantime.
    Again,
    Later,
}

impl Model {
    /// Whether these are the settings of the user, and not the ones that stand in for them
    /// while they cannot be read.
    pub fn knows_settings(&self) -> bool {
        self.saving.as_ref().is_none_or(|saving| !saving.is_unread)
    }

    /// What is wrong with the file of the settings at the moment.
    pub fn settings_trouble(&self) -> Option<&'static str> {
        self.saving.as_ref()?.trouble.map(text)
    }

    /// Says what happened to settings that could not be used, and goes on trying to read them.
    pub fn watch_settings_file(&mut self, cx: &mut Context<Self>) {
        let Some(saving) = &mut self.saving else { return };
        let kept = saving.file.as_mut().and_then(SettingsFile::take_kept);
        let is_unread = saving.is_unread;
        tell_of_kept(kept, cx);
        if is_unread {
            cx.emit(Change::Problem(text(UNREAD).into()));
            self.keep_trying(cx);
        }
    }

    /// Tries once, which is quick and nearly always enough, and goes on elsewhere if it is not.
    /// Only for what the user changed `on_purpose`, a file that could not be read may go.
    pub(super) fn save_settings(&mut self, on_purpose: bool, cx: &mut Context<Self>) {
        let Some(saving) = &mut self.saving else { return };
        saving.is_pending |= on_purpose;
        // The thread that has it will be told that there is more to save.
        let Some(file) = &saving.file else { return };
        match file.save(&self.settings) {
            Ok(()) => self.settings_saved(cx),
            Err(error) => {
                log::warn!("the settings are not saved yet: {error}");
                self.keep_trying(cx);
            }
        }
    }

    /// Waits a moment for a file that is still in use, because the app is about to end.
    pub(super) fn finish_saving(&mut self, cx: &mut Context<Self>) {
        if self.saving.as_ref().is_some_and(|saving| saving.retry.is_some())
            && let Some(round) = self.begin_round()
        {
            self.end_round(round(), false, cx);
        }
    }

    fn settings_saved(&mut self, cx: &mut Context<Self>) {
        let Some(saving) = &mut self.saving else { return };
        (saving.is_pending, saving.retry) = (false, None);
        if saving.trouble.take().is_some() {
            cx.notify();
        }
    }

    /// Tries on another thread, at first right away and then more and more seldom.
    fn keep_trying(&mut self, cx: &mut Context<Self>) {
        let retry = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let mut pause = None;
            while let Ok(Some(round)) = this.update(cx, |this, _| this.begin_round()) {
                let round = cx.background_spawn(async move { round() }).await;
                pause = match this.update(cx, |this, cx| this.end_round(round, pause.is_none(), cx)) {
                    Ok(Next::Again) => None,
                    Ok(Next::Later) => {
                        Some(pause.map_or(PAUSE, |pause: Duration| (pause * 2).min(LONGEST_PAUSE)))
                    }
                    Ok(Next::Nothing) | Err(_) => return,
                };
                if let Some(pause) = pause {
                    cx.background_executor().timer(pause).await;
                }
            }
        });
        if let Some(saving) = &mut self.saving {
            saving.retry = Some(retry);
        }
    }

    /// Takes the file away and returns the slow part of a try, for any thread.
    fn begin_round(&mut self) -> Option<impl FnOnce() -> Round + Send + use<>> {
        let saving = self.saving.as_mut()?;
        let mut file = saving.file.take()?;
        let (before, replace) = (self.settings.clone(), saving.is_pending);
        Some(move || {
            let (after, saved) = file.sync(before.clone(), replace, PATIENCE);
            Round { file, before, after, saved }
        })
    }

    /// Puts the file back. After the first try the user hears of a change that is not saved.
    fn end_round(&mut self, round: Round, is_first: bool, cx: &mut Context<Self>) -> Next {
        let Round { mut file, before, after, saved } = round;
        let Some(saving) = &mut self.saving else { return Next::Nothing };
        let was_unread = std::mem::replace(&mut saving.is_unread, file.is_unread());
        let kept = file.take_kept();
        saving.file = Some(file);
        if was_unread && !saving.is_unread {
            saving.trouble = None;
            cx.emit(Change::SettingsRead);
        }
        tell_of_kept(kept, cx);

        let has_changed = self.settings != before;
        let settings = after.with_changes(&before, &self.settings);
        if settings != self.settings {
            self.use_settings(settings, cx);
        }
        match saved {
            Ok(()) if has_changed => Next::Again,
            Ok(()) => {
                self.settings_saved(cx);
                Next::Nothing
            }
            Err(error) => {
                if is_first {
                    log::error!("the file of the settings still cannot be used: {error}");
                }
                self.say_not_saved(is_first, cx);
                if has_changed { Next::Again } else { Next::Later }
            }
        }
    }

    #[cfg(feature = "snapshots")]
    pub fn demo_unsaved(&mut self, cx: &mut Context<Self>) {
        self.saving =
            Some(Saving { file: None, is_unread: false, is_pending: true, trouble: None, retry: None });
        self.say_not_saved(true, cx);
    }

    fn say_not_saved(&mut self, is_first: bool, cx: &mut Context<Self>) {
        let Some(saving) = self.saving.as_mut().filter(|saving| saving.is_pending) else { return };
        saving.trouble = Some(UNSAVED);
        if is_first {
            cx.emit(Change::Problem(text(UNSAVED).into()));
        }
        cx.notify();
    }
}

/// Settings that could not be used are still there, next to the new ones.
fn tell_of_kept(name: Option<&str>, cx: &mut Context<Model>) {
    if let Some(name) = name {
        let text = t!(
            "The settings could not be read, so Copyard has new ones, without limits for the history. \
             The old file is now {name}.",
            name
        );
        cx.emit(Change::Problem(text.into()));
    }
}

#[cfg(all(test, feature = "snapshots"))]
mod tests {
    use std::{cell::RefCell, env, fs, path::PathBuf, process, rc::Rc};

    use gpui::{Entity, TestAppContext};

    use super::*;

    /// A folder with settings that nobody wants to lose.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let folder = Folder(env::temp_dir().join(format!("copyard-saving-{}-{name}", process::id())));
            mine().save(&folder.settings()).unwrap();
            folder
        }

        fn settings(&self) -> PathBuf {
            self.0.join("settings.json")
        }

        /// Nobody can read or replace the file, because a folder is in its place.
        fn block(&self) {
            fs::rename(self.settings(), self.0.join("mine")).unwrap();
            fs::create_dir(self.settings()).unwrap();
        }

        fn free(&self) {
            fs::remove_dir(self.settings()).unwrap();
            fs::rename(self.0.join("mine"), self.settings()).unwrap();
        }

        fn saved(&self) -> Settings {
            Settings::peek(&self.settings()).unwrap()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn mine() -> Settings {
        let mut settings = Settings::default();
        settings.general.welcomed = true;
        settings.history.max_clips = 0;
        settings.assistants.allowed = true;
        settings
    }

    /// What the model says, one word for each change.
    fn listen(model: &Entity<Model>, cx: &mut TestAppContext) -> Rc<RefCell<Vec<String>>> {
        let heard = Rc::new(RefCell::new(Vec::new()));
        let news = heard.clone();
        cx.update(|cx| {
            cx.subscribe(model, move |_, change: &Change, _| {
                news.borrow_mut().push(match change {
                    Change::Problem(text) => text.to_string(),
                    change => format!("{change:?}"),
                });
            })
            .detach();
        });
        heard
    }

    #[gpui::test]
    fn a_change_reaches_the_file_as_soon_as_it_is_free(cx: &mut TestAppContext) {
        let folder = Folder::new("change");
        let model = cx.update(|cx| Model::with_settings_in(&folder.settings(), cx));
        let heard = listen(&model, cx);
        folder.block();
        model.update(cx, |model, cx| model.update_settings(|it| it.assistants.allowed = false, cx));
        cx.run_until_parked();
        // The user has to know that the assistants can still read clips.
        assert_eq!(heard.take(), ["Settings", UNSAVED]);
        assert_eq!(model.read_with(cx, |model, _| model.settings_trouble()), Some(UNSAVED));

        folder.free();
        cx.executor().advance_clock(PAUSE);
        cx.run_until_parked();
        assert!(!folder.saved().assistants.allowed);
        assert_eq!(model.read_with(cx, |model, _| model.settings_trouble()), None);
        assert_eq!(heard.take(), [""; 0]);
    }

    #[gpui::test]
    fn settings_count_as_soon_as_they_can_be_read(cx: &mut TestAppContext) {
        let folder = Folder::new("read");
        folder.block();
        let model = cx.update(|cx| Model::with_settings_in(&folder.settings(), cx));
        let heard = listen(&model, cx);
        model.update(cx, |model, cx| {
            model.watch_settings_file(cx);
            model.note_settings(|settings| settings.panel.width = 500., cx);
        });
        cx.run_until_parked();
        assert_eq!(heard.take(), [UNREAD, "Settings"]);
        model.read_with(cx, |model, _| {
            assert_eq!((model.knows_settings(), model.settings_trouble()), (false, Some(UNREAD)));
        });
        assert!(folder.settings().is_dir());

        folder.free();
        cx.executor().advance_clock(PAUSE);
        cx.run_until_parked();
        let mut expected = mine();
        expected.panel.width = 500.;
        assert_eq!(folder.saved(), expected);
        assert_eq!(heard.take(), ["SettingsRead", "Settings"]);
        model.read_with(cx, |model, _| {
            assert_eq!((model.knows_settings(), model.settings_trouble()), (true, None));
            assert_eq!(*model.settings(), expected);
        });
    }

    #[gpui::test]
    fn a_file_that_cannot_be_read_is_kept_when_the_user_changes_a_setting(cx: &mut TestAppContext) {
        let folder = Folder::new("kept");
        folder.block();
        let model = cx.update(|cx| Model::with_settings_in(&folder.settings(), cx));
        let heard = listen(&model, cx);
        model.update(cx, |model, cx| model.update_settings(|it| it.capture.paused = true, cx));
        cx.run_until_parked();
        assert!(folder.saved().capture.paused && folder.0.join("settings.old.json").is_dir());
        let heard = heard.take();
        assert_eq!(heard[..2], ["Settings", "SettingsRead"]);
        assert!(heard[2].ends_with("The old file is now settings.old.json."), "{heard:?}");
    }

    #[gpui::test]
    fn nothing_is_lost_that_changes_while_another_thread_saves(cx: &mut TestAppContext) {
        let folder = Folder::new("meanwhile");
        let model = cx.update(|cx| Model::with_settings_in(&folder.settings(), cx));
        model.update(cx, |model, cx| {
            model.settings.capture.paused = true;
            let round = model.begin_round().unwrap()();
            model.update_settings(|settings| settings.assistants.allowed = false, cx);
            assert!(matches!(model.end_round(round, true, cx), Next::Again));
            assert!(folder.saved().capture.paused && folder.saved().assistants.allowed);
            let round = model.begin_round().unwrap()();
            assert!(matches!(model.end_round(round, false, cx), Next::Nothing));
        });
        assert!(folder.saved().capture.paused && !folder.saved().assistants.allowed);
    }

    #[gpui::test]
    fn the_last_change_is_saved_before_the_app_ends(cx: &mut TestAppContext) {
        let folder = Folder::new("end");
        let model = cx.update(|cx| Model::with_settings_in(&folder.settings(), cx));
        folder.block();
        model.update(cx, |model, cx| model.update_settings(|it| it.assistants.allowed = false, cx));
        cx.run_until_parked();
        folder.free();
        cx.quit();
        assert!(!folder.saved().assistants.allowed);
    }
}
