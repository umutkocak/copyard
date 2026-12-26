//! A choice between a few short words that stand next to each other.

use std::rc::Rc;

use gpui::{
    AnimationExt, App, ElementId, FontWeight, InteractiveElement, IntoElement, KeyDownEvent, ParentElement,
    RenderOnce, Role, SharedString, SpringAnimation, StatefulInteractiveElement, Styled, Window, div,
    prelude::FluentBuilder, px,
};

use super::{SLIDE, focus_ring, row};
use crate::theme::ActiveTheme;

type OnChoose = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A choice between two or three short things that are all in view.
#[derive(IntoElement)]
pub struct Segmented {
    id: ElementId,
    label: SharedString,
    options: Vec<SharedString>,
    chosen: Option<usize>,
    width: f32,
    on_choose: OnChoose,
}

impl Segmented {
    /// `label` is for screen readers.
    pub fn new<T: Copy + PartialEq + 'static>(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        options: &[(T, &'static str)],
        value: T,
        on_change: impl Fn(T, &mut Window, &mut App) + 'static,
    ) -> Segmented {
        let values: Vec<T> = options.iter().map(|(value, _)| *value).collect();
        Segmented {
            id: id.into(),
            label: label.into(),
            options: options.iter().map(|(_, name)| (*name).into()).collect(),
            chosen: values.iter().position(|other| *other == value),
            width: 84.,
            on_choose: Rc::new(move |index, window, cx| on_change(values[index], window, cx)),
        }
    }

    /// The width of one segment.
    pub fn segment(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

const PADDING: f32 = 2.;

impl RenderOnce for Segmented {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let (width, chosen, count) = (self.width, self.chosen, self.options.len());
        let chip = chosen.map(|index| {
            let left = PADDING + width * index as f32;
            div()
                .absolute()
                .top(px(PADDING))
                .bottom(px(PADDING))
                .w(px(width))
                .rounded(px(7.))
                .bg(theme.chip)
                .shadow_sm()
                .with_spring("chip", SpringAnimation::new(SLIDE).to(px(left)), |chip, left| chip.left(left))
        });
        let segments = self.options.into_iter().enumerate().map(|(index, name)| {
            let active = chosen == Some(index);
            let on_choose = self.on_choose.clone();
            row()
                .id(index)
                .role(Role::RadioButton)
                .aria_label(name.clone())
                .aria_selected(active)
                .relative()
                .justify_center()
                .w(px(width))
                .h_full()
                .cursor_pointer()
                .text_color(if active { theme.ink } else { theme.ink2 })
                .when(active, |segment| segment.font_weight(FontWeight::MEDIUM))
                .when(!active, |segment| segment.hover(|style| style.text_color(theme.ink)))
                .on_click(move |_, window, cx| on_choose(index, window, cx))
                .child(name)
        });
        let on_choose = self.on_choose.clone();
        let track = row().id(self.id.clone()).role(Role::RadioGroup).aria_label(self.label);
        // The ring sits in the border, so the track is as high as the other controls with it.
        focus_ring(track, &self.id, window, cx)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let step = match event.keystroke.key.as_str() {
                    "left" | "up" => -1,
                    "right" | "down" => 1,
                    _ => return,
                };
                let next = chosen.map_or(0, |index| index as isize + step);
                if (0..count as isize).contains(&next) {
                    on_choose(next as usize, window, cx);
                }
                cx.stop_propagation();
            })
            .relative()
            .flex_none()
            .m(px(-2.))
            .rounded(px(11.))
            .child(
                row()
                    .relative()
                    .h(px(30.))
                    .p(px(PADDING))
                    .rounded(px(9.))
                    .bg(theme.field)
                    .text_size(px(12.5))
                    .children(chip)
                    .children(segments),
            )
    }
}
