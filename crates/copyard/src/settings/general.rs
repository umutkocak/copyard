//! Starting with the computer, and what is stored.

use std::path::{Path, PathBuf};

use copyard_core::{
    Query, Scope,
    lang::{LANGUAGES, text},
    mark, t, time,
};
use gpui::{Context, Entity, IntoElement, ParentElement, Render, Styled, Subscription, Window, px};

use super::{
    Content,
    page::{Section, Setting, sections, set},
    updates,
};
use crate::{
    clip::words::{count, thousands},
    model::{Change, DeletedClips, Model},
    shell,
    ui::{Button, Select, Switch, row},
};

const AT_LOGIN: &str = if cfg!(windows) {
    mark!("Start with Windows")
} else if cfg!(target_os = "macos") {
    mark!("Open at login")
} else {
    mark!("Start when I log in")
};

pub struct General {
    model: Entity<Model>,
    clearing: Clearing,
    _changes: Subscription,
}

/// The way to an empty history: a question first, and a way back after it.
enum Clearing {
    No,
    /// This many clips would go.
    Asked(u32),
    /// This many clips went.
    Done(u32, DeletedClips),
}

impl Content for General {
    fn new(model: Entity<Model>, _: &mut Window, cx: &mut Context<Self>) -> General {
        let changes = cx.subscribe(&model, |page, _, change: &Change, cx| {
            if matches!(change, Change::Clips) {
                page.follow(cx);
            }
            cx.notify();
        });
        General { model, clearing: Clearing::No, _changes: changes }
    }
}

impl General {
    /// Clips came, went or came back.
    fn follow(&mut self, cx: &mut Context<Self>) {
        match &self.clearing {
            Clearing::Asked(_) => self.ask(cx),
            Clearing::Done(_, cleared) if !self.model.read(cx).can_restore(cleared) => {
                self.clearing = Clearing::No;
            }
            _ => {}
        }
    }

    /// Asks before the history is cleared.
    pub fn ask(&mut self, cx: &mut Context<Self>) {
        self.clearing = Clearing::Asked(loose_clips(&self.model, cx));
        cx.notify();
    }

    pub fn clear(&mut self, clips: u32, cx: &mut Context<Self>) {
        let cleared = self.model.update(cx, |model, cx| model.clear_history(cx));
        self.clearing = Clearing::Done(clips, cleared);
        cx.notify();
    }

    fn take_back(&mut self, cleared: DeletedClips, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| model.restore(cleared, cx));
        self.clearing = Clearing::No;
        cx.notify();
    }

    /// Every language calls itself by its own name, so that people find theirs in any other.
    fn render_languages(&self, chosen: &str) -> Select {
        let names = LANGUAGES.iter().map(|language| (language.code, language.name.into()));
        let options: Vec<_> = [("", t!("Like the system").into())].into_iter().chain(names).collect();
        let chosen = options.iter().map(|(code, _)| *code).find(|code| *code == chosen).unwrap_or_default();
        let model = self.model.clone();
        Select::new("language", t!("Language"), options, chosen, move |code, _, cx| {
            model.update(cx, |model, cx| {
                model.update_settings(|settings| settings.general.language = code.to_owned(), cx);
            });
        })
    }

    fn render_clearing(&self, cx: &mut Context<Self>) -> Setting {
        match &self.clearing {
            Clearing::No => {
                let counts = self.model.read(cx).counts();
                // Only when every clip may be a pinned one, it takes a look into the store.
                let empty = counts.ungrouped <= counts.pinned && loose_clips(&self.model, cx) == 0;
                Setting::new(t!("Clear history"))
                    .help(match self.model.read(cx).settings().devices.on {
                        true => t!("On all connected devices. Pinned clips and clips in folders stay."),
                        false => t!("Pinned clips and clips in folders stay."),
                    })
                    .control(
                        Button::new("clear", t!("Clear", in "a button"))
                            .tab()
                            .disabled(empty)
                            .on_click(cx.listener(|page, _, _, cx| page.ask(cx))),
                    )
            }
            &Clearing::Asked(clips) => Setting::new(t!("Clear {clips}?", clips = count(clips, "clip")))
                .help(t!("Pinned clips and clips in folders stay. You can undo this for ten minutes."))
                .control(
                    row()
                        .flex_none()
                        .gap(px(6.))
                        .child(Button::new("keep", t!("Cancel")).quiet().tab().on_click(cx.listener(
                            |page, _, _, cx| {
                                page.clearing = Clearing::No;
                                cx.notify();
                            },
                        )))
                        .child(
                            Button::new("clear", t!("Clear {clips}", clips = count(clips, "clip")))
                                .danger()
                                .tab()
                                .on_click(cx.listener(move |page, _, _, cx| page.clear(clips, cx))),
                        ),
                ),
            Clearing::Done(clips, cleared) => {
                let cleared = cleared.clone();
                Setting::new(t!("{clips} cleared", clips = count(*clips, "clip")))
                    .help(t!("You can undo this for ten minutes."))
                    .control(
                        Button::new("undo", t!("Undo"))
                            .tab()
                            .on_click(cx.listener(move |page, _, _, cx| page.take_back(cleared.clone(), cx))),
                    )
            }
        }
    }
}

