//! Starting with the computer, and what is stored.

use std::path::{Path, PathBuf};

use copyard_core::{Query, Scope, time};
use gpui::{Context, Entity, IntoElement, ParentElement, Render, Styled, Subscription, Window, px};

use super::{
    Content,
    page::{Section, Setting, sections, set},
};
use crate::{
    clip::words::{count, thousands},
    model::{Change, DeletedClips, Model},
    shell,
    ui::{Button, Switch, row},
};

const AT_LOGIN: &str = if cfg!(windows) {
    "Start with Windows"
} else if cfg!(target_os = "macos") {
    "Open at login"
} else {
    "Start when I log in"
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

    fn render_clearing(&self, cx: &mut Context<Self>) -> Setting {
        const WHAT_STAYS: &str = "Pinned clips and clips in folders stay.";
        match &self.clearing {
            Clearing::No => {
                let counts = self.model.read(cx).counts();
                // Only when every clip may be a pinned one, it takes a look into the store.
                let empty = counts.ungrouped <= counts.pinned && loose_clips(&self.model, cx) == 0;
                Setting::new("Clear history").help(WHAT_STAYS).control(
                    Button::new("clear", "Clear")
                        .tab()
                        .disabled(empty)
                        .on_click(cx.listener(|page, _, _, cx| page.ask(cx))),
                )
            }
            &Clearing::Asked(clips) => Setting::new(format!("Clear {}?", count(clips, "clip")))
                .help(format!("{WHAT_STAYS} You can undo this for ten minutes."))
                .control(
                    row()
                        .flex_none()
                        .gap(px(6.))
                        .child(Button::new("keep", "Cancel").quiet().tab().on_click(cx.listener(
                            |page, _, _, cx| {
                                page.clearing = Clearing::No;
                                cx.notify();
                            },
                        )))
                        .child(
                            Button::new("clear", format!("Clear {}", count(clips, "clip")))
                                .danger()
                                .tab()
                                .on_click(cx.listener(move |page, _, _, cx| page.clear(clips, cx))),
                        ),
                ),
            Clearing::Done(clips, cleared) => {
                let cleared = cleared.clone();
                Setting::new(format!("{} cleared", count(*clips, "clip")))
                    .help("You can undo this for ten minutes.")
                    .control(
                        Button::new("undo", "Undo")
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
        let model = self.model.read(cx);
        let (settings, counts) = (model.settings(), model.counts());
        let folder = shell::clips_dir();
        let mut clips = format!("{} in {}", count(counts.all, "clip"), time::bytes(counts.bytes));
        if let Some(kept) = kept(counts.pinned, counts.all - counts.ungrouped) {
            clips = format!("{clips}, {kept}");
        }
        sections()
            .child(
                Section::new("")
                    .line(Setting::new(AT_LOGIN).control(Switch::new(
                        "start",
                        AT_LOGIN,
                        settings.general.launch_at_login,
                        set(&self.model, |settings, on| settings.general.launch_at_login = on),
                    )))
                    .line(
                        Setting::new("Clear the history when Copyard quits")
                            .help("Pinned clips and clips in folders stay.")
                            .control(Switch::new(
                                "clear-on-quit",
                                "Clear the history when Copyard quits",
                                settings.history.clear_on_quit,
                                set(&self.model, |settings, on| settings.history.clear_on_quit = on),
                            )),
                    ),
            )
            .child(
                Section::new("Storage")
                    .line(Setting::new(clips).help(shown_path(&folder)).control(
                        Button::new("folder", "Show folder").tab().on_click(move |_, _, cx| {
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
        (pinned, 0) => Some(format!("{} pinned", thousands(pinned))),
        (0, filed) => Some(format!("{} in folders", thousands(filed))),
        (pinned, filed) => Some(format!("{} pinned, {} in folders", thousands(pinned), thousands(filed))),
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
