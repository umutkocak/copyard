//! How clips get into folders without anyone putting them there.

use std::path::PathBuf;

use copyard_core::{Condition, Group, GroupId, Kind, Rule, lang, mark, t};
use gpui::{
    AppContext, Context, Div, Entity, Focusable, FontWeight, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, SharedString, Styled, Subscription, Window, div, prelude::FluentBuilder, px,
};
use gpui_base::input::{InputEvent, InputState};

use super::{
    Content,
    page::{Section, Setting, help, sections, set},
    words as word_list,
};
use crate::{
    clip::{
        parts::{app_icon, folder_icon},
        words::file_name,
    },
    groups::level,
    model::{Model, words::neighbor},
    theme::ActiveTheme,
    ui::{Button, Icon, IconButton, Select, Switch, focus_place, menu::Item, row},
};

pub struct Folders {
    model: Entity<Model>,
    draft: Draft,
    /// For a website or words.
    text: Entity<InputState>,
    /// A word list that lies next to the program.
    pub neighbor: Option<PathBuf>,
    _changes: [Subscription; 2],
}

/// The rule in the last line, which is not there yet.
struct Draft {
    about: Subject,
    app: Option<String>,
    kind: Option<Kind>,
    folder: Option<GroupId>,
}

/// What a rule looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Subject {
    App,
    Site,
    Words,
    Kind,
}

const SUBJECTS: [(Subject, &str); 4] = [
    (Subject::App, mark!("from the app")),
    (Subject::Site, mark!("from the website")),
    (Subject::Words, mark!("with the words")),
    (Subject::Kind, mark!("that are")),
];

const KINDS: [(Kind, &str); 8] = [
    (Kind::Text, mark!("text")),
    (Kind::Link, mark!("links")),
    (Kind::Email, mark!("mail addresses")),
    (Kind::Phone, mark!("phone numbers")),
    (Kind::Color, mark!("colors")),
    (Kind::Code, mark!("code")),
    (Kind::Image, mark!("pictures")),
    (Kind::Files, mark!("files")),
];

impl Content for Folders {
    fn new(model: Entity<Model>, window: &mut Window, cx: &mut Context<Self>) -> Folders {
        let text = cx.new(|cx| InputState::new(window, cx));
        let changes = [
            cx.observe(&model, |_, _, cx| cx.notify()),
            cx.subscribe(&text, |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }),
        ];
        let draft = Draft { about: Subject::App, app: None, kind: None, folder: None };
        Folders { model, draft, text, neighbor: neighbor(), _changes: changes }
    }
}

impl Folders {
    /// The condition of the draft once it is complete.
    fn condition(&self, cx: &Context<Self>) -> Option<Condition> {
        let text = || Some(self.text.read(cx).value().trim().to_owned()).filter(|text| !text.is_empty());
        match self.draft.about {
            Subject::App => self.draft.app.clone().map(Condition::App),
            Subject::Site => text().map(|text| Condition::Site(host(&text))),
            Subject::Words => text().map(Condition::Contains),
            Subject::Kind => self.draft.kind.map(Condition::Kind),
        }
    }

