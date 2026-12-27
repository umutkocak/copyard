//! The word list, which the user can add.

use std::path::{Path, PathBuf};

use copyard_core::{smart::VectorsError, t, time};
use gpui::{
    App, AsyncApp, ClickEvent, Entity, ParentElement, PathPromptOptions, Styled, Window,
    prelude::FluentBuilder, px,
};

use super::{
    arrival::{self, reason},
    page::{Section, Setting, Tone, tile},
};
use crate::{
    model::{
        Model,
        job::Job,
        words::{BYTES, Origin, Trouble},
    },
    theme::Theme,
    ui::{Button, Icon, is_second, row},
};

/// `neighbor` is a list that lies next to the program.
pub fn section(model: &Entity<Model>, neighbor: Option<&Path>, theme: &Theme, cx: &App) -> Section {
    Section::new(t!("What words mean"))
        .note(t!("With a small list of words, “car” also finds clips about a vehicle, and “vacation” those about a holiday."))
        .line(line(model, neighbor, theme, cx))
}

fn line(model: &Entity<Model>, neighbor: Option<&Path>, theme: &Theme, cx: &App) -> Setting {
    let words = model.read(cx).words();
    let size = time::bytes(BYTES);
    let lead = |icon: Icon, tone| tile(tone, theme).child(icon.size(px(18.)));
    let stop = {
        let model = model.clone();
        move |_: &mut Window, cx: &mut App| {
            model.update(cx, |model, cx| {
                if let Some(arrival) = &model.words().arrival {
                    arrival.stop();
                }
                cx.notify();
            });
        }
    };
    if let Some(line) = words
        .arrival
        .as_ref()
        .and_then(|job| arrival::line("words", t!("Getting the word list"), job, theme, stop))
    {
        return line;
    }
    let trouble = match &words.arrival {
        Some(Job::Failed(trouble)) => Some(explain(trouble)),
        _ => None,
    };
    let remove = |label: &'static str| {
        let model = model.clone();
        Button::new("words", label).tab().on_click(move |click, _, cx| {
            if !is_second(click) {
                model.update(cx, |model, cx| model.remove_words(cx));
            }
        })
    };
    match (words.list().is_some(), trouble) {
        (true, None) => Setting::new(t!("The word list is here"))
            .help(t!("{size}. It works without the internet.", size))
            .lead(lead(Icon::Check, Tone::Done))
            .control(remove(t!("Remove"))),
        (true, Some(trouble)) => Setting::new(t!("The word list could not be removed"))
            .help(trouble)
            .lead(lead(Icon::Warning, Tone::Problem))
            .control(remove(t!("Try again"))),
        (false, trouble) => {
            let failed = trouble.is_some();
            let (label, help) = match (trouble, neighbor) {
                (Some(trouble), _) => (t!("The word list could not be added"), trouble),
                (None, Some(_)) => {
                    (t!("Word list"), t!("{size}, and here already: it came with Copyard.", size))
                }
                (None, None) => (t!("Word list"), t!("{size} from github.com, only once.", size)),
            };
            let from = neighbor.map_or(Origin::Internet, |file| Origin::File(file.to_owned()));
            let verb = match (failed, neighbor) {
                (true, _) => t!("Try again"),
                (false, Some(_)) => t!("Add"),
                (false, None) => t!("Download"),
            };
            let add = add(model, from);
            Setting::new(label)
                .help(help)
                .lead(match failed {
                    true => lead(Icon::Warning, Tone::Problem),
                    false => lead(Icon::Library, Tone::Normal),
                })
                .control(
                    row()
                        .flex_none()
                        .gap(px(6.))
                        .when(neighbor.is_none() || failed, |buttons| buttons.child(choose_button(model)))
                        .child(Button::new("words", verb).when(!failed, Button::primary).tab().on_click(add)),
                )
        }
    }
}

fn add(model: &Entity<Model>, from: Origin) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let model = model.clone();
    move |click, _, cx| {
        if !is_second(click) {
            model.update(cx, |model, cx| model.add_words(from.clone(), cx));
        }
    }
}

/// Lets the user choose a list they have already, for computers without internet.
fn choose_button(model: &Entity<Model>) -> Button {
    let model = model.clone();
    Button::new("words-file", t!("Choose a file")).quiet().tab().on_click(move |_, _, cx| {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t!("Add").into()),
        });
        let model = model.clone();
        cx.spawn(async move |cx: &mut AsyncApp| {
            // Nothing comes back when the user changes their mind.
            let Ok(Ok(Some(paths))) = chosen.await else { return };
            let file: Option<PathBuf> = paths.into_iter().next();
            let Some(file) = file else { return };
            model.update(cx, |model, cx| model.add_words(Origin::File(file), cx));
        })
        .detach();
    })
}

fn explain(trouble: &Trouble) -> String {
    match trouble {
        Trouble::Download(error) => reason(error),
        Trouble::List(VectorsError::Format) => t!("This file is no word list of Copyard.").to_owned(),
        Trouble::List(VectorsError::Io(error)) => t!("The file could not be read: {error}", error),
        Trouble::Changed => t!("Something else is at its address.").to_owned(),
        Trouble::Io(error) => t!("The file could not be changed: {error}", error),
    }
}
