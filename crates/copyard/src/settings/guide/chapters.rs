//! What the guide is about, in the order in which somebody new would want to know it.

use std::rc::Rc;

use copyard_core::{ClipRow, Kind, Query, mark, meaning::Calendar, settings::PanelView, t, time};
use copyard_platform::{drag, typing, window::CAN_HIDE_IN_CAPTURES};
use gpui::{Context, SharedString};

use super::{Film, Keys, Offer, find, paste, rest, screen};
use crate::{
    clip::when,
    floating,
    model::Model,
    request::{Purpose, Request, SettingsPage},
    ui::Icon,
};

/// One thing Copyard can do.
pub struct Chapter {
    pub(super) name: &'static str,
    pub(super) icon: Icon,
    pub(super) text: &'static str,
    pub(super) film: Film,
    pub(super) keys: &'static [Keys],
    pub(super) offer: fn(&mut Model, &mut Context<Model>) -> Option<Offer>,
    /// Not every system lets Copyard do everything.
    pub(super) exists: fn() -> bool,
}

pub struct Part {
    pub title: &'static str,
    pub chapters: &'static [Chapter],
}

const fn film(scene: fn(&super::Stage) -> gpui::Div, length: f32, rest: f32) -> Film {
    Film { scene, length, rest }
}

pub const PARTS: &[Part] = &[
    Part { title: mark!("Find"), chapters: FIND },
    Part { title: mark!("Paste"), chapters: PASTE },
    Part { title: mark!("On the screen"), chapters: SCREEN },
    Part { title: mark!("Keep in order"), chapters: ORDER },
    Part { title: mark!("Keep private"), chapters: PRIVATE },
    Part { title: mark!("With other programs"), chapters: OTHERS },
];

const FIND: &[Chapter] = &[
    Chapter {
        name: mark!("Open it anywhere"),
        icon: Icon::Clipboard,
        text: mark!(
            "Everything you copy is kept. Press the shortcut in any app, type a few letters and press \
             Enter. The clip is pasted right where you were."
        ),
        film: film(find::open, 6.2, 2.9),
        keys: &[Keys::Global(|keys| &keys.open_panel, mark!("Open")), Keys::Panel("enter", mark!("Paste"))],
        offer: open,
        exists: everywhere,
    },
    Chapter {
        name: mark!("Say what you look for"),
        icon: Icon::Search,
        text: mark!(
            "Type “links from yesterday”, “pictures from Chrome” or “phone last week”. Copyard knows \
             kinds, days, apps and folders, in English and in Turkish."
        ),
        film: film(find::ask, 7.6, 2.8),
        keys: &[Keys::Panel("tab", mark!("Keep it as a filter"))],
        offer: ask,
        exists: everywhere,
    },
    Chapter {
        name: mark!("Around the same time"),
        icon: Icon::History,
        text: mark!(
            "You find the booking code, but not the hotel? Ask what else you copied in the same \
             minutes. It is often right beside it."
        ),
        film: film(find::around, 6.5, 4.4),
        keys: &[
            Keys::Panel("alt-enter", mark!("What was copied around a clip")),
            Keys::Panel("escape", mark!("Back")),
        ],
        offer: open,
        exists: everywhere,
    },
    Chapter {
        name: mark!("Find it by meaning"),
        icon: Icon::Sparkle,
        text: mark!(
            "“Vacation” also finds your note about the holiday. This needs a small list of words, which \
             you can add. It works without the internet."
        ),
        film: film(find::meaning, 5., 3.2),
        keys: &[],
        offer: words,
        exists: everywhere,
    },
    Chapter {
        name: mark!("Panel or menu"),
        icon: Icon::Sidebar,
        text: mark!(
            "The panel has folders and details. The menu is a short list at the pointer, where the keys \
             1 to 9 paste a clip. You choose which of them the shortcut opens."
        ),
        film: film(find::views, 7., 3.4),
        keys: &[Keys::Panel("secondary-b", mark!("Change to the other one"))],
        offer: other_view,
        exists: everywhere,
    },
];

