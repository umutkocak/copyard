//! The word list, which the user can add.

use std::path::{Path, PathBuf};

use copyard_core::{smart::VectorsError, time};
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
    Section::new("What words mean")
        .note("With a small list of words, “car” also finds clips about a vehicle, and “vacation” those about a holiday.")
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
        .and_then(|job| arrival::line("words", "Getting the word list", job, theme, stop))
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
        (true, None) => Setting::new("The word list is here")
            .help(format!("{size}. It works without the internet."))
            .lead(lead(Icon::Check, Tone::Done))
            .control(remove("Remove")),
        (true, Some(trouble)) => Setting::new("The word list could not be removed")
            .help(trouble)
            .lead(lead(Icon::Warning, Tone::Problem))
            .control(remove("Try again")),
        (false, trouble) => {
            let failed = trouble.is_some();
            let (label, help) = match (trouble, neighbor) {
                (Some(trouble), _) => ("The word list could not be added", trouble),
                (None, Some(_)) => ("Word list", format!("{size}, and here already: it came with Copyard.")),
                (None, None) => ("Word list", format!("{size} from github.com, only once.")),
            };
            let from = neighbor.map_or(Origin::Internet, |file| Origin::File(file.to_owned()));
            let verb = match (failed, neighbor) {
                (true, _) => "Try again",
                (false, Some(_)) => "Add",
                (false, None) => "Download",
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
    Button::new("words-file", "Choose a file").quiet().tab().on_click(move |_, _, cx| {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Add".into()),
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
        Trouble::List(VectorsError::Format) => "This file is no word list of Copyard.".to_owned(),
        Trouble::List(VectorsError::Io(error)) => format!("The file could not be read: {error}"),
        Trouble::Changed => "Something else is at its address.".to_owned(),
        Trouble::Io(error) => format!("The file could not be changed: {error}"),
    }
}
