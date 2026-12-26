//! Which version this is, and whether there is a newer one.

use copyard_core::time;
use gpui::{App, Entity, ParentElement, Styled, Window, prelude::FluentBuilder, px};

use super::{
    arrival::{self, reason},
    page::{Section, Setting, Tone, set, tile},
};
use crate::{
    clip::when,
    model::{
        Model,
        job::Job,
        updates::{PAGE, Release, THIS, Trouble, Updates},
    },
    theme::Theme,
    ui::{Button, Icon, Switch, is_second, row},
};

const DAILY: &str = "Look for a new version every day";

pub fn section(model: &Entity<Model>, theme: &Theme, cx: &App) -> Section {
    let shown = model.read(cx);
    let updates = shown.updates();
    let line = match &updates.newer {
        Some(release) => newer(model, release, updates, theme),
        None if updates.is_new && updates.question.is_none() => arrived(theme),
        None => newest(model, updates, theme),
    };
    Section::new("Updates").line(line).line(
        Setting::new(DAILY)
            .help("Copyard then asks github.com once a day, and says nothing about you.")
            .control(Switch::new(
                "daily",
                DAILY,
                shown.settings().general.check_for_updates,
                set(model, |settings, on| settings.general.check_for_updates = on),
            )),
    )
}

/// This version came a moment ago, with the button below.
fn arrived(theme: &Theme) -> Setting {
    Setting::new(format!("Copyard {THIS} is here"))
        .help("Your clips and settings are as they were.")
        .lead(tile(Tone::Done, theme).child(Icon::Check.size(px(18.))))
        .control(Button::new("update", "What is new").tab().on_click(|_, _, cx| cx.open_url(PAGE)))
}

/// Nothing newer is known.
fn newest(model: &Entity<Model>, updates: &Updates, theme: &Theme) -> Setting {
    let (label, help, tone) = match (&updates.question, updates.answered) {
        (Some(Job::Running { .. }), _) => (this(), Some("Asking github.com".to_owned()), Tone::Normal),
        (Some(Job::Failed(Trouble::NoneYet)), _) => {
            (this(), Some("No version is published on github.com yet.".to_owned()), Tone::Normal)
        }
        (Some(Job::Failed(trouble)), _) => (this(), Some(explain(trouble)), Tone::Problem),
        (_, Some(then)) => {
            let ago = when::ago(then, time::now());
            (format!("{THIS} is the newest version"), Some(format!("Looked {ago}.")), Tone::Done)
        }
        (_, None) => (this(), None, Tone::Normal),
    };
    let icon = match tone {
        Tone::Normal | Tone::News => Icon::Download,
        Tone::Done => Icon::Check,
        Tone::Problem => Icon::Warning,
    };
    let verb = if tone == Tone::Problem { "Try again" } else { "Check for updates" };
    let asked = model.clone();
    Setting::new(label)
        .map(|line| match help {
            Some(help) => line.help(help),
            None => line,
        })
        .lead(tile(tone, theme).child(icon.size(px(18.))))
        .control(Button::new("update", verb).tab().disabled(updates.is_asking()).on_click(
            move |click, _, cx| {
                if !is_second(click) {
                    asked.update(cx, |model, cx| model.look_for_update(cx));
                }
            },
        ))
}

fn newer(model: &Entity<Model>, release: &Release, updates: &Updates, theme: &Theme) -> Setting {
    let version = release.version;
    let stop = {
        let model = model.clone();
        move |_: &mut Window, cx: &mut App| {
            model.update(cx, |model, cx| {
                if let Some(arrival) = &model.updates().arrival {
                    arrival.stop();
                }
                cx.notify();
            });
        }
    };
    let arriving = updates.arrival.as_ref();
    let label = format!("Getting Copyard {version}");
    if let Some(line) = arriving.and_then(|job| arrival::line("update", label, job, theme, stop)) {
        return line;
    }
    let page = release.page();
    let open = |id: &'static str, label: &'static str| {
        let page = page.clone();
        Button::new(id, label).tab().on_click(move |_, _, cx| cx.open_url(&page))
    };
    let (label, help, tone) = match arriving {
        Some(Job::Failed(trouble)) => {
            (format!("Copyard {version} could not be installed"), explain(trouble), Tone::Problem)
        }
        Some(Job::Done(())) => (
            format!("Copyard {version} is here"),
            "Copyard closes now and is back in a moment.".into(),
            Tone::Done,
        ),
        _ => (format!("Copyard {version} is out"), format!("You have {THIS}."), Tone::News),
    };
    let failed = tone == Tone::Problem;
    let icon = if failed { Icon::Warning } else { Icon::Download };
    let buttons = row().flex_none().gap(px(6.));
    let buttons = match release.installs_itself() {
        true => {
            let model = model.clone();
            let install = Button::new("update", if failed { "Try again" } else { "Update now" });
            buttons.child(open("news", if failed { "Download" } else { "What is new" }).quiet()).child(
                install.primary().tab().on_click(move |click, _, cx| {
                    if !is_second(click) {
                        model.update(cx, |model, cx| model.install_update(cx));
                    }
                }),
            )
        }
        // The page also says what is new.
        false => buttons.child(open("update", "Download").primary()),
    };
    Setting::new(label)
        .help(help)
        .lead(tile(tone, theme).child(icon.size(px(18.))))
        .when(!matches!(arriving, Some(Job::Done(()))), |line| line.control(buttons))
}

fn this() -> String {
    format!("You have version {THIS}")
}

fn explain(trouble: &Trouble) -> String {
    match trouble {
        Trouble::Download(error) => reason(error),
        Trouble::NoneYet => "No version is published on github.com yet.".to_owned(),
        Trouble::TooOften => {
            "github.com wants to be asked less often. It will answer again in an hour.".to_owned()
        }
        Trouble::Answer(_) => "github.com gave an answer that Copyard does not understand.".to_owned(),
        Trouble::Setup(error) => format!("The installer did not start: {error}"),
        Trouble::Io(error) => format!("It could not be saved: {error}"),
    }
}
