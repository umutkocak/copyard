//! Something on its way from the internet: how far it is, and why it did not arrive.

use std::sync::atomic::Ordering;

use copyard_core::{exchange::Progress, t, time};
use copyard_platform::download::Error;
use gpui::{App, ClickEvent, ElementId, SharedString, Window, prelude::*, px};

use super::page::{Setting, Tone, bar, tile};
use crate::{
    model::job::Job,
    theme::Theme,
    ui::{Button, Icon, is_second},
};

/// A line about it with a button that stops it, for as long as it is on its way.
pub fn line<R, E>(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    job: &Job<R, E>,
    theme: &Theme,
    on_stop: impl Fn(&mut Window, &mut App) + 'static,
) -> Option<Setting> {
    let Job::Running { progress, stop } = job else { return None };
    let label = label.into();
    let stopping = stop.load(Ordering::Relaxed);
    let stop = move |click: &ClickEvent, window: &mut Window, cx: &mut App| {
        if !is_second(click) {
            on_stop(window, cx);
        }
    };
    let line = Setting::new(label.clone())
        .help(how_far(*progress, stopping))
        .lead(tile(Tone::Normal, theme).child(Icon::Download.size(px(18.))))
        .control(Button::new(id, t!("Stop")).tab().disabled(stopping).on_click(stop))
        .below(Some(bar(label, *progress, theme)));
    Some(line)
}

/// "3.2 of 10 MB"
fn how_far(progress: Progress, stopping: bool) -> String {
    if stopping {
        return t!("Stopping").to_owned();
    }
    if progress.done == 0 {
        return t!("Asking github.com").to_owned();
    }
    let (done, total) = (time::bytes(progress.done), time::bytes(progress.total));
    match (done.split_once(' '), total.split_once(' ')) {
        (Some((number, unit)), Some((_, other))) if unit == other => {
            t!("{done} of {total}", done = number, total)
        }
        _ => t!("{done} of {total}", done, total),
    }
}

/// Why it did not arrive.
pub fn reason(error: &Error) -> String {
    match error {
        Error::NoCurl => t!("This system has no curl. Copyard needs that program for it.").to_owned(),
        Error::NoConnection(_) => t!("There is no connection to github.com.").to_owned(),
        Error::NotThere(_) => t!("It is not on github.com any more.").to_owned(),
        Error::TooLarge => t!("Something else is at its address.").to_owned(),
        Error::BrokeOff(_) => t!("The connection broke off.").to_owned(),
        Error::Stopped => t!("You stopped it.").to_owned(),
        Error::Io(error) => t!("It could not be saved: {error}", error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unit_is_said_once() {
        let how_far = |done, total| how_far(Progress { done, total }, false);
        assert_eq!(how_far(0, 10 << 20), "Asking github.com");
        assert_eq!(how_far(300 << 10, 10 << 20), "300 KB of 10 MB");
        assert_eq!(how_far(3 << 20, 10 << 20), "3 of 10 MB");
    }
}
