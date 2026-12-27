//! What assistants like Claude or Codex may see, how to connect them, and what they did.

use std::time::Duration;

use copyard_core::{
    ClipId, Group, GroupId, Kind,
    assistants::{Client, Program, Session, Sessions},
    settings::Settings,
    t, time,
};
use copyard_platform::dirs;
use gpui::{
    AnyElement, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, div, prelude::FluentBuilder, px,
};

use super::{
    Content,
    page::{Section, Setting, help, sections, set},
};
use crate::{
    clip::{parts::folder_icon, when, words},
    groups::level,
    model::Model,
    request::Request,
    theme::ActiveTheme,
    ui::{Button, Icon, IconButton, MONO, Segmented, Switch, column, row},
};

pub struct Assistants {
    model: Entity<Model>,
    client: Client,
    program: Program,
    sessions: Vec<Session>,
    /// All sessions are shown, not only the last few.
    all: bool,
    /// The session whose clips are shown, with their names.
    open: Option<(String, Vec<SharedString>)>,
    /// Runs while the button says that the text was copied.
    copied: Option<Task<()>>,
    _changes: [Subscription; 2],
}

/// Sessions that are shown at first.
const FEW: usize = 5;
/// Clips that are named in one session.
const NAMED: usize = 8;

impl Content for Assistants {
    fn new(model: Entity<Model>, window: &mut Window, cx: &mut Context<Self>) -> Assistants {
        let changes = [
            cx.observe(&model, |_, _, cx| cx.notify()),
            // Assistants write the list on their own. It is read when someone can look at it.
            cx.observe_window_activation(window, |page, window, cx| {
                if window.is_window_active() && !cfg!(feature = "snapshots") {
                    page.sessions = last_sessions();
                    cx.notify();
                }
            }),
        ];
        Assistants {
            model,
            client: Client::ClaudeDesktop,
            program: program(),
            sessions: last_sessions(),
            all: false,
            open: None,
            copied: None,
            _changes: changes,
        }
    }
}

/// Pictures of this page never show what is on the computer they are made on.
fn last_sessions() -> Vec<Session> {
    if cfg!(feature = "snapshots") { Vec::new() } else { Sessions::new(&dirs::data()).list() }
}

fn program() -> Program {
    if cfg!(feature = "snapshots") {
        return Program { path: "C:\\Program Files\\Copyard\\copyard.exe".into(), data: None };
    }
    // Without a path the assistant looks for the name among the programs it can find.
    let path = dirs::program().unwrap_or_else(|_| "copyard".into());
    Program { path, data: std::env::var_os("COPYARD_DATA_DIR").map(Into::into) }
}

