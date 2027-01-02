//! Pictures of the settings window.

use copyard_core::{assistants::Client, exchange::Progress, settings::Settings, time};
use copyard_platform::{
    download,
    recorder::{Modifiers, Press},
};
use gpui::{App, Context, Window};

use super::{HasPanes, Scene};
use crate::{
    model::{
        job::Job,
        updates::{self, Release},
        words::{self, BYTES},
    },
    request::SettingsPage,
    settings::{GlobalShortcut as Global, SettingsWindow},
};

const NORMAL: (f32, f32) = (880., 640.);
const SMALLEST: (f32, f32) = (720., 480.);

type Prepare = fn(&mut SettingsWindow, &mut Window, &mut Context<SettingsWindow>);

impl HasPanes for SettingsWindow {
    fn panes(&self) -> String {
        "[]".to_owned()
    }

    fn is_loading(&self, cx: &App) -> bool {
        self.demo_is_busy(cx)
    }
}

pub fn scenes() -> Vec<Scene<SettingsWindow>> {
    let scene = |name, size, prepare: Prepare| Scene { name, size, settings: |_| {}, prepare };
    let mut scenes = vec![
        scene("settings-general", NORMAL, |settings, window, cx| {
            settings.demo_page(SettingsPage::General, window, cx);
        }),
        scene("settings-shortcuts", NORMAL, |settings, window, cx| {
            settings.demo_page(SettingsPage::Shortcuts, window, cx);
        }),
        scene("settings-panel", NORMAL, |settings, window, cx| {
            settings.demo_page(SettingsPage::Panel, window, cx);
        }),
        scene("settings-appearance", NORMAL, |settings, window, cx| {
            settings.demo_page(SettingsPage::Appearance, window, cx);
        }),
        scene("settings-recording", NORMAL, |settings, window, cx| {
            settings.demo_page(SettingsPage::Recording, window, cx);
        }),
        scene("settings-folders", NORMAL, |settings, window, cx| {
            settings.demo_page(SettingsPage::Folders, window, cx);
        }),
        Scene {
            name: "settings-screenshots",
            size: NORMAL,
            settings: |settings| {
                settings.screenshots.folder = Some("D:\\Pictures\\Screenshots".into());
                settings.screenshots.save = true;
            },
            prepare: |settings, window, cx| settings.demo_page(SettingsPage::Screenshots, window, cx),
        },
        scene("settings-about", NORMAL, |settings, window, cx| {
            settings.demo_page(SettingsPage::About, window, cx);
        }),
        scene("settings-guide", NORMAL, |settings, window, cx| {
            settings.demo_page(SettingsPage::Guide, window, cx);
        }),
        scene("settings-guide-shot", NORMAL, |settings, window, cx| settings.demo_chapter(10, window, cx)),
        scene("settings-guide-last", NORMAL, |settings, window, cx| settings.demo_chapter(99, window, cx)),
        scene("settings-guide-small", SMALLEST, |settings, window, cx| settings.demo_chapter(6, window, cx)),
        scene("settings-guide-large", (1500., 1000.), |settings, window, cx| {
            settings.demo_chapter(14, window, cx);
        }),
        scene("settings-about-speed", NORMAL, |settings, window, cx| {
            settings.demo_page(SettingsPage::About, window, cx);
            settings.demo_openings(
                &[
                    26., 11.2, 9.4, 10.8, 9.9, 17.3, 10.1, 9.2, 11.6, 10.4, 15.9, 9.7, 10.2, 10.9, 9.1, 9.8,
                    10.6, 16.8, 9.5, 10.3, 11.1, 9.6, 10., 12.4,
                ],
                cx,
            );
        }),
        scene("settings-general-small", SMALLEST, |settings, window, cx| {
            settings.demo_page(SettingsPage::General, window, cx);
        }),
        scene("settings-panel-small", SMALLEST, |settings, window, cx| {
            settings.demo_page(SettingsPage::Panel, window, cx);
        }),
        scene("settings-folders-small", SMALLEST, |settings, window, cx| {
            settings.demo_page(SettingsPage::Folders, window, cx);
            settings.demo_rules(cx);
            settings.demo_end();
        }),
    ];
    scenes.extend(states());
    scenes.extend(assistants());
    scenes.extend(devices());
    scenes.extend(from_the_internet());
    scenes
}

