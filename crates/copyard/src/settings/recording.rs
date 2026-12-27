//! What is kept of everything that is copied, and for how long.

use copyard_core::{
    lang::text,
    mark,
    settings::{History, Settings},
    t, time,
};
use copyard_platform::{clipboard, ocr};
use gpui::{
    Context, Entity, InteractiveElement, IntoElement, ParentElement, Render, SharedString, Styled,
    Subscription, Window, div, prelude::FluentBuilder, px,
};

use super::{
    Content,
    page::{Section, Setting, help, sections, set},
};
use crate::{
    clip::{
        parts::app_icon,
        words::{count, file_name},
    },
    model::Model,
    theme::ActiveTheme,
    ui::{Button, Icon, IconButton, Segmented, Select, Switch, menu::Item, row},
};

pub struct Recording {
    model: Entity<Model>,
    /// A smaller limit that would remove clips, until the user agrees.
    asked: Option<(Limit, Loss)>,
    _changes: Subscription,
}

/// How much is kept. Zero stands for no limit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Limit {
    Clips(u32),
    Days(u32),
    Bytes(u64),
}

impl Limit {
    fn set(self, history: &mut History) {
        match self {
            Limit::Clips(clips) => history.max_clips = clips,
            Limit::Days(days) => history.max_days = days,
            Limit::Bytes(bytes) => history.max_bytes = bytes,
        }
    }

    fn is_set(self, history: &History) -> bool {
        let mut changed = history.clone();
        self.set(&mut changed);
        changed == *history
    }
}

/// What a smaller limit removes right away.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Loss {
    Clips(u32),
    /// The oldest ones. How many depends on their size.
    Oldest,
}

const MB: u64 = 1 << 20;
const GB: u64 = 1 << 30;
const CLIPS: [u32; 7] = [500, 1_000, 2_000, 5_000, 10_000, 50_000, 0];
const DAYS: [u32; 6] = [7, 30, 90, 180, 365, 0];
const SPACE: [u64; 6] = [500 * MB, GB, 2 * GB, 5 * GB, 10 * GB, 0];
/// Minutes until a password or key is erased.
const SECRETS: [u32; 5] = [60, 8 * 60, 24 * 60, 7 * 24 * 60, 0];
const TEXT: [u64; 4] = [MB, 4 * MB, 16 * MB, 64 * MB];
const PICTURE: [u64; 5] = [8 * MB, 16 * MB, 32 * MB, 64 * MB, 128 * MB];

const NO_LIMIT: &str = mark!("No limit");
/// Where macOS lets the user decide which apps may read the clipboard.
const ACCESS: &str =
    "x-apple.systempreferences:com.apple.settings.PrivacySecurity.extension?Privacy_Pasteboard";

/// `all`, with the value that is set now if it is not one of them. Zero stays last.
fn steps<T: Copy + Ord + Default>(all: &[T], now: T) -> Vec<T> {
    let mut steps = all.to_vec();
    if !steps.contains(&now) {
        let place = steps.iter().position(|step| *step > now || *step == T::default());
        steps.insert(place.unwrap_or(steps.len()), now);
    }
    steps
}

fn clips_name(clips: u32) -> SharedString {
    if clips == 0 { text(NO_LIMIT).into() } else { count(clips, "clip").into() }
}

fn days_name(days: u32) -> SharedString {
    match days {
        0 => text(NO_LIMIT).into(),
        7 => t!("1 week").into(),
        30 => t!("1 month").into(),
        90 => t!("3 months").into(),
        180 => t!("6 months").into(),
        365 => t!("1 year").into(),
        days => count(days, "day").into(),
    }
}

fn secrets_name(minutes: u32) -> SharedString {
    let after = match minutes {
        0 => return t!("Never").into(),
        minutes if minutes.is_multiple_of(24 * 60) => count(minutes / (24 * 60), "day"),
        minutes if minutes.is_multiple_of(60) => count(minutes / 60, "hour"),
        minutes => count(minutes, "minute"),
    };
    t!("After {time}", time = after).into()
}

fn bytes_name(bytes: u64) -> SharedString {
    if bytes == 0 { text(NO_LIMIT).into() } else { time::bytes(bytes).into() }
}

impl Content for Recording {
    fn new(model: Entity<Model>, _: &mut Window, cx: &mut Context<Self>) -> Recording {
        let changes = cx.observe(&model, |_, _, cx| cx.notify());
        Recording { model, asked: None, _changes: changes }
    }
}

