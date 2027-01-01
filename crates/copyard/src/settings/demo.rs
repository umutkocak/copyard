//! States of the settings for pictures of them.

use std::time::Duration;

use copyard_core::{Condition, Kind, Query, assistants::Client};
use gpui::{App, Context, Entity, KeyUpEvent, Keystroke, PlatformInput, Task, Window};

use super::{
    Content, SettingsWindow,
    assistants::Assistants,
    devices::DevicesPage,
    exchange::ExchangePage,
    folders::Folders,
    general::General,
    recording::{Limit, Recording},
    shortcuts::Shortcuts,
};
use crate::{
    model::{updates::Updates, words::Words},
    request::SettingsPage,
};

#[derive(Default)]
pub struct Demo {
    /// Keys that are still to be pressed before the picture is taken.
    keys: Option<Task<()>>,
    /// The page stays scrolled to its end while it grows.
    at_the_end: bool,
    /// The picture is taken when nothing is brought in or saved any more.
    works: bool,
}

impl SettingsWindow {
    pub fn demo_page(&mut self, page: SettingsPage, window: &mut Window, cx: &mut Context<Self>) {
        self.show(page, window, cx);
    }

    pub fn demo_chapter(&mut self, chapter: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.chapter = chapter;
        self.show(SettingsPage::Guide, window, cx);
    }

    pub fn demo_end(&mut self) {
        self.demo.at_the_end = true;
    }

    pub fn demo_before_drawing(&self) {
        if self.demo.at_the_end {
            self.scroll.scroll_to_bottom();
        }
    }

    pub fn demo_problem(&mut self, problem: &'static str, cx: &mut Context<Self>) {
        self.report(problem.into(), cx);
    }