impl Assistants {
    fn copy(&mut self, cx: &mut Context<Self>) {
        // The shell marks it as Copyard's own, so it does not come back as a new clip.
        let text = self.client.configuration(&self.program).into();
        self.model.update(cx, |_, cx| cx.emit(Request::CopyText(text)));
        self.copied = Some(cx.spawn(async move |page, cx| {
            cx.background_executor().timer(Duration::from_millis(1600)).await;
            let _ = page.update(cx, |page, cx| {
                page.copied = None;
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn clear(&mut self, cx: &mut Context<Self>) {
        match Sessions::new(&dirs::data()).clear() {
            Ok(()) => {
                self.sessions.clear();
                self.open = None;
            }
            Err(error) => log::warn!("the sessions of assistants could not be removed: {error}"),
        }
        cx.notify();
    }

    /// Shows the clips a session read, or hides them again.
    fn toggle(&mut self, id: &str, cx: &mut Context<Self>) {
        let shown = self.open.take().is_some_and(|(open, _)| open == id);
        let session = self.sessions.iter().find(|session| session.id == id);
        if let Some(session) = session.filter(|_| !shown) {
            let names = session.clips.iter().take(NAMED).map(|clip| self.name(*clip, cx)).collect();
            self.open = Some((session.id.clone(), names));
        }
        cx.notify();
    }

    fn name(&self, clip: ClipId, cx: &Context<Self>) -> SharedString {
        let Some(detail) = self.model.read(cx).detail(clip) else {
            return t!("A clip that is gone").into();
        };
        let name = words::words(&detail.row).head;
        match name.is_empty() {
            true if detail.row.kind == Kind::Image => t!("A picture").into(),
            true => t!("A clip without text").into(),
            false => name.replace('\n', " ").into(),
        }
    }

    fn render_limits(&self, cx: &mut Context<Self>) -> Section {
        let theme = *cx.theme();
        let model = self.model.read(cx);
        let groups = model.groups().to_vec();
        let assistants = model.settings().assistants.clone();
        let chosen = assistants.folders;
        let what = Setting::new(t!("Clips"))
            .when(chosen.as_ref().is_some_and(|chosen| !names_any(chosen, &groups)), |line| {
                line.help(match groups.is_empty() {
                    true => t!("There are no folders yet, so they see nothing."),
                    false => t!("No folder is chosen, so they see nothing."),
                })
            })
            .control(
                Segmented::new(
                    "what",
                    t!("Clips assistants can see"),
                    &[(false, t!("All clips")), (true, t!("Some folders"))],
                    chosen.is_some(),
                    set(&self.model, |settings, limited: bool| {
                        let folders = &mut settings.assistants.folders;
                        *folders = limited.then(|| folders.take().unwrap_or_default());
                    }),
                )
                .segment(104.),
            );
        let lines = chosen.iter().flat_map(|chosen| {
            groups.iter().map(|group| {
                let (id, name) = (group.id, group.name.to_string());
                let outer = is_inside(group, chosen, &groups);
                let model = self.model.clone();
                Setting::new(name.clone())
                    .when(outer, |line| line.help(t!("Comes with the folder around it.")))
                    .lead(
                        folder_icon(theme.group(group.color), 18.).ml(px(18. * level(group, &groups) as f32)),
                    )
                    .control(
                        Switch::new(
                            ("folder", id.0 as u64),
                            t!("Show {folder} to assistants", folder = name),
                            outer || chosen.contains(&id),
                            move |on, _, cx| {
                                model.update(cx, |model, cx| {
                                    model.update_settings(|settings| choose(settings, id, on), cx);
                                });
                            },
                        )
                        .disabled(outer),
                    )
            })
        });
        Section::new(t!("What they can do"))
            .note(t!("Passwords and keys that Copyard recognizes stay hidden, like clips from apps that are never recorded."))
            .line(what)
            .lines(lines.collect::<Vec<_>>())
            .line(
                Setting::new(t!("Save new clips"))
                    .help(t!("They can add clips, but never change or delete one."))
                    .control(Switch::new(
                        "save",
                        t!("Let assistants save new clips"),
                        assistants.can_save,
                        set(&self.model, |settings, on| settings.assistants.can_save = on),
                    )),
            )
    }

    fn render_setup(&self, cx: &mut Context<Self>) -> Section {
        let theme = *cx.theme();
        let page = cx.entity();
        let clients = Client::ALL.map(|client| (client, client.name()));
        let text: SharedString = self.client.configuration(&self.program).into();
        let copied = self.copied.is_some();
        let allowed = self.model.read(cx).settings().assistants.allowed;
        let section = Section::new(t!("Connect an assistant")).when(!allowed, |section| {
            section.note(t!("An assistant gets nothing until the switch at the top is on."))
        });
        section.line(
            column()
                .p(px(14.))
                .gap(px(12.))
                .child(
                    row().child(
                        Segmented::new(
                            "client",
                            t!("Assistant"),
                            &clients,
                            self.client,
                            move |client, _, cx| {
                                page.update(cx, |page, cx| {
                                    page.client = client;
                                    page.copied = None;
                                    cx.notify();
                                });
                            },
                        )
                        .segment(103.),
                    ),
                )
                .child(
                    row()
                        .gap(px(16.))
                        .justify_between()
                        .child(div().flex_1().min_w_0().child(help(self.client.place(), &theme)))
                        .child(
                            Button::new("copy", if copied { t!("Copied") } else { t!("Copy") })
                                .icon(if copied { Icon::Check } else { Icon::Copy })
                                .tab()
                                .on_click(cx.listener(|page, _, _, cx| page.copy(cx))),
                        ),
                )
                .child(
                    div()
                        .id("configuration")
                        .role(gpui::Role::Label)
                        .aria_label(text.clone())
                        .px(px(12.))
                        .py(px(10.))
                        .rounded(px(8.))
                        .bg(theme.window)
                        .border_1()
                        .border_color(theme.line)
                        .font_family(MONO)
                        .text_size(px(12.))
                        .line_height(px(18.))
                        .text_color(theme.ink2)
                        .child(text),
                ),
        )
    }

    fn render_session(&self, session: &Session, cx: &mut Context<Self>) -> Setting {
        let theme = *cx.theme();
        let names = self.open.as_ref().filter(|(open, _)| *open == session.id).map(|(_, names)| names);
        let more = session.read as usize - names.map_or(0, Vec::len).min(session.read as usize);
        let clips = names.map(|names| {
            column()
                .pt(px(6.))
                .pb(px(6.))
                .gap(px(4.))
                .text_size(px(12.))
                .line_height(px(18.))
                .text_color(theme.ink2)
                .children(names.iter().map(|name| div().truncate().child(name.clone())))
                .when(more > 0, |list| {
                    list.child(div().text_color(theme.ink3).child(t!("and {number} more", number = more)))
                })
        });
        let (id, open) = (session.id.clone(), names.is_some());
        let control =
            row().flex_none().gap(px(6.)).child(help(when::ago(session.last_at, time::now()), &theme)).child(
                if session.clips.is_empty() {
                    div().size(px(28.)).into_any_element()
                } else {
                    IconButton::new(
                        SharedString::from(id.clone()),
                        if open { Icon::ChevronDown } else { Icon::ChevronRight },
                        if open { t!("Hide the clips it read") } else { t!("Show the clips it read") },
                    )
                    .size(28.)
                    .quiet()
                    .tab()
                    .on_click(cx.listener(move |page, _, _, cx| page.toggle(&id, cx)))
                    .into_any_element()
                },
            );
        Setting::new(session.assistant.clone()).help(did(session)).control(control).below(clips)
    }

    fn render_sessions(&self, cx: &mut Context<Self>) -> Section {
        let theme = *cx.theme();
        let section = Section::new(t!("What assistants did"));
        if self.sessions.is_empty() {
            return section.line(
                div()
                    .px(px(14.))
                    .py(px(14.))
                    .child(help(t!("No assistant has asked for anything yet."), &theme)),
            );
        }
        let shown = if self.all { self.sessions.len() } else { FEW };
        let lines: Vec<AnyElement> = self
            .sessions
            .iter()
            .take(shown)
            .map(|session| self.render_session(session, cx).into_any_element())
            .collect();
        section.lines(lines).line(
            row()
                .px(px(14.))
                .py(px(8.))
                .gap(px(8.))
                .justify_end()
                .when(self.sessions.len() > shown, |line| {
                    line.child(
                        Button::new("all", t!("Show all {number}", number = self.sessions.len()))
                            .tab()
                            .on_click(cx.listener(|page, _, _, cx| {
                                page.all = true;
                                cx.notify();
                            })),
                    )
                })
                .child(
                    Button::new("clear", t!("Clear this list"))
                        .tab()
                        .on_click(cx.listener(|page, _, _, cx| page.clear(cx))),
                ),
        )
    }
}

impl Render for Assistants {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let allowed = self.model.read(cx).settings().assistants.allowed;
        let first = Section::new("").line(
            Setting::new(t!("Let assistants use my clips"))
                .help(t!("Assistants you connect below can search and read your clips. \
                     What they read is usually sent to the company that runs them."))
                .control(Switch::new(
                    "allowed",
                    t!("Let assistants use my clips"),
                    allowed,
                    set(&self.model, |settings, on| settings.assistants.allowed = on),
                )),
        );
        sections()
            .child(first)
            .child(self.render_limits(cx))
            .child(self.render_setup(cx))
            .child(self.render_sessions(cx))
    }
}

fn choose(settings: &mut Settings, folder: GroupId, on: bool) {
    let folders = settings.assistants.folders.get_or_insert_default();
    folders.retain(|id| *id != folder);
    if on {
        folders.push(folder);
    }
}

fn names_any(chosen: &[GroupId], groups: &[Group]) -> bool {
    groups.iter().any(|group| chosen.contains(&group.id))
}

/// Whether a folder around this one is chosen. What is inside comes with it.
fn is_inside(group: &Group, chosen: &[GroupId], groups: &[Group]) -> bool {
    let mut parent = group.parent;
    // The limit only matters if the database is broken.
    for _ in 0..16 {
        let Some(id) = parent else { return false };
        if chosen.contains(&id) {
            return true;
        }
        parent = groups.iter().find(|group| group.id == id).and_then(|group| group.parent);
    }
    false
}

/// What a session did, in a few words.
fn did(session: &Session) -> String {
    let mut parts = Vec::new();
    match session.searches {
        0 => {}
        1 => parts.push(t!("searched once").to_owned()),
        times => parts.push(t!("searched {times} times", times)),
    }
    if session.shown > 0 {
        parts.push(t!("saw parts of {clips}", clips = words::count(session.shown, "clip")));
    }
    if session.read > 0 {
        parts.push(t!("read {clips}", clips = words::count(session.read, "clip")));
    }
    if session.saved > 0 {
        parts.push(t!("saved {clips}", clips = words::count(session.saved, "clip")));
    }
    match session.refused {
        0 => {}
        1 => parts.push(t!("was turned down once").to_owned()),
        times => parts.push(t!("was turned down {times} times", times)),
    }
    let last = parts.pop().unwrap_or_else(|| t!("connected").to_owned());
    let text = match parts.is_empty() {
        true => last,
        false => t!("{others} and {last}", others = parts.join(", "), last),
    };
    words::capitalized(&text)
}

#[cfg(feature = "snapshots")]
impl Assistants {
    pub fn demo_client(&mut self, client: Client, cx: &mut Context<Self>) {
        self.client = client;
        cx.notify();
    }

    /// Sessions that never were, the first of them open.
    pub fn demo_sessions(&mut self, clips: Vec<ClipId>, cx: &mut Context<Self>) {
        const MINUTE: i64 = 60_000;
        let now = time::now();
        let session = |assistant: &str, ago: i64, searches, shown, read, saved, refused| Session {
            searches,
            shown,
            read,
            saved,
            refused,
            ..Session::new(assistant, 0, now - ago * MINUTE)
        };
        let mut first = session("Claude Code", 4, 3, 24, 0, 1, 0);
        for clip in clips {
            first.has_read(clip);
        }
        self.sessions = vec![
            first,
            session("Cursor", 47, 1, 6, 0, 0, 0),
            session("Claude Desktop", 60 * 26, 0, 0, 0, 0, 1),
            session("Codex", 60 * 24 * 5, 2, 11, 0, 0, 0),
            session("Claude Desktop", 60 * 24 * 6, 0, 0, 0, 0, 0),
            session("Claude Code", 60 * 24 * 9, 1, 3, 0, 2, 0),
        ];
        let id = self.sessions[0].id.clone();
        self.toggle(&id, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_session_is_told_in_a_sentence() {
        let session = Session { searches: 3, shown: 1_200, read: 1, ..Session::default() };
        assert_eq!(did(&session), "Searched 3 times, saw parts of 1,200 clips and read 1 clip");
        assert_eq!(did(&Session { refused: 1, ..Session::default() }), "Was turned down once");
        assert_eq!(did(&Session::default()), "Connected");
    }

    #[test]
    fn a_folder_is_chosen_once() {
        let mut settings = Settings::default();
        choose(&mut settings, GroupId(3), true);
        choose(&mut settings, GroupId(3), true);
        assert_eq!(settings.assistants.folders, Some(vec![GroupId(3)]));
        choose(&mut settings, GroupId(3), false);
        assert_eq!(settings.assistants.folders, Some(Vec::new()));
    }

    #[cfg(feature = "snapshots")]
    #[gpui::test]
    fn the_shell_copies_the_text_for_an_assistant(cx: &mut gpui::TestAppContext) {
        let model = cx.update(Model::empty);
        let mut requests = cx.events::<Request, _>(&model);
        let page = cx.add_window(|window, cx| Assistants::new(model, window, cx));
        page.update(cx, |page, _, cx| page.copy(cx)).unwrap();
        assert!(matches!(requests.try_recv(), Ok(Request::CopyText(_))));
        assert!(cx.read_from_clipboard().is_none(), "macOS would take it for a new clip");
    }
}
