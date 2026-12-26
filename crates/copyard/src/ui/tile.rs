//! Choices that are shown as pictures or colors.

use std::rc::Rc;

use gpui::{
    AnyElement, App, Div, ElementId, FontWeight, Hsla, InteractiveElement, IntoElement, ParentElement,
    RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
    px, transparent_black,
};

use super::{column, focus_ring, focus_stop, row};
use crate::theme::ActiveTheme;

type OnChoose = Rc<dyn Fn(&mut Window, &mut App)>;

/// Space around the drawing of a tile for the ring of the chosen one.
const RING: f32 = 4.;

/// How round the corners of a drawing are. A drawing has to do that itself, because only
/// straight edges are cut off.
pub const TILE_CORNER: f32 = 10.;

/// Tiles side by side. The drawings start and end where the other lines of a page do.
pub fn tiles(tiles: impl IntoIterator<Item = Tile>) -> Div {
    row().items_start().mx(px(-RING)).gap(px(14. - 2. * RING)).children(tiles)
}

/// One of a few choices that are easier to see than to read: a small drawing with its name
/// below.
#[derive(IntoElement)]
pub struct Tile {
    id: ElementId,
    label: SharedString,
    chosen: bool,
    height: f32,
    drawing: AnyElement,
    on_choose: OnChoose,
}

impl Tile {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        chosen: bool,
        drawing: impl IntoElement,
        on_choose: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Tile {
        Tile {
            id: id.into(),
            label: label.into(),
            chosen,
            height: 96.,
            drawing: drawing.into_any_element(),
            on_choose: Rc::new(on_choose),
        }
    }

    pub fn height(mut self, height: f32) -> Self {
        self.height = height;
        self
    }
}

impl RenderOnce for Tile {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let (chosen, on_choose) = (self.chosen, self.on_choose);
        let edge = if chosen { theme.accent_ink } else { transparent_black() };
        let tile = column()
            .id(self.id.clone())
            .role(Role::RadioButton)
            .aria_label(self.label.clone())
            .aria_selected(chosen);
        focus_stop(tile, &self.id, window, cx)
            .group("tile")
            .flex_1()
            .min_w_0()
            .gap(px(7.))
            .items_center()
            .cursor_pointer()
            .on_click(move |_, window, cx| on_choose(window, cx))
            .child(
                // The ring keeps a little distance to the drawing.
                div()
                    .w_full()
                    .p(px(RING - 2.))
                    .border_2()
                    .border_color(edge)
                    .rounded(px(TILE_CORNER + RING))
                    .when(!chosen, |frame| {
                        frame.group_hover("tile", |style| style.border_color(theme.line_strong))
                    })
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h(px(self.height))
                            .overflow_hidden()
                            .child(self.drawing)
                            .child(
                                div()
                                    .absolute()
                                    .inset_0()
                                    .rounded(px(TILE_CORNER))
                                    .border_1()
                                    .border_color(theme.line),
                            ),
                    ),
            )
            .child(
                row()
                    .px(px(8.))
                    .h(px(20.))
                    .rounded_full()
                    .text_size(px(12.5))
                    .text_color(if chosen { theme.ink } else { theme.ink2 })
                    .when(chosen, |name| name.font_weight(FontWeight::MEDIUM))
                    .child(self.label),
            )
            .rounded(px(TILE_CORNER + RING))
            .focus_visible(move |style| style.bg(theme.accent_wash))
    }
}

/// A colour to choose, with its name below.
#[derive(IntoElement)]
pub struct Swatch {
    id: ElementId,
    label: SharedString,
    color: Hsla,
    chosen: bool,
    on_choose: OnChoose,
}

impl Swatch {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        color: Hsla,
        chosen: bool,
        on_choose: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Swatch {
        Swatch { id: id.into(), label: label.into(), color, chosen, on_choose: Rc::new(on_choose) }
    }
}

impl RenderOnce for Swatch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let (chosen, color, on_choose) = (self.chosen, self.color, self.on_choose);
        let swatch = column()
            .id(self.id.clone())
            .role(Role::RadioButton)
            .aria_label(self.label.clone())
            .aria_selected(chosen)
            .group("swatch");
        focus_ring(swatch, &self.id, window, cx)
            .items_center()
            .gap(px(5.))
            .w(px(66.))
            .py(px(6.))
            .rounded(px(10.))
            .cursor_pointer()
            .on_click(move |_, window, cx| on_choose(window, cx))
            .child(
                row()
                    .justify_center()
                    .size(px(32.))
                    .rounded_full()
                    .border_2()
                    .border_color(if chosen { color } else { transparent_black() })
                    .when(!chosen, |ring| {
                        ring.group_hover("swatch", |style| style.border_color(theme.line_strong))
                    })
                    .child(div().size(px(22.)).rounded_full().bg(color)),
            )
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(if chosen { theme.ink } else { theme.ink2 })
                    .when(chosen, |name| name.font_weight(FontWeight::MEDIUM))
                    .child(self.label),
            )
    }
}
