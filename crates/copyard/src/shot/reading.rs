//! What is seen while the words in the selection are read, and when there are none.

use std::time::Instant;

use copyard_core::t;
use gpui::{
    AnyElement, Bounds, Context, Hsla, IntoElement, ParentElement, Pixels, Styled, Task, Window, canvas,
    fill, linear_color_stop, linear_gradient, point, prelude::FluentBuilder, px, size,
};

use super::{bar::label, paint::on_window, view::Overlay};
use crate::{theme::Theme, ui::row};

/// How long the light needs from the top to the bottom, in seconds, and how high it is.
const SWEEP: f32 = 0.9;
const LIGHT: f32 = 90.;

/// The words of the selection are on their way.
pub struct Reading {
    since: Instant,
    _task: Task<()>,
}

impl Reading {
    pub fn new(task: Task<()>) -> Reading {
        Reading { since: Instant::now(), _task: task }
    }
}

impl Overlay {
    /// Either the light that runs over the selection, or a sentence in the middle of it.
    pub(super) fn note(
        &self,
        theme: Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let area = self.stage.selection().unwrap_or(self.stage.screen);
        let text = match &self.reading {
            Some(_) => t!("Reading words").into(),
            None => self.message.clone()?,
        };
        let light = self.reading.as_ref().filter(|_| !cx.reduce_motion()).map(|reading| {
            window.request_animation_frame();
            let part = (reading.since.elapsed().as_secs_f32() / SWEEP).fract();
            canvas(|_, _, _| (), move |bounds, _, window, _| shine(bounds, part, theme.accent, window))
                .absolute()
                .size_full()
        });
        let bounds = on_window(area, self.stage.scale);
        Some(
            row()
                .absolute()
                .left(bounds.origin.x)
                .top(bounds.origin.y)
                .w(bounds.size.width)
                .h(bounds.size.height)
                .overflow_hidden()
                .justify_center()
                .when_some(light, |note, light| note.child(light))
                .child(label(theme).h(px(32.)).px(px(14.)).text_size(px(13.)).child(text))
                .into_any_element(),
        )
    }
}

/// A bright line with a tail of light behind it.
fn shine(area: Bounds<Pixels>, part: f32, color: Hsla, window: &mut Window) {
    let height = area.size.height;
    let front = area.origin.y + (height + px(LIGHT)) * part;
    let tail = Bounds::new(point(area.origin.x, front - px(LIGHT)), size(area.size.width, px(LIGHT)));
    let light = linear_gradient(
        180.,
        linear_color_stop(color.opacity(0.), 0.),
        linear_color_stop(color.opacity(0.35), 1.),
    );
    window.paint_quad(fill(tail, light));
    let line = Bounds::new(point(area.origin.x, front - px(1.5)), size(area.size.width, px(1.5)));
    window.paint_quad(fill(line, color.opacity(0.9)));
}
