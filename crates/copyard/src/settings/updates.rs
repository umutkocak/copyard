//! Which version this is, and whether there is a newer one.

use copyard_core::{lang::text, mark, t, time};
use copyard_platform::setup;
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

const DAILY: &str = mark!("Look for a new version every day");
const BY_ITSELF: &str = mark!("Install new versions automatically");

pub fn section(model: &Entity<Model>, theme: &Theme, cx: &App) -> Section {
    let shown = model.read(cx);
    let updates = shown.updates();
    let line = match &updates.newer {
        Some(release) => newer(model, release, updates, theme),
        None if updates.is_new && updates.question.is_none() => arrived(theme),
        None => newest(model, updates, theme),
    };
    Section::new(t!("Updates")).line(line)
}

/// What Copyard does about new versions without being asked. On the page where people look for it.
pub fn switches(model: &Entity<Model>, cx: &App) -> Section {
    let general = &model.read(cx).settings().general;
    let installs = setup::is_installed();
    Section::new(t!("Updates"))
        .line(
            Setting::new(text(DAILY))
                .help(t!("Copyard then asks github.com once a day, and says nothing about you."))
                .control(
                    Switch::new(
                        "daily",
                        text(DAILY),
                        general.check_for_updates || general.install_updates,
                        set(model, |settings, on| settings.general.check_for_updates = on),
                    )
                    // Whoever wants the new versions has to look for them.
                    .disabled(general.install_updates && installs),
                ),
        )
        .lines(installs.then(|| {
            Setting::new(text(BY_ITSELF))
                .help(t!("While you do not use Copyard. It is back a moment later, with everything in it."))
                .control(Switch::new(
                    "by-itself",
                    text(BY_ITSELF),
                    general.install_updates,
                    set(model, |settings, on| settings.general.install_updates = on),
                ))
        }))
}

/// This version came a moment ago, with the button below.
fn arrived(theme: &Theme) -> Setting {
    Setting::new(t!("Copyard {version} is here", version = THIS))
        .help(t!("Your clips and settings are as they were."))
        .lead(tile(Tone::Done, theme).child(Icon::Check.size(px(18.))))
        .control(Button::new("update", t!("What is new")).tab().on_click(|_, _, cx| cx.open_url(PAGE)))
}

/// Nothing newer is known.
fn newest(model: &Entity<Model>, updates: &Updates, theme: &Theme) -> Setting {
    let (label, help, tone) = match (&updates.question, updates.answered) {
        (Some(Job::Running { .. }), _) => (this(), Some(t!("Asking github.com").to_owned()), Tone::Normal),
        (Some(Job::Failed(Trouble::NoneYet)), _) => {
            (this(), Some(t!("No version is published on github.com yet.").to_owned()), Tone::Normal)
        }
        (Some(Job::Failed(trouble)), _) => (this(), Some(explain(trouble)), Tone::Problem),
        (_, Some(then)) => {
            let ago = when::ago(then, time::now());
            (
                t!("{version} is the newest version", version = THIS),
                Some(t!("Looked {ago}.", ago)),
                Tone::Done,
            )
        }
        (_, None) => (this(), None, Tone::Normal),
    };
    let icon = match tone {
        Tone::Normal | Tone::News => Icon::Download,
        Tone::Done => Icon::Check,
        Tone::Problem => Icon::Warning,
    };
    let verb = if tone == Tone::Problem { t!("Try again") } else { t!("Check for updates") };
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
    let label = t!("Getting Copyard {version}", version);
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
            (t!("Copyard {version} could not be installed", version), explain(trouble), Tone::Problem)
        }
        Some(Job::Done(())) => (
            t!("Copyard {version} is here", version),
            t!("Copyard closes now and is back in a moment.").into(),
            Tone::Done,
        ),
        _ => (t!("Copyard {version} is out", version), t!("You have {version}.", version = THIS), Tone::News),
    };
    let failed = tone == Tone::Problem;
    let icon = if failed { Icon::Warning } else { Icon::Download };
    let buttons = row().flex_none().gap(px(6.));
    let buttons = match release.installs_itself() {
        true => {
            let model = model.clone();
            let install = Button::new("update", if failed { t!("Try again") } else { t!("Update now") });
            buttons
                .child(open("news", if failed { t!("Download") } else { t!("What is new") }).quiet())
                .child(install.primary().tab().on_click(move |click, _, cx| {
                    if !is_second(click) {
                        model.update(cx, |model, cx| model.install_update(cx));
                    }
                }))
        }
        // The page also says what is new.
        false => buttons.child(open("update", t!("Download")).primary()),
    };
    Setting::new(label)
        .help(help)
        .lead(tile(tone, theme).child(icon.size(px(18.))))
        .when(!matches!(arriving, Some(Job::Done(()))), |line| line.control(buttons))
}

fn this() -> String {
    t!("You have version {version}", version = THIS)
}

fn explain(trouble: &Trouble) -> String {
    match trouble {
        Trouble::Download(error) => reason(error),
        Trouble::NoneYet => t!("No version is published on github.com yet.").to_owned(),
        Trouble::TooOften => {
            t!("github.com wants to be asked less often. It will answer again in an hour.").to_owned()
        }
        Trouble::Answer(_) => t!("github.com gave an answer that Copyard does not understand.").to_owned(),
        Trouble::Setup(error) => t!("The installer did not start: {error}", error),
        Trouble::Io(error) => t!("It could not be saved: {error}", error),
    }
}