/// The two things that can come from the internet, on their way and when they do not arrive.
fn from_the_internet() -> Vec<Scene<SettingsWindow>> {
    let scene = |name, prepare: Prepare| Scene { name, size: NORMAL, settings: |_| {}, prepare };
    vec![
        scene("settings-about-newest", |settings, window, cx| {
            settings.demo_page(SettingsPage::About, window, cx);
            settings.demo_updates(|updates| updates.answered = Some(time::now()), cx);
        }),
        scene("settings-about-newer", |settings, window, cx| {
            settings.demo_page(SettingsPage::About, window, cx);
            settings.demo_updates(|updates| updates.newer = Some(Release::demo(true)), cx);
        }),
        scene("settings-about-newer-portable", |settings, window, cx| {
            settings.demo_page(SettingsPage::About, window, cx);
            settings.demo_updates(|updates| updates.newer = Some(Release::demo(false)), cx);
        }),
        scene("settings-about-arriving", |settings, window, cx| {
            settings.demo_page(SettingsPage::About, window, cx);
            settings.demo_updates(
                |updates| {
                    let progress = Progress { done: 5 << 20, total: 9 << 20 };
                    updates.newer = Some(Release::demo(true));
                    updates.arrival = Some(Job::Running { progress, stop: Default::default() });
                },
                cx,
            );
        }),
        scene("settings-about-arrived", |settings, window, cx| {
            settings.demo_page(SettingsPage::About, window, cx);
            settings.demo_updates(|updates| updates.is_new = true, cx);
        }),
        scene("settings-about-not-installed", |settings, window, cx| {
            settings.demo_page(SettingsPage::About, window, cx);
            settings.demo_updates(
                |updates| {
                    let broken = download::Error::BrokeOff(String::new());
                    updates.newer = Some(Release::demo(true));
                    updates.arrival = Some(Job::Failed(updates::Trouble::Download(broken)));
                },
                cx,
            );
        }),
        scene("settings-about-none-yet", |settings, window, cx| {
            settings.demo_page(SettingsPage::About, window, cx);
            settings
                .demo_updates(|updates| updates.question = Some(Job::Failed(updates::Trouble::NoneYet)), cx);
        }),
        scene("settings-about-offline", |settings, window, cx| {
            settings.demo_page(SettingsPage::About, window, cx);
            settings.demo_updates(
                |updates| {
                    let missing = download::Error::NoConnection(String::new());
                    updates.question = Some(Job::Failed(updates::Trouble::Download(missing)));
                },
                cx,
            );
        }),
        scene("settings-words-next", |settings, window, cx| {
            settings.demo_page(SettingsPage::Folders, window, cx);
            settings.demo_neighbor(cx);
        }),
        scene("settings-words-arriving", |settings, window, cx| {
            settings.demo_page(SettingsPage::Folders, window, cx);
            settings.demo_words(
                |words| {
                    let progress = Progress { done: BYTES / 3, total: BYTES };
                    words.arrival = Some(Job::Running { progress, stop: Default::default() });
                },
                cx,
            );
        }),
        scene("settings-words-here", |settings, window, cx| {
            settings.demo_page(SettingsPage::Folders, window, cx);
            settings.demo_have_words(cx);
        }),
        scene("settings-words-failed", |settings, window, cx| {
            settings.demo_page(SettingsPage::Folders, window, cx);
            settings.demo_words(
                |words| {
                    let missing = download::Error::NoConnection(String::new());
                    words.arrival = Some(Job::Failed(words::Trouble::Download(missing)));
                },
                cx,
            );
        }),
    ]
}