const PASTE: &[Chapter] = &[
    Chapter {
        name: mark!("Fill in a form"),
        icon: Icon::Form,
        text: mark!(
            "Copy a name, an address and a phone number in one go. Copyard takes them apart, and every \
             paste puts in the next one."
        ),
        film: film(paste::form, 7., 4.4),
        keys: &[Keys::Panel("secondary-enter", mark!("Paste one after another"))],
        offer: open,
        exists: everywhere,
    },
    Chapter {
        name: mark!("Collect, then paste"),
        icon: Icon::Stack,
        text: mark!(
            "Copy several things one after another, without going back and forth. Then paste them in the \
             same order."
        ),
        film: film(paste::stack, 7.6, 5.2),
        keys: &[Keys::Global(|keys| &keys.toggle_stack, mark!("Start or end"))],
        offer: collect,
        exists: everywhere,
    },
    Chapter {
        name: mark!("Change it on the way"),
        icon: Icon::Wand,
        text: mark!(
            "Paste without colors and fonts, in capital letters, as one line or as tidy JSON. The clip \
             itself stays as it was."
        ),
        film: film(paste::change, 5.8, 3.2),
        keys: &[
            Keys::Panel("shift-enter", mark!("Without formatting")),
            Keys::Panel("secondary-k", mark!("All ways")),
        ],
        offer: open,
        exists: everywhere,
    },
    Chapter {
        name: mark!("Type it out"),
        icon: Icon::Keyboard,
        text: mark!(
            "Some sites and remote computers do not let you paste. Copyard types the text for you there, \
             letter by letter."
        ),
        film: film(paste::typing, 6.6, 4.7),
        keys: &[Keys::Panel("secondary-shift-enter", mark!("Type it out"))],
        offer: open,
        exists: || typing::IS_AVAILABLE,
    },
    Chapter {
        name: mark!("Drag it out"),
        icon: Icon::Drag,
        text: mark!("Drop a clip into a mail, a chat or a folder. A picture becomes a file there."),
        film: film(paste::drag, 4.8, 2.2),
        keys: &[],
        offer: open,
        exists: drag::is_available,
    },
];

const SCREEN: &[Chapter] = &[
    Chapter {
        name: mark!("Screenshots"),
        icon: Icon::Screenshot,
        text: mark!(
            "Choose a part of the screen, draw on it, and make unreadable what nobody should see. Then \
             copy it, save it or leave it on the screen."
        ),
        film: film(screen::shot, 7.6, 5.1),
        keys: &[Keys::Global(|keys| &keys.screenshot, mark!("Take a screenshot"))],
        offer: |_, _| ask_for(t!("Take a screenshot"), Request::Screenshot(Purpose::Picture)),
        exists: || Purpose::Picture.is_available(),
    },
    Chapter {
        name: mark!("Words from a picture"),
        icon: Icon::ScanText,
        text: mark!(
            "Draw a frame around words that you cannot select, in a video or a photo. Copyard reads them \
             and copies them as text."
        ),
        film: film(screen::words, 5.8, 4.3),
        keys: &[Keys::Global(|keys| &keys.read_screen, mark!("Copy words"))],
        offer: |_, _| ask_for(t!("Copy words from the screen"), Request::Screenshot(Purpose::Words)),
        exists: || Purpose::Words.is_available(),
    },
    Chapter {
        name: mark!("Keep it in sight"),
        icon: Icon::OnScreen,
        text: mark!(
            "A code you have to type, a picture you compare with: a clip stays above all windows until \
             you double-click it away."
        ),
        film: film(screen::keep, 6.6, 4.6),
        keys: &[Keys::Panel("secondary-shift-p", mark!("Keep it on the screen"))],
        offer: keep_newest,
        exists: everywhere,
    },
    Chapter {
        name: mark!("The island"),
        icon: Icon::Oval,
        text: mark!(
            "A small sign at the top of the screen. It offers a folder for what you just copied, and \
             shows what is pasted next. It only comes when it can help."
        ),
        film: film(screen::island, 7., 1.9),
        keys: &[],
        offer: |_, _| go_to(t!("Choose when it comes"), SettingsPage::Appearance),
        exists: everywhere,
    },
];

