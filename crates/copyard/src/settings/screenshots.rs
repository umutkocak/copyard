//! Settings for pictures of the screen: where they are saved, and the keys for them.

use std::{fs, path::PathBuf};

use copyard_core::{lang::text, mark, t};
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
    ("enter", mark!("Copy the picture")),
    ("secondary-s", mark!("Save it as a file as well")),
    (WORDS, mark!("Copy only the words in it")),
    ("secondary-p", mark!("Keep it on the screen, above everything")),
    ("secondary-a", mark!("Take the whole screen")),
    ("c", mark!("Copy the colour under the pointer")),
    ("tab", mark!("Go to the next window")),
];

/// What the pointer does with a picture or a clip that stays on the screen, alone or with a key.
const ON_SCREEN: [(Option<&str>, &str, &str); 4] = [
    (None, mark!("Drag"), mark!("Put it somewhere else")),
    (None, mark!("Wheel"), mark!("Make it larger or smaller")),
    (Some("shift"), mark!("Wheel"), mark!("Let more of what is behind it shine through")),
    (None, mark!("Double click"), mark!("Put it away")),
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
            prompt: Some(t!("Save here").into()),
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
        let shown = folder.as_ref().map_or(t!("No folder yet").into(), |folder| folder.display().to_string());
        let is_own = self.model.read(cx).settings().screenshots.folder.is_some();
        let open = folder.map(|folder| {
            IconButton::new("open-folder", Icon::Open, t!("Open the folder")).on_click(move |_, _, cx| {
                // Before the first picture there may be no such folder.
                if let Err(error) = fs::create_dir_all(&folder) {
                    log::warn!("the folder for screenshots cannot be made: {error}");
                }
                cx.open_with_system(&folder);
            })
        });
        let reset = is_own.then(|| {
            Button::new("usual-folder", t!("Use the usual one"))
                .quiet()
                .on_click(cx.listener(|this, _, _, cx| this.set_folder(None, cx)))
        });
        let choose = Button::new("choose-folder", t!("Choose a folder"))
            .on_click(cx.listener(|this, _, _, cx| this.choose_folder(cx)));
        Setting::new(t!("Folder"))
            .help(shown)
            .control(controls().children(open).children(reset).child(choose))
    }

    /// The keys that work in every app. They are changed where all shortcuts are.
    fn anywhere(&self, cx: &App) -> Section {
        let theme = *cx.theme();
        let shortcuts = &self.model.read(cx).settings().shortcuts;
        let line = |keys: &str, label: &'static str| {
            let keys = match keys.is_empty() {
                true => fact(t!("No shortcut"), &theme),
                false => caps(keys, cx),
            };
            Setting::new(label).control(keys)
        };
        let model = self.model.clone();
        let change = Button::new("shortcuts", t!("Change"))
            .on_click(move |_, _, cx| super::open(&model, SettingsPage::Shortcuts, cx));
        let picture = line(&shortcuts.screenshot, t!("Take a picture of the screen"));
        let words = Purpose::Words
            .is_available()
            .then(|| line(&shortcuts.read_screen, t!("Copy words from the screen")));
        let hint = match words {
            Some(_) => t!("These two are set with the other shortcuts"),
            None => t!("This one is set with the other shortcuts"),
        };
        Section::new(t!("Anywhere")).line(picture).lines(words).line(Setting::new(hint).control(change))
    }
}

impl Render for Screenshots {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let saves = self.model.read(cx).settings().screenshots.save;
        let reads = Purpose::Words.is_available();
        let keys = KEYS.iter().filter(|(keys, _)| reads || *keys != WORDS);
        let keys: Vec<Setting> =
            keys.map(|(keys, label)| Setting::new(text(label)).control(caps(keys, cx))).collect();
        let on_screen = ON_SCREEN.map(|(held, gesture, label)| {
            let held = held.map_or_else(controls, |held| caps(held, cx));
            Setting::new(text(label)).control(held.child(key_cap(text(gesture).into(), cx)))
        });
        let every = t!("Save every picture as a file");
        sections()
            .child(
                Section::new(t!("Saving"))
                    .note(match reads {
                        true => t!("Every picture goes into the history. Search finds the words in it."),
                        false => t!("Every picture goes into the history."),
                    })
                    .line(
                        Setting::new(every)
                            .help(t!("Without this, only pictures you save become files."))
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
            .child(Section::new(t!("While you choose a part")).lines(keys))
            .child(
                Section::new(t!("What stays on the screen"))
                    .note(t!("Clips can stay there too, from their menu in the panel."))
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
