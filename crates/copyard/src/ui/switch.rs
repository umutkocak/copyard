//! A switch for something that is on or off.

use std::rc::Rc;

use gpui::{
    AnimationExt, App, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, Role,
    SharedString, SpringAnimation, StatefulInteractiveElement, Styled, Toggled, Window, div,
    prelude::FluentBuilder, px, white,
};

use super::{SLIDE, focus_ring};
use crate::theme::ActiveTheme;

type OnChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Turns one thing on or off.
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    label: SharedString,
    on: bool,
    disabled: bool,
    on_change: OnChange,
}

impl Switch {
    /// `label` is for screen readers. The words next to the switch belong to the page.
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        on: bool,
        on_change: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Switch {
        Switch { id: id.into(), label: label.into(), on, disabled: false, on_change: Rc::new(on_change) }
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

const WIDTH: f32 = 36.;
const HEIGHT: f32 = 20.;
const KNOB: f32 = 14.;
const EDGE: f32 = (HEIGHT - KNOB) / 2.;

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let (on, on_change) = (self.on, self.on_change);
        let place = if on { WIDTH - KNOB - EDGE } else { EDGE };
        let knob =
            div().absolute().top(px(EDGE)).size(px(KNOB)).rounded_full().bg(white()).shadow_sm().with_spring(
                "knob",
                SpringAnimation::new(SLIDE).to(px(place)),
                |knob, left| knob.left(left),
            );
        // Dark enough to tell the track from the page and the knob from the track.
        let off = if theme.dark { 0.36 } else { 0.48 };
        let track = if on { theme.accent } else { theme.ink.opacity(off) };
        let toggled = if on { Toggled::True } else { Toggled::False };
        let control =
            div().id(self.id.clone()).role(Role::Switch).aria_label(self.label).aria_toggled(toggled);
        // The hit area is larger than what is drawn.
        focus_ring(control, &self.id, window, cx)
            .flex_none()
            .p(px(2.))
            .my(px(-4.))
            .mx(px(-4.))
            .rounded_full()
            .map(|control| match self.disabled {
                true => control.opacity(0.45),
                false => control
                    .cursor_pointer()
                    .group("switch")
                    .on_click(move |_, window, cx| on_change(!on, window, cx)),
            })
            .child(
                div()
                    .relative()
                    .w(px(WIDTH))
                    .h(px(HEIGHT))
                    .rounded_full()
                    .bg(track)
                    .when(!self.disabled, |track| {
                        track.group_hover("switch", move |style| {
                            style.bg(if on {
                                theme.accent.opacity(0.88)
                            } else {
                                theme.ink.opacity(off + 0.08)
                            })
                        })
                    })
                    .child(knob),
            )
    }
}