const ORDER: &[Chapter] = &[
    Chapter {
        name: mark!("Folders that learn"),
        icon: Icon::Folder,
        text: mark!(
            "Put a few clips into a folder, and Copyard suggests it for the next one that fits. One click \
             says yes. All of this happens on your computer."
        ),
        film: film(rest::folders, 6., 3.6),
        keys: &[Keys::Panel("secondary-g", mark!("Put a clip into a folder"))],
        offer: |_, _| go_to(t!("Go to your folders"), SettingsPage::Folders),
        exists: everywhere,
    },
    Chapter {
        name: mark!("Rules that sort"),
        icon: Icon::Filter,
        text: mark!(
            "Everything from your mail app goes to Work, everything with “invoice” in it to Invoices. You \
             make such a rule once."
        ),
        film: film(rest::rules, 5., 3.45),
        keys: &[],
        offer: |_, _| go_to(t!("Make a rule"), SettingsPage::Folders),
        exists: everywhere,
    },
];

const PRIVATE: &[Chapter] = &[
    Chapter {
        name: mark!("Passwords are hidden"),
        icon: Icon::Password,
        text: mark!(
            "What looks like a password is hidden in the list. If you want, it is erased a day after \
             you last used it. What a password manager marks as secret is not kept at all."
        ),
        film: film(rest::passwords, 6.2, 3.2),
        keys: &[],
        offer: |_, _| go_to(t!("Choose what is recorded"), SettingsPage::Recording),
        exists: everywhere,
    },
    Chapter {
        name: mark!("Unseen in meetings"),
        icon: Icon::EyeOff,
        text: mark!(
            "When you share your screen, the others do not see Copyard, but you do. This is off until you \
             switch it on."
        ),
        film: film(rest::unseen, 4.8, 2.6),
        keys: &[],
        offer: hide,
        exists: || CAN_HIDE_IN_CAPTURES,
    },
];

const OTHERS: &[Chapter] = &[
    Chapter {
        name: mark!("Assistants"),
        icon: Icon::Bot,
        text: mark!(
            "Claude, Codex or Cursor can look things up in your clips. Only if you allow it, and only in \
             the folders you choose."
        ),
        film: film(rest::assistant, 6.8, 5.3),
        keys: &[],
        offer: |_, _| go_to(t!("Choose what they may read"), SettingsPage::Assistants),
        exists: everywhere,
    },
    Chapter {
        name: mark!("Terminal"),
        icon: Icon::Console,
        text: mark!("List, search, copy and add clips from the command line, or use them in a script."),
        film: film(rest::terminal, 6., 4.9),
        keys: &[],
        offer: |_, _| ask_for(t!("Copy “copyard help”"), Request::CopyText("copyard help".into())),
        exists: everywhere,
    },
];

fn everywhere() -> bool {
    true
}

// What there is to try

fn offer(
    label: impl Into<SharedString>,
    act: impl Fn(&mut Model, &mut Context<Model>) + 'static,
) -> Option<Offer> {
    Some(Offer { label: label.into(), act: Rc::new(act) })
}

fn ask_for(label: impl Into<SharedString>, request: Request) -> Option<Offer> {
    offer(label, move |_, cx| cx.emit(request.clone()))
}

fn go_to(label: &'static str, page: SettingsPage) -> Option<Offer> {
    ask_for(label, Request::Settings(page))
}

fn open(_: &mut Model, _: &mut Context<Model>) -> Option<Offer> {
    ask_for(t!("Open Copyard"), Request::Open)
}

/// Asks for something the user has, or it would be a poor example.
fn ask(model: &mut Model, cx: &mut Context<Model>) -> Option<Offer> {
    let newest = model.page(&Query::default(), 0, 60, cx).rows;
    let Some(question) = question(&newest, &when::calendar(time::now())) else { return open(model, cx) };
    ask_for(t!("Try “{question}”", question), Request::Find(question.into()))
}

/// The question that the first clip of a telling kind answers. It is really asked, so a translation has to be
/// one that the search understands.
fn question(newest: &[ClipRow], calendar: &Calendar) -> Option<&'static str> {
    let questions = |kind: Kind| match kind {
        Kind::Link => Some((t!("links from today"), t!("links from yesterday"))),
        Kind::Image => Some((t!("pictures from today"), t!("pictures from yesterday"))),
        Kind::Email => Some((t!("emails from today"), t!("emails from yesterday"))),
        Kind::Color => Some((t!("colors from today"), t!("colors from yesterday"))),
        Kind::Files => Some((t!("files from today"), t!("files from yesterday"))),
        _ => None,
    };
    newest.iter().find_map(|row| {
        let (today, yesterday) = questions(row.kind)?;
        match row.used_at {
            at if at >= (calendar.start_of)(calendar.today) => Some(today),
            at if at >= (calendar.start_of)(calendar.today - 1) => Some(yesterday),
            _ => None,
        }
    })
}