    /// As if the panel had been opened this often. The times are made up.
    pub fn demo_openings(&self, milliseconds: &[f32], cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| {
            for took in milliseconds {
                model.note_opening(std::time::Duration::from_secs_f32(took / 1000.), cx);
            }
        });
    }

    /// As if another program held the file of the settings.
    pub fn demo_unsaved(&self, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| model.demo_unsaved(cx));
    }

    pub fn demo_is_busy(&self, cx: &App) -> bool {
        let exchange = self.model.read(cx).exchange();
        let works = self.demo.works && (exchange.is_importing() || exchange.is_exporting());
        works || self.demo.keys.is_some()
    }

    pub fn demo_wait_for_work(&mut self) {
        self.demo.works = true;
    }

    /// Presses keys one after the other, the way a person would, once the window is drawn.
    pub fn demo_keys(&mut self, keys: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        self.demo.keys = Some(cx.spawn_in(window, async move |this, cx| {
            for key in keys.split(' ') {
                cx.background_executor().timer(Duration::from_millis(130)).await;
                let _ = cx.update(|window, cx| {
                    if let Ok(keystroke) = Keystroke::parse(key) {
                        window.dispatch_keystroke(keystroke.clone(), cx);
                        window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
                    }
                });
            }
            cx.background_executor().timer(Duration::from_millis(200)).await;
            let _ = this.update(cx, |this, _| this.demo.keys = None);
        }));
    }

    fn demo_content<C: Content>(&self, change: impl FnOnce(&mut C, &mut Context<C>), cx: &mut App) {
        let content: Result<Entity<C>, _> = self.content.clone().downcast();
        if let Ok(content) = content {
            content.update(cx, change);
        }
    }

    pub fn demo_shortcuts(
        &self,
        change: impl FnOnce(&mut Shortcuts, &mut Context<Shortcuts>),
        cx: &mut Context<Self>,
    ) {
        self.demo_content(change, cx);
    }

    pub fn demo_problem_with(&self, keys: &str, problem: &str, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| model.set_shortcut_problem(keys, Some(problem.into()), cx));
    }

    pub fn demo_ask_to_clear(&self, cx: &mut Context<Self>) {
        self.demo_content(|page: &mut General, cx| page.ask(cx), cx);
    }

    pub fn demo_clear(&self, cx: &mut Context<Self>) {
        self.demo_content(|page: &mut General, cx| page.clear(7, cx), cx);
    }

    pub fn demo_exchange(
        &self,
        change: impl FnOnce(&mut ExchangePage, &mut Context<ExchangePage>),
        cx: &mut Context<Self>,
    ) {
        self.demo_content(change, cx);
    }

    pub fn demo_small_limit(&self, cx: &mut Context<Self>) {
        self.demo_content(|page: &mut Recording, cx| page.choose(Limit::Clips(5), cx), cx);
    }

    /// Adds the apps with these names to the ones that are never recorded.
    pub fn demo_ignore(&self, names: &[&str], cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| {
            let apps = model.apps_by_count().into_iter().filter(|app| names.contains(&&*app.name));
            let keys: Vec<String> = apps.map(|app| app.key.to_string()).collect();
            model.update_settings(|settings| settings.capture.ignored_apps = keys, cx);
        });
    }

    /// Lets assistants see only the folders with these names.
    pub fn demo_assistants(&self, names: &[&str], cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| {
            let folders = model.groups().iter().filter(|group| names.contains(&&*group.name));
            let folders = folders.map(|group| group.id).collect();
            model.update_settings(|settings| settings.assistants.folders = Some(folders), cx);
        });
    }

    /// Two devices, one of them away. With `adding`, a third one is being added.
    pub fn demo_devices(&self, adding: Option<copyard_sync::Adding>, cx: &mut Context<Self>) {
        let device = |name: &str, system: &str, is_connected, ago| copyard_sync::DeviceStatus {
            key: name.to_owned(),
            name: name.to_owned(),
            system: system.to_owned(),
            is_connected,
            seen_at: Some(copyard_core::time::now() - ago),
            coming: 0,
        };
        let is_adding = adding.is_some();
        self.model.update(cx, |model, cx| {
            model.devices_mut().status = copyard_sync::Status {
                devices: vec![
                    device("Pixel", "android", true, 0),
                    device("MacBook", "macos", false, 7_200_000),
                ],
                adding,
                problem: None,
            };
            cx.notify();
        });
        if is_adding {
            self.demo_content(|page: &mut DevicesPage, cx| page.demo_add(cx), cx);
        }
    }

    pub fn demo_updates(&self, change: impl FnOnce(&mut Updates), cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| {
            change(model.updates_mut());
            cx.notify();
        });
    }

    pub fn demo_words(&self, change: impl FnOnce(&mut Words), cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| {
            change(model.words_mut());
            cx.notify();
        });
    }

    pub fn demo_have_words(&self, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| model.set_words(Some(crate::snapshot::demo::words()), cx));
    }

    /// As if the word list lay next to the program.
    pub fn demo_neighbor(&self, cx: &mut Context<Self>) {
        self.demo_content(|page: &mut Folders, _| page.neighbor = Some("copyard-words.bin".into()), cx);
    }

    pub fn demo_client(&self, client: Client, cx: &mut Context<Self>) {
        self.demo_content(|page: &mut Assistants, cx| page.demo_client(client, cx), cx);
    }

    pub fn demo_sessions(&self, cx: &mut Context<Self>) {
        let page = self.model.update(cx, |model, cx| model.page(&Query::default(), 0, 10, cx));
        let clips = page.rows.iter().filter(|row| !row.sensitive).map(|row| row.id).collect();
        self.demo_content(|page: &mut Assistants, cx| page.demo_sessions(clips, cx), cx);
    }

    pub fn demo_rules(&self, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| {
            let app = |name: &str| {
                let app = model.apps_by_count().into_iter().find(|app| &*app.name == name);
                Condition::App(app.map(|app| app.key.to_string()).unwrap_or_default())
            };
            let rules = [
                ("Snippets", app("Editor")),
                ("Work", app("Mail")),
                ("Invoices", Condition::Contains("invoice".into())),
                ("Snippets", Condition::Site("docs.rs".into())),
                ("Recipes", Condition::Kind(Kind::Image)),
            ];
            for (folder, when) in rules {
                let group = model.groups().iter().find(|group| &*group.name == folder).map(|group| group.id);
                if let Some(group) = group {
                    model.add_rule(group, when, cx);
                }
            }
            let snippets =
                model.groups().iter().find(|group| &*group.name == "Snippets").map(|group| group.id);
            if let Some(group) = snippets {
                model.set_group_auto(group, true, cx);
            }
        });
    }
}