    fn add(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(when), Some(folder)) = (self.condition(cx), self.draft.folder) else { return };
        self.model.update(cx, |model, cx| {
            let known = model.rules().iter().any(|rule| rule.when == when && rule.group == folder);
            if !known {
                model.add_rule(folder, when, cx);
            }
        });
        // The folder stays, because the next rule is often about the same one.
        self.draft.app = None;
        self.draft.kind = None;
        self.text.update(cx, |text, cx| text.set_value("", window, cx));
        cx.notify();
    }

    fn render_rule(&self, rule: &Rule, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let strong =
            |text: SharedString| div().font_weight(FontWeight::MEDIUM).text_color(theme.ink).child(text);
        let folder = self.model.read(cx).group(rule.group);
        let folder = folder.map(|group| (theme.group(group.color), group.name.to_string()));
        let sentence = match (&rule.when, &folder) {
            (Condition::App(_), Some(_)) => t!("Clips from {app} go to {folder}"),
            (Condition::App(_), None) => t!("Clips from {app} go to a folder that is gone"),
            (Condition::Site(_), Some(_)) => t!("Clips from {website} go to {folder}"),
            (Condition::Site(_), None) => t!("Clips from {website} go to a folder that is gone"),
            (Condition::Contains(_), Some(_)) => t!("Clips with {words} go to {folder}"),
            (Condition::Contains(_), None) => t!("Clips with {words} go to a folder that is gone"),
            (Condition::Kind(_), Some(_)) => t!("Clips that are {kind} go to {folder}"),
            (Condition::Kind(_), None) => t!("Clips that are {kind} go to a folder that is gone"),
        };
        let line = row().flex_1().min_w_0().flex_wrap().gap(px(5.));
        let sentence = compose(line, sentence, |line, place| match (&rule.when, &folder) {
            (_, Some((color, name))) if place == "folder" => {
                line.child(folder_icon(*color, 18.)).child(strong(name.clone().into()))
            }
            (Condition::App(key), _) => {
                let app = self.model.read(cx).app_by_key(key).cloned();
                let name = app.as_ref().map_or_else(|| file_name(key).to_owned(), |app| app.name.to_string());
                let icon = app_icon(app.map(|app| app.id), Icon::Apps, 18., false, &self.model, window, cx);
                line.child(icon).child(strong(name.into()))
            }
            (Condition::Site(site), _) => line.child(strong(site.clone().into())),
            (Condition::Contains(words), _) => line.child(strong(lang::quoted(words).into())),
            (Condition::Kind(kind), _) => {
                let name = KINDS.iter().find(|(other, _)| other == kind).map_or("text", |(_, name)| *name);
                line.child(strong(lang::text(name).into()))
            }
        });
        let id = rule.id;
        row().min_h(px(46.)).px(px(14.)).py(px(8.)).gap(px(10.)).text_color(theme.ink2).child(sentence).child(
            IconButton::new(("rule", id as u64), Icon::DismissSmall, t!("Remove this rule"))
                .size(28.)
                .quiet()
                .tab()
                .on_click(cx.listener(move |page, _, _, cx| {
                    page.model.update(cx, |model, cx| model.delete_rule(id, cx));
                })),
        )
    }

    fn render_draft(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let about = self.draft.about;
        let ready = self.condition(cx).is_some() && self.draft.folder.is_some();
        let line = row().flex_wrap().gap(px(7.)).px(px(14.)).py(px(9.)).text_color(theme.ink2);
        compose(line, t!("Clips {about} {what} go to {folder}"), |line, place| match (place, about) {
            ("about", _) => line.child(self.choose_subject(cx)),
            ("folder", _) => line.child(self.choose_folder(cx)),
            (_, Subject::App) => line.child(self.choose_app(cx)),
            (_, Subject::Kind) => line.child(self.choose_kind(cx)),
            (_, Subject::Site) => line.child(self.field("example.com", window, cx)),
            (_, Subject::Words) => line.child(self.field(t!("invoice"), window, cx)),
        })
        .child(div().flex_1())
        .child(
            Button::new("add", t!("Add"))
                .disabled(!ready)
                .tab()
                .on_click(cx.listener(|page, _, window, cx| page.add(window, cx))),
        )
    }

    fn choose_subject(&self, cx: &mut Context<Self>) -> Select {
        let page = cx.entity();
        Select::new(
            "about",
            t!("What the rule looks at"),
            SUBJECTS.map(|(subject, name)| (subject, lang::text(name).into())),
            self.draft.about,
            move |subject, window, cx| {
                page.update(cx, |page, cx| {
                    page.draft.about = subject;
                    page.text.update(cx, |text, cx| text.set_value("", window, cx));
                    cx.notify();
                });
            },
        )
    }

    fn choose_app(&self, cx: &mut Context<Self>) -> Select {
        let (model, page) = (self.model.clone(), cx.entity());
        let chosen = self.draft.app.as_ref().map(|key| {
            let app = self.model.read(cx).app_by_key(key);
            app.map_or_else(|| file_name(key).to_owned(), |app| app.name.to_string())
        });
        let empty = chosen.is_none();
        Select::menu(
            "app",
            t!("The app"),
            chosen.unwrap_or_else(|| t!("Choose an app").into()),
            move |menu, _, cx| {
                let apps: Vec<_> = model.read(cx).apps_by_count().into_iter().cloned().collect();
                let items: Vec<Item> = apps
                    .into_iter()
                    .map(|app| {
                        let icon = model.update(cx, |model, cx| model.icon(app.id, 40, cx));
                        let (page, key) = (page.clone(), app.key.to_string());
                        Item::new(app.name.to_string(), move |_, cx| {
                            page.update(cx, |page, cx| {
                                page.draft.app = Some(key.clone());
                                cx.notify();
                            });
                        })
                        .picture(icon)
                    })
                    .collect();
                menu.filter(t!("Find an app")).items(items)
            },
        )
        .empty(empty)
        .menu_width(240.)
    }

    fn choose_kind(&self, cx: &mut Context<Self>) -> Select {
        let (page, chosen) = (cx.entity(), self.draft.kind);
        let name = KINDS.iter().find(|(kind, _)| Some(*kind) == chosen).map(|(_, name)| lang::text(name));
        Select::menu(
            "kind",
            t!("The kind of clip"),
            name.unwrap_or(t!("Choose a kind")),
            move |menu, _, _| {
                menu.items(KINDS.map(|(kind, name)| {
                    let page = page.clone();
                    Item::new(lang::text(name), move |_, cx| {
                        page.update(cx, |page, cx| {
                            page.draft.kind = Some(kind);
                            cx.notify();
                        });
                    })
                    .checked(chosen == Some(kind))
                }))
            },
        )
        .empty(name.is_none())
    }

    fn choose_folder(&self, cx: &mut Context<Self>) -> Select {
        let (model, page, chosen) = (self.model.clone(), cx.entity(), self.draft.folder);
        let name = chosen.and_then(|id| self.model.read(cx).group(id)).map(|group| group.name.to_string());
        let empty = name.is_none();
        Select::menu(
            "folder",
            t!("The folder"),
            name.unwrap_or_else(|| t!("Choose a folder").into()),
            move |menu, _, cx| {
                let theme = *cx.theme();
                let groups = model.read(cx).groups().to_vec();
                menu.items(groups.iter().map(|group| {
                    let (page, id) = (page.clone(), group.id);
                    Item::new(group.name.to_string(), move |_, cx| {
                        page.update(cx, |page, cx| {
                            page.draft.folder = Some(id);
                            cx.notify();
                        });
                    })
                    .dot(theme.group(group.color))
                    .level(level(group, &groups))
                    .checked(chosen == Some(id))
                }))
            },
        )
        .empty(empty)
        .menu_width(220.)
    }

    fn field(&self, example: &'static str, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let empty = self.text.read(cx).value().is_empty();
        let focus = self.text.focus_handle(cx);
        row()
            .relative()
            .h(px(30.))
            .w(px(150.))
            .px(px(10.))
            .rounded(px(8.))
            .bg(theme.window)
            .border_1()
            .border_color(if focus.is_focused(window) { theme.accent_ink } else { theme.line_strong })
            .text_color(theme.ink)
            .on_key_down(cx.listener(|page, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "enter" {
                    page.add(window, cx);
                }
            }))
            .when(empty, |field| {
                field.child(div().absolute().left(px(10.)).text_color(theme.ink3).child(example))
            })
            .child(div().flex_1().min_w_0().child(gpui_base::Input::new(&self.text)))
            .child(focus_place(&focus))
    }

    fn render_automatic(&self, groups: &[Group], cx: &mut Context<Self>) -> Section {
        let theme = *cx.theme();
        let model = &self.model;
        let lines = groups.iter().map(|group| {
            let id = group.id;
            let model = model.clone();
            let name = group.name.to_string();
            Setting::new(name.clone())
                .lead(folder_icon(theme.group(group.color), 18.).ml(px(18. * level(group, groups) as f32)))
                .control(Switch::new(
                    ("auto", id.0 as u64),
                    t!("Fill {folder} automatically", folder = name),
                    group.auto,
                    move |auto, _, cx| model.update(cx, |model, cx| model.set_group_auto(id, auto, cx)),
                ))
        });
        Section::new(t!("Folders that fill themselves"))
            .note(t!("Copyard puts a new clip here without asking when it is like the ones inside."))
            .lines(lines)
    }
}