fn words(model: &mut Model, cx: &mut Context<Model>) -> Option<Offer> {
    match model.words().list() {
        Some(_) => open(model, cx),
        None => go_to(t!("Add the list of words"), SettingsPage::Folders),
    }
}

fn other_view(model: &mut Model, _: &mut Context<Model>) -> Option<Offer> {
    match model.settings().panel.view {
        PanelView::Hybrid => ask_for(t!("Open the menu"), Request::OpenAs(PanelView::Compact)),
        PanelView::Compact => ask_for(t!("Open the panel"), Request::OpenAs(PanelView::Hybrid)),
    }
}

fn collect(model: &mut Model, _: &mut Context<Model>) -> Option<Offer> {
    let label = if model.stack_in_use().is_some() { t!("End the stack") } else { t!("Start to collect") };
    offer(label, Model::toggle_stack)
}

fn keep_newest(model: &mut Model, cx: &mut Context<Model>) -> Option<Offer> {
    let newest = model.page(&Query::default(), 0, 20, cx).rows;
    match newest.iter().find(|row| floating::suits(row.kind, row.sensitive)) {
        Some(row) => ask_for(t!("Try it with your newest clip"), Request::KeepOnScreen(row.id)),
        None => open(model, cx),
    }
}

fn hide(model: &mut Model, _: &mut Context<Model>) -> Option<Offer> {
    let label =
        if model.settings().panel.hidden_in_captures { t!("Switch it off") } else { t!("Switch it on") };
    offer(label, |model, cx| {
        model.update_settings(
            |settings| settings.panel.hidden_in_captures = !settings.panel.hidden_in_captures,
            cx,
        );
    })
}

#[cfg(all(test, feature = "snapshots"))]
mod tests {
    use copyard_core::settings::Settings;
    use gpui::{AppContext, Keystroke, TestAppContext};

    use super::*;
    use crate::testing;

    fn all() -> impl Iterator<Item = &'static Chapter> {
        PARTS.iter().flat_map(|part| part.chapters)
    }

    #[test]
    fn every_chapter_is_complete() {
        for (index, chapter) in all().enumerate() {
            let name = chapter.name;
            assert!(all().take(index).all(|other| other.name != name), "{name} is there twice");
            assert!(chapter.film.rest > 0. && chapter.film.rest < chapter.film.length, "{name}");
            assert!(chapter.text.ends_with('.') && chapter.text.len() < 230, "{name}");
            for keys in chapter.keys {
                if let Keys::Panel(keys, _) = keys {
                    let here = keys.replace("secondary", "ctrl").leak();
                    assert!(Keystroke::parse(here).is_ok(), "{keys}");
                }
            }
        }
    }

    #[gpui::test]
    fn the_example_asks_for_something_that_was_copied(cx: &mut TestAppContext) {
        use copyard_core::Capture;

        const DAY: i64 = 24 * 60 * testing::MINUTE;
        let example = |clips: &[(&str, i64)], cx: &mut TestAppContext| {
            let model = testing::model(
                Settings::default(),
                |store| {
                    for (text, days) in clips {
                        testing::copy(Capture::text(text, time::now() - days * DAY), store);
                    }
                },
                cx,
            );
            cx.update_entity(&model, |model, cx| ask(model, cx).unwrap().label)
        };
        assert_eq!(
            example(&[("https://example.com", 1), ("only words", 0)], cx),
            "Try “links from yesterday”"
        );
        assert_eq!(example(&[("https://example.com", 1), ("#2B5FD4", 0)], cx), "Try “colors from today”");
        // Nobody says "links from the day before yesterday".
        assert_eq!(example(&[("https://example.com", 5), ("only words", 0)], cx), "Open Copyard");
    }

    #[gpui::test]
    fn there_is_something_to_try_even_without_a_clip(cx: &mut TestAppContext) {
        let model = cx.update(Model::empty);
        for chapter in all() {
            let offer = cx.update_entity(&model, |model, cx| (chapter.offer)(model, cx));
            assert!(offer.is_some_and(|offer| !offer.label.is_empty()), "{}", chapter.name);
        }
    }
}