impl Render for General {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let clearing = self.render_clearing(cx);
        let updates = updates::switches(&self.model, cx);
        let model = self.model.read(cx);
        let (settings, counts) = (model.settings(), model.counts());
        let folder = shell::clips_dir();
        let mut clips =
            t!("{clips} in {size}", clips = count(counts.all, "clip"), size = time::bytes(counts.bytes));
        if let Some(kept) = kept(counts.pinned, counts.all - counts.ungrouped) {
            clips = format!("{clips}, {kept}");
        }
        sections()
            .child(
                Section::new("")
                    .line(
                        Setting::new(t!("Language"))
                            .control(self.render_languages(&settings.general.language)),
                    )
                    .line(Setting::new(text(AT_LOGIN)).control(Switch::new(
                        "start",
                        text(AT_LOGIN),
                        settings.general.launch_at_login,
                        set(&self.model, |settings, on| settings.general.launch_at_login = on),
                    )))
                    .line(
                        Setting::new(t!("Clear the history when Copyard quits"))
                            .help(t!("Pinned clips and clips in folders stay."))
                            .control(Switch::new(
                                "clear-on-quit",
                                t!("Clear the history when Copyard quits"),
                                settings.history.clear_on_quit,
                                set(&self.model, |settings, on| settings.history.clear_on_quit = on),
                            )),
                    ),
            )
            .child(updates)
            .child(
                Section::new(t!("Storage"))
                    .line(Setting::new(clips).help(shown_path(&folder)).control(
                        Button::new("folder", t!("Show folder")).tab().on_click(move |_, _, cx| {
                            cx.open_with_system(&folder);
                        }),
                    ))
                    .line(clearing),
            )
    }
}

/// How many of the clips stay whatever happens.
fn kept(pinned: u32, filed: u32) -> Option<String> {
    match (pinned, filed) {
        (0, 0) => None,
        (pinned, 0) => Some(t!("{number} pinned", number = thousands(pinned))),
        (0, filed) => Some(t!("{number} in folders", number = thousands(filed))),
        (pinned, filed) => Some(t!(
            "{pinned} pinned, {filed} in folders",
            pinned = thousands(pinned),
            filed = thousands(filed)
        )),
    }
}

/// How many clips are neither pinned nor in a folder. Clearing the history takes only these.
fn loose_clips<V>(model: &Entity<Model>, cx: &mut Context<V>) -> u32 {
    let query = |scope| Query { scope, ..Query::default() };
    model.update(cx, |model, cx| {
        let ungrouped = model.page(&query(Scope::Ungrouped), 0, 1, cx).total;
        let pinned = model.page(&query(Scope::Pinned), 0, 100_000, cx).rows;
        let spared = pinned.iter().filter(|clip| clip.group.is_none()).count();
        ungrouped.saturating_sub(spared) as u32
    })
}

/// A path in the short form people know: with `%LOCALAPPDATA%` or `~` for the user's folder.
pub fn shown_path(path: &Path) -> String {
    let (variable, short) = if cfg!(windows) { ("LOCALAPPDATA", "%LOCALAPPDATA%") } else { ("HOME", "~") };
    let base = std::env::var_os(variable).map(PathBuf::from).filter(|base| !base.as_os_str().is_empty());
    match base.and_then(|base| path.strip_prefix(base).ok()) {
        Some(rest) => Path::new(short).join(rest).display().to_string(),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_kept_is_counted() {
        assert_eq!(kept(0, 0), None);
        assert_eq!(kept(2, 0).as_deref(), Some("2 pinned"));
        assert_eq!(kept(0, 1_200).as_deref(), Some("1,200 in folders"));
        assert_eq!(kept(2, 9).as_deref(), Some("2 pinned, 9 in folders"));
    }

    #[test]
    fn paths_are_shown_without_the_name_of_the_user() {
        let variable = if cfg!(windows) { "LOCALAPPDATA" } else { "HOME" };
        let Some(base) = std::env::var_os(variable).map(PathBuf::from) else { return };
        let shown = shown_path(&base.join("Copyard").join("clips"));
        assert!(shown.starts_with(['%', '~']) && shown.ends_with("clips"), "{shown}");
        assert_eq!(shown_path(Path::new("elsewhere")), "elsewhere");
    }
}