impl Recording {
    /// Sets a limit, or asks first when it would remove clips. They are gone for good then.
    pub fn choose(&mut self, limit: Limit, cx: &mut Context<Self>) {
        let same = limit.is_set(&self.model.read(cx).settings().history);
        match self.loss(limit, cx).filter(|_| !same) {
            Some(loss) => self.asked = Some((limit, loss)),
            None => self.apply(limit, cx),
        }
        cx.notify();
    }

    fn loss(&self, limit: Limit, cx: &mut Context<Self>) -> Option<Loss> {
        // What the other limits take is no question, they stay as they are.
        let mut alone = History { max_clips: 0, max_days: 0, max_bytes: 0, ..History::default() };
        limit.set(&mut alone);
        let clips = self.model.update(cx, |model, cx| model.beyond_limits(&alone, cx));
        let loss = if matches!(limit, Limit::Bytes(_)) { Loss::Oldest } else { Loss::Clips(clips) };
        (clips > 0).then_some(loss)
    }

    fn apply(&mut self, limit: Limit, cx: &mut Context<Self>) {
        self.asked = None;
        self.model.update(cx, |model, cx| {
            model.update_settings(|settings| limit.set(&mut settings.history), cx);
        });
        cx.notify();
    }

    /// The question about a limit, below the setting it belongs to.
    fn question(&self, belongs: fn(&Limit) -> bool, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let theme = *cx.theme();
        let (limit, loss) = self.asked.filter(|(limit, _)| belongs(limit))?;
        let (question, agree) = match (limit, loss) {
            (_, Loss::Clips(clips)) => (
                t!("This removes {clips} for good.", clips = count(clips, "clip")),
                t!("Remove {clips}", clips = count(clips, "clip")),
            ),
            (Limit::Bytes(bytes), _) => (
                t!(
                    "This removes the oldest clips for good, until {size} are left.",
                    size = time::bytes(bytes)
                ),
                t!("Remove them").to_owned(),
            ),
            _ => return None,
        };
        Some(
            row()
                .pt(px(6.))
                .pb(px(4.))
                .gap(px(6.))
                .child(div().flex_1().min_w_0().text_size(px(12.)).text_color(theme.danger).child(question))
                .child(Button::new("keep", t!("Cancel")).quiet().tab().on_click(cx.listener(
                    |page, _, _, cx| {
                        page.asked = None;
                        cx.notify();
                    },
                )))
                .child(
                    Button::new("agree", agree)
                        .danger()
                        .tab()
                        .on_click(cx.listener(move |page, _, _, cx| page.apply(limit, cx))),
                ),
        )
    }

    fn render_apps(&self, window: &mut Window, cx: &mut Context<Self>) -> Section {
        let theme = *cx.theme();
        let ignored = self.model.read(cx).settings().capture.ignored_apps.clone();
        let lines = ignored.iter().map(|key| {
            let app = self.model.read(cx).app_by_key(key).cloned();
            let name = app.as_ref().map_or_else(|| file_name(key).to_owned(), |app| app.name.to_string());
            let (remove, label) = (key.clone(), t!("Record {app} again", app = &name));
            let icon = app_icon(app.map(|app| app.id), Icon::Apps, 20., false, &self.model, window, cx);
            Setting::new(name).lead(icon).control(
                IconButton::new(SharedString::from(key.clone()), Icon::DismissSmall, label)
                    .size(28.)
                    .quiet()
                    .tab()
                    .on_click(cx.listener(move |page, _, _, cx| {
                        page.model.update(cx, |model, cx| {
                            model.update_settings(
                                |settings| settings.capture.ignored_apps.retain(|key| *key != remove),
                                cx,
                            );
                        });
                    })),
            )
        });
        let lines: Vec<Setting> = lines.collect();
        let empty = lines.is_empty();
        let model = self.model.clone();
        let add = Select::menu(
            "add-app",
            t!("Add an app that is never recorded"),
            t!("Add an app"),
            move |menu, _, cx| {
                let ignored = model.read(cx).settings().capture.ignored_apps.clone();
                let apps: Vec<_> = model.read(cx).apps_by_count().into_iter().cloned().collect();
                let items =
                    apps.into_iter().filter(|app| !ignored.iter().any(|key| **key == *app.key)).map(|app| {
                        let icon = model.update(cx, |model, cx| model.icon(app.id, 40, cx));
                        let (model, key) = (model.clone(), app.key.to_string());
                        Item::new(app.name.to_string(), move |_, cx| {
                            let key = key.clone();
                            model.update(cx, |model, cx| {
                                model.update_settings(|settings| settings.capture.ignored_apps.push(key), cx);
                            });
                        })
                        .picture(icon)
                    });
                let items: Vec<Item> = items.collect();
                menu.filter(t!("Find an app")).items(items)
            },
        )
        .icon(Icon::AddSmall)
        .empty(true)
        .menu_width(240.);
        Section::new(t!("Apps that are never recorded")).lines(lines).line(
            row()
                .justify_between()
                .px(px(14.))
                .py(px(8.))
                .min_h(px(46.))
                .gap(px(16.))
                .child(help(
                    if empty { t!("A password manager or a banking app, for example.") } else { "" },
                    &theme,
                ))
                .child(add),
        )
    }