/// What pages look like in the middle of something.
fn states() -> Vec<Scene<SettingsWindow>> {
    let scene = |name, prepare: Prepare| Scene { name, size: NORMAL, settings: |_| {}, prepare };
    vec![
        scene("settings-general-clear", |settings, window, cx| {
            settings.demo_page(SettingsPage::General, window, cx);
            settings.demo_ask_to_clear(cx);
        }),
        scene("settings-general-cleared", |settings, window, cx| {
            settings.demo_page(SettingsPage::General, window, cx);
            settings.demo_clear(cx);
            settings.demo_problem("Starting with the system could not be changed: access is denied", cx);
        }),
        scene("settings-assistants-unsaved", |settings, window, cx| {
            settings.demo_page(SettingsPage::Assistants, window, cx);
            settings.demo_unsaved(cx);
        }),
        scene("settings-shortcuts-record", |settings, window, cx| {
            settings.demo_page(SettingsPage::Shortcuts, window, cx);
            settings.demo_shortcuts(|page, cx| page.demo_record(Global::ReadScreen, &[], cx), cx);
        }),
        scene("settings-shortcuts-held", |settings, window, cx| {
            settings.demo_page(SettingsPage::Shortcuts, window, cx);
            let held = Modifiers { ctrl: true, shift: true, ..Modifiers::default() };
            settings.demo_shortcuts(
                move |page, cx| page.demo_record(Global::ReadScreen, &[Press::Held(held)], cx),
                cx,
            );
        }),
        scene("settings-shortcuts-refused", |settings, window, cx| {
            settings.demo_page(SettingsPage::Shortcuts, window, cx);
            if let Ok(letter) = "v".parse() {
                settings.demo_shortcuts(
                    move |page, cx| page.demo_record(Global::PastePlain, &[Press::Key(letter)], cx),
                    cx,
                );
            }
        }),
        scene("settings-shortcuts-taken", |settings, window, cx| {
            settings.demo_page(SettingsPage::Shortcuts, window, cx);
            settings.demo_problem_with("ctrl+printscreen", "another app already uses this shortcut", cx);
        }),
        scene("settings-shortcuts-end", |settings, window, cx| {
            settings.demo_page(SettingsPage::Shortcuts, window, cx);
            settings.demo_end();
        }),
        scene("settings-recording-end", |settings, window, cx| {
            settings.demo_page(SettingsPage::Recording, window, cx);
            settings.demo_ignore(&["Terminal", "Mail", "Files", "Notes"], cx);
            settings.demo_end();
        }),
        scene("settings-recording-limit", |settings, window, cx| {
            settings.demo_page(SettingsPage::Recording, window, cx);
            settings.demo_small_limit(cx);
            settings.demo_end();
        }),
        scene("settings-recording-select", |settings, window, cx| {
            settings.demo_page(SettingsPage::Recording, window, cx);
            // Backwards from the navigation to the last control but two.
            settings.demo_keys("shift-tab shift-tab shift-tab enter down", window, cx);
        }),
        scene("settings-recording-apps", |settings, window, cx| {
            settings.demo_page(SettingsPage::Recording, window, cx);
            settings.demo_keys(
                "shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab enter t",
                window,
                cx,
            );
        }),
        scene("settings-folders-draft", |settings, window, cx| {
            settings.demo_page(SettingsPage::Folders, window, cx);
            // Past the four folders to what the rule looks at, then the words, then the folder.
            settings.demo_keys(
                "shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab shift-tab \
                 enter down down enter tab r e c e i p t tab enter down enter",
                window,
                cx,
            );
        }),
        scene("settings-folders-rules", |settings, window, cx| {
            settings.demo_page(SettingsPage::Folders, window, cx);
            settings.demo_rules(cx);
        }),
        scene("settings-folders-end", |settings, window, cx| {
            settings.demo_page(SettingsPage::Folders, window, cx);
            settings.demo_rules(cx);
            settings.demo_end();
        }),
        scene("settings-appearance-end", |settings, window, cx| {
            settings.demo_page(SettingsPage::Appearance, window, cx);
            settings.demo_end();
        }),
        scene("settings-about-end", |settings, window, cx| {
            settings.demo_page(SettingsPage::About, window, cx);
            settings.demo_end();
        }),
        scene("settings-keyboard", |settings, window, cx| {
            settings.demo_page(SettingsPage::General, window, cx);
            settings.demo_keys("tab tab", window, cx);
        }),
    ]
}

