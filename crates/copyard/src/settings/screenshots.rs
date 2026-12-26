//! Settings for pictures of the screen: where they are saved, and the keys for them.

use std::{fs, path::PathBuf};

use copyard_platform::screen;
use gpui::{
    App, AsyncApp, Context, Div, Entity, IntoElement, ParentElement, PathPromptOptions, Render, Styled,
    Subscription, WeakEntity, Window, px,
};

use super::{
    Content,
    page::{Section, Setting, fact, sections, set},
};
use crate::{
    model::Model,
    request::{Purpose, SettingsPage},
    theme::ActiveTheme,
    ui::{Button, Icon, IconButton, Switch, key_cap, key_caps, row},
};

const WORDS: &str = "secondary-t";
/// What the keys do while a part of the screen is chosen.
const KEYS: [(&str, &str); 7] = [
    ("enter", "Copy the picture"),
    ("secondary-s", "Save it as a file as well"),
    (WORDS, "Copy only the words in it"),
    ("secondary-p", "Keep it on the screen, above everything"),
    ("secondary-a", "Take the whole screen"),
    ("c", "Copy the colour under the pointer"),
    ("tab", "Go to the next window"),
];

/// What the pointer does with a picture or a clip that stays on the screen.
const ON_SCREEN: [(&str, &str); 4] = [
    ("Drag", "Put it somewhere else"),
    ("Wheel", "Make it larger or smaller"),
    ("shift-Wheel", "Let more of what is behind it shine through"),
    ("Double click", "Put it away"),
];

pub struct Screenshots {
    model: Entity<Model>,
    _changes: Subscription,
}

impl Content for Screenshots {
    fn new(model: Entity<Model>, _: &mut Window, cx: &mut Context<Self>) -> Screenshots {
        let changes = cx.observe(&model, |_, _, cx| cx.notify());
        Screenshots { model, _changes: changes }
    }
}

impl Screenshots {
    /// The folder pictures are saved in, chosen by the user or by the system.
    fn folder(&self, cx: &App) -> Option<PathBuf> {
        let chosen = self.model.read(cx).settings().screenshots.folder.clone();
        chosen.or_else(|| screen::folder().ok())
    }

    fn set_folder(&mut self, folder: Option<PathBuf>, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| {
            model.update_settings(|settings| settings.screenshots.folder = folder, cx);
        });
    }

    fn choose_folder(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Save here".into()),
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            // Nothing comes back when the user changes their mind.
            let Ok(Ok(Some(folders))) = chosen.await else { return };
            let _ = this.update(cx, |this, cx| this.set_folder(folders.into_iter().next(), cx));
        })
        .detach();
    }

    fn folder_line(&self, cx: &mut Context<Self>) -> Setting {
        let folder = self.folder(cx);
        let shown = folder.as_ref().map_or("No folder yet".into(), |folder| folder.display().to_string());
        let is_own = self.model.read(cx).settings().screenshots.folder.is_some();
        let open = folder.map(|folder| {
            IconButton::new("open-folder", Icon::Open, "Open the folder").on_click(move |_, _, cx| {
                // Before the first picture there may be no such folder.
                if let Err(error) = fs::create_dir_all(&folder) {
                    log::warn!("the folder for screenshots cannot be made: {error}");
                }
                cx.open_with_system(&folder);
            })
        });
        let reset = is_own.then(|| {
            Button::new("usual-folder", "Use the usual one")
                .quiet()
                .on_click(cx.listener(|this, _, _, cx| this.set_folder(None, cx)))
        });
        let choose = Button::new("choose-folder", "Choose a folder")
            .on_click(cx.listener(|this, _, _, cx| this.choose_folder(cx)));
        Setting::new("Folder").help(shown).control(controls().children(open).children(reset).child(choose))
    }

    /// The keys that work in every app. They are changed where all shortcuts are.
    fn anywhere(&self, cx: &App) -> Section {
        let theme = *cx.theme();
        let shortcuts = &self.model.read(cx).settings().shortcuts;
        let line = |keys: &str, label: &'static str| {
            let keys = match keys.is_empty() {
                true => fact("No shortcut", &theme),
                false => caps(keys, cx),
            };
            Setting::new(label).control(keys)
        };
        let model = self.model.clone();
        let change = Button::new("shortcuts", "Change")
            .on_click(move |_, _, cx| super::open(&model, SettingsPage::Shortcuts, cx));
        let picture = line(&shortcuts.screenshot, "Take a picture of the screen");
        let words =
            Purpose::Words.is_available().then(|| line(&shortcuts.read_screen, "Copy words from the screen"));
        let hint = match words {
            Some(_) => "These two are set with the other shortcuts",
            None => "This one is set with the other shortcuts",
        };
        Section::new("Anywhere").line(picture).lines(words).line(Setting::new(hint).control(change))
    }
}

impl Render for Screenshots {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let saves = self.model.read(cx).settings().screenshots.save;
        let reads = Purpose::Words.is_available();
        let lines = |lines: &[(&str, &'static str)]| -> Vec<Setting> {
            let lines = lines.iter().filter(|(keys, _)| reads || *keys != WORDS);
            lines.map(|(keys, label)| Setting::new(*label).control(caps(keys, cx))).collect()
        };
        let (keys, on_screen) = (lines(&KEYS), lines(&ON_SCREEN));
        let every = "Save every picture as a file";
        sections()
            .child(
                Section::new("Saving")
                    .note(match reads {
                        true => "Every picture goes into the history. Search finds the words in it.",
                        false => "Every picture goes into the history.",
                    })
                    .line(
                        Setting::new(every)
                            .help("Without this, only pictures you save become files.")
                            .control(Switch::new(
                                "save",
                                every,
                                saves,
                                set(&self.model, |settings, on| settings.screenshots.save = on),
                            )),
                    )
                    .line(self.folder_line(cx)),
            )
            .child(self.anywhere(cx))
            .child(Section::new("While you choose a part").lines(keys))
            .child(
                Section::new("What stays on the screen")
                    .note("Clips can stay there too, from their menu in the panel.")
                    .lines(on_screen),
            )
    }
}

fn controls() -> Div {
    row().flex_none().gap(px(4.))
}

fn caps(keys: &str, cx: &App) -> Div {
    controls().children(key_caps(keys).into_iter().map(|cap| key_cap(cap, cx)))
}