    fn render_limits(&self, cx: &mut Context<Self>) -> Section {
        let mut settings = self.model.read(cx).settings().clone();
        // The question below a limit is about the one that was just chosen, so that one is shown.
        if let Some((limit, _)) = self.asked {
            limit.set(&mut settings.history);
        }
        let (history, capture) = (&settings.history, &settings.capture);
        let page = cx.entity();
        let limit =
            move |limit: Limit, cx: &mut gpui::App| page.update(cx, |page, cx| page.choose(limit, cx));
        let (clips, days, bytes) = (limit.clone(), limit.clone(), limit);
        let names = |steps: Vec<u32>, name: fn(u32) -> SharedString| {
            steps.into_iter().map(move |step| (step, name(step)))
        };
        let sizes = |steps: Vec<u64>| steps.into_iter().map(|step| (step, bytes_name(step)));
        Section::new(t!("How much is kept"))
            .note(t!("Pinned clips and clips in folders do not count and always stay."))
            .line(
                Setting::new(t!("Number of clips"))
                    .control(Select::new(
                        "max-clips",
                        t!("Number of clips"),
                        names(steps(&CLIPS, history.max_clips), clips_name),
                        history.max_clips,
                        move |value, _, cx| clips(Limit::Clips(value), cx),
                    ))
                    .below(self.question(|limit| matches!(limit, Limit::Clips(_)), cx)),
            )
            .line(
                Setting::new(t!("Age"))
                    .help(t!("Counted from when a clip was last used."))
                    .control(Select::new(
                        "max-days",
                        t!("Age"),
                        names(steps(&DAYS, history.max_days), days_name),
                        history.max_days,
                        move |value, _, cx| days(Limit::Days(value), cx),
                    ))
                    .below(self.question(|limit| matches!(limit, Limit::Days(_)), cx)),
            )
            .line(
                Setting::new(t!("Space"))
                    .control(Select::new(
                        "max-bytes",
                        t!("Space"),
                        sizes(steps(&SPACE, history.max_bytes)),
                        history.max_bytes,
                        move |value, _, cx| bytes(Limit::Bytes(value), cx),
                    ))
                    .below(self.question(|limit| matches!(limit, Limit::Bytes(_)), cx)),
            )
            .line(Setting::new(t!("Largest text")).control(Select::new(
                "max-text",
                t!("Largest text"),
                sizes(steps(&TEXT, capture.max_text)),
                capture.max_text,
                set(&self.model, |settings, bytes| settings.capture.max_text = bytes),
            )))
            .line(Setting::new(t!("Largest picture")).control(Select::new(
                "max-picture",
                t!("Largest picture"),
                sizes(steps(&PICTURE, capture.max_image)),
                capture.max_image,
                set(&self.model, |settings, bytes| settings.capture.max_image = bytes),
            )))
    }
}