fn devices() -> Vec<Scene<SettingsWindow>> {
    use copyard_sync::{Adding, Asking, Nearby};

    let scene =
        |name, settings: fn(&mut Settings), prepare: Prepare| Scene { name, size: NORMAL, settings, prepare };
    let on = |settings: &mut Settings| settings.devices.on = true;
    vec![
        scene(
            "settings-devices",
            |_| {},
            |settings, window, cx| {
                settings.demo_page(SettingsPage::Devices, window, cx);
            },
        ),
        scene("settings-devices-connected", on, |settings, window, cx| {
            settings.demo_page(SettingsPage::Devices, window, cx);
            settings.demo_devices(None, cx);
        }),
        scene("settings-devices-adding", on, |settings, window, cx| {
            settings.demo_page(SettingsPage::Devices, window, cx);
            let ticket = format!("copyard://connect/{}", "AbCdEf0123456789".repeat(6));
            let laptop = Nearby { key: "key".into(), name: "Laptop".into(), system: "windows".into() };
            settings.demo_devices(Some(Adding { ticket, nearby: vec![laptop], ..Adding::default() }), cx);
        }),
        scene("settings-devices-question", on, |settings, window, cx| {
            settings.demo_page(SettingsPage::Devices, window, cx);
            let asking = Asking {
                name: "Laptop".into(),
                system: "windows".into(),
                code: "482913".into(),
                is_confirmed: false,
            };
            settings.demo_devices(Some(Adding { asking: Some(asking), ..Adding::default() }), cx);
        }),
    ]
}

fn assistants() -> Vec<Scene<SettingsWindow>> {
    let scene =
        |name, size, settings: fn(&mut Settings), prepare: Prepare| Scene { name, size, settings, prepare };
    let on = |settings: &mut Settings| settings.assistants.allowed = true;
    vec![
        scene(
            "settings-assistants",
            NORMAL,
            |_| {},
            |settings, window, cx| {
                settings.demo_page(SettingsPage::Assistants, window, cx);
            },
        ),
        scene("settings-assistants-folders", NORMAL, on, |settings, window, cx| {
            settings.demo_page(SettingsPage::Assistants, window, cx);
            settings.demo_assistants(&["Work", "Snippets"], cx);
        }),
        scene("settings-assistants-nothing", NORMAL, on, |settings, window, cx| {
            settings.demo_page(SettingsPage::Assistants, window, cx);
            settings.demo_assistants(&[], cx);
        }),
        scene("settings-assistants-sessions", NORMAL, on, |settings, window, cx| {
            settings.demo_page(SettingsPage::Assistants, window, cx);
            settings.demo_client(Client::Codex, cx);
            settings.demo_sessions(cx);
            settings.demo_end();
        }),
        scene("settings-assistants-small", SMALLEST, on, |settings, window, cx| {
            settings.demo_page(SettingsPage::Assistants, window, cx);
            settings.demo_client(Client::ClaudeCode, cx);
            settings.demo_end();
        }),
        scene("settings-assistants-keyboard", NORMAL, on, |settings, window, cx| {
            settings.demo_page(SettingsPage::Assistants, window, cx);
            settings.demo_keys("tab", window, cx);
        }),
    ]
}