/// A sentence with more than words in its places. Languages have them in another order, so `fill` adds
/// to the line what belongs in the place it is asked for.
fn compose(line: Div, sentence: &'static str, mut fill: impl FnMut(Div, &str) -> Div) -> Div {
    let say = |line: Div, words: &'static str| match words.trim() {
        "" => line,
        words => line.child(words),
    };
    sentence.split('{').fold(line, |line, piece| match piece.split_once('}') {
        Some((place, words)) => say(fill(line, place), words),
        None => say(line, piece),
    })
}

/// The host of what may be a whole address.
fn host(text: &str) -> String {
    let rest = text.split_once("://").map_or(text, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#', ':']).next().unwrap_or(rest);
    host.trim_start_matches("www.").to_lowercase()
}

impl Render for Folders {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let model = self.model.read(cx);
        let smart = model.settings().smart.clone();
        let (rules, groups) = (model.rules().to_vec(), model.groups().to_vec());
        let suggestions = Section::new("")
            .line(
                Setting::new(t!("Groups that make themselves"))
                    .help(t!(
                        "Copyard sees what a clip is about, such as travel or recipes, and lists the groups in \
                         the panel. This happens on your computer."
                    ))
                    .control(Switch::new(
                        "topics",
                        t!("Groups that make themselves"),
                        smart.topics,
                        set(&self.model, |settings, on| settings.smart.topics = on),
                    )),
            )
            .line(
                Setting::new(t!("Suggest a folder for new clips"))
                    .help(t!(
                        "Copyard learns from the clips you put into folders. This happens on your computer."
                    ))
                    .control(Switch::new(
                        "suggest",
                        t!("Suggest a folder for new clips"),
                        smart.suggest,
                        set(&self.model, |settings, on| settings.smart.suggest = on),
                    )),
            )
            .line(
                Setting::new(t!("Put clips into a folder without asking when it is certain")).control(
                    Switch::new(
                        "certain",
                        t!("Put clips into a folder without asking when it is certain"),
                        smart.file_automatically && smart.suggest,
                        set(&self.model, |settings, on| settings.smart.file_automatically = on),
                    )
                    .disabled(!smart.suggest),
                ),
            );
        let page = sections().child(suggestions).child(word_list::section(
            &self.model,
            self.neighbor.as_deref(),
            &theme,
            cx,
        ));
        if groups.is_empty() {
            return page.child(
                Section::new(t!("Rules")).line(
                    row()
                        .px(px(14.))
                        .min_h(px(46.))
                        .child(help(t!("There are no folders yet. You make them in the panel."), &theme)),
                ),
            );
        }
        let lines: Vec<_> =
            rules.iter().map(|rule| self.render_rule(rule, window, cx).into_any_element()).collect();
        page.child(
            Section::new(t!("Rules"))
                .note(t!("A new clip that fits a rule goes straight into its folder."))
                .lines(lines)
                .line(self.render_draft(window, cx)),
        )
        .child(self.render_automatic(&groups, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_address_becomes_its_host() {
        assert_eq!(host("https://www.Example.com/a/b?c"), "example.com");
        assert_eq!(host("docs.rs"), "docs.rs");
        assert_eq!(host("http://localhost:3000/x"), "localhost");
    }

    #[test]
    fn every_kind_has_a_name() {
        for kind in Kind::ALL {
            assert!(KINDS.iter().any(|(other, _)| *other == kind), "{kind:?}");
        }
    }
}