impl Render for Recording {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let capture = self.model.read(cx).settings().capture.clone();
        let model = &self.model;
        let switch = |id: &'static str, label: &'static str, on: bool, change: fn(&mut Settings, bool)| {
            Switch::new(id, label, on, set(model, change))
        };
        let recording = Section::new("")
            .line(
                Setting::new(t!("Keep what I copy"))
                    .when(capture.paused, |line| {
                        line.help(t!("Paused. Copyard keeps nothing until you turn this on."))
                    })
                    .control(switch("record", t!("Keep what I copy"), !capture.paused, |settings, on| {
                        settings.capture.paused = !on;
                    })),
            )
            .lines((!capture.paused && !clipboard::is_allowed()).then(|| {
                Setting::new(t!("macOS does not let Copyard see every copy"))
                    .help(t!("System Settings has it under Privacy & Security, Paste from Other Apps."))
                    .control(Button::new("allow", t!("Allow")).tab().on_click(|_, _, cx| cx.open_url(ACCESS)))
            }));
        let kinds = Section::new(t!("What is kept"))
            .line(Setting::new(t!("Text")).control(switch(
                "text",
                t!("Text"),
                capture.text,
                |settings, on| {
                    settings.capture.text = on;
                },
            )))
            .line(
                Setting::new(t!("Formatting"))
                    .help(t!("Fonts, colors and tables of a text, so it can be pasted the way it was."))
                    .control(
                        switch(
                            "formatting",
                            t!("Formatting"),
                            capture.formatting && capture.text,
                            |settings, on| settings.capture.formatting = on,
                        )
                        .disabled(!capture.text),
                    ),
            )
            .line(Setting::new(t!("Pictures")).control(switch(
                "pictures",
                t!("Pictures"),
                capture.images,
                |settings, on| settings.capture.images = on,
            )))
            .lines(ocr::is_available().then(|| {
                Setting::new(t!("Words in pictures"))
                    .help(t!(
                        "Search then finds a picture by what is written in it. This happens on your computer."
                    ))
                    .control(
                        switch(
                            "picture-words",
                            t!("Words in pictures"),
                            capture.image_text && capture.images,
                            |settings, on| settings.capture.image_text = on,
                        )
                        .disabled(!capture.images),
                    )
            }))
            .line(Setting::new(t!("Files")).control(switch(
                "files",
                t!("Files"),
                capture.files,
                |settings, on| settings.capture.files = on,
            )))
            .line(
                Setting::new(t!("The page it is from"))
                    .help(t!("Search then finds what you copied on a site. Sign-in data in the address is \
                         left out."))
                    .control(switch("pages", t!("The page it is from"), capture.pages, |settings, on| {
                        settings.capture.pages = on;
                    })),
            );
        let secret_minutes = self.model.read(cx).settings().history.max_secret_minutes;
        let erased = Setting::new(t!("Erase it"))
            .help(t!("Counted from when it was last used. Pinned ones and ones in folders stay."))
            .control(Select::new(
                "secret-minutes",
                t!("Erase text that looks like a password or a key"),
                steps(&SECRETS, secret_minutes).into_iter().map(|step| (step, secrets_name(step))),
                secret_minutes,
                set(model, |settings, minutes| settings.history.max_secret_minutes = minutes),
            ));
        let private = Section::new(t!("Private things"))
            .line(Setting::new(t!("Leave out what password managers mark as private")).control(switch(
                "private",
                t!("Leave out what password managers mark as private"),
                capture.respect_private,
                |settings, on| settings.capture.respect_private = on,
            )))
            .line(
                Setting::new(t!("Text that looks like a password or a key")).control(
                    Segmented::new(
                        "secrets",
                        t!("Text that looks like a password or a key"),
                        &[(false, t!("Hide it")), (true, t!("Do not keep it"))],
                        capture.skip_secrets,
                        set(model, |settings, skip| settings.capture.skip_secrets = skip),
                    )
                    .segment(104.),
                ),
            )
            .lines((!capture.skip_secrets).then_some(erased));
        let apps = self.render_apps(window, cx);
        let limits = self.render_limits(cx);
        sections().child(recording).child(kinds).child(private).child(apps).child(limits).id("recording")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_limit_from_elsewhere_joins_the_steps() {
        assert_eq!(steps(&CLIPS, 5_000), CLIPS);
        assert_eq!(steps(&CLIPS, 0), CLIPS);
        assert_eq!(steps(&DAYS, 14), [7, 14, 30, 90, 180, 365, 0]);
        assert_eq!(steps(&DAYS, 1_000), [7, 30, 90, 180, 365, 1_000, 0]);
        assert_eq!(steps(&TEXT, 100 * MB), [MB, 4 * MB, 16 * MB, 64 * MB, 100 * MB]);
    }

    #[test]
    fn a_limit_changes_only_its_own_setting() {
        let mut history = History::default();
        for limit in [Limit::Clips(12), Limit::Days(34), Limit::Bytes(56)] {
            assert!(!limit.is_set(&history), "{limit:?}");
            limit.set(&mut history);
            assert!(limit.is_set(&history), "{limit:?}");
        }
        assert_eq!((history.max_clips, history.max_days, history.max_bytes), (12, 34, 56));
    }

    #[test]
    fn steps_have_names() {
        assert_eq!(CLIPS.map(clips_name)[1..].last().unwrap(), "No limit");
        assert_eq!(clips_name(5_000), "5,000 clips");
        assert_eq!(days_name(365), "1 year");
        assert_eq!(days_name(14), "14 days");
        assert_eq!(
            [60, 24 * 60, 7 * 24 * 60, 90, 0].map(secrets_name),
            ["After 1 hour", "After 1 day", "After 7 days", "After 90 minutes", "Never"]
        );
        assert_eq!(SPACE.map(bytes_name), ["500 MB", "1 GB", "2 GB", "5 GB", "10 GB", "No limit"]);
    }
}
