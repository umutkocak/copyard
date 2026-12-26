use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyView, App, AppContext, Context, EmptyView, FontWeight, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, Styled, Window, div, prelude::FluentBuilder, px,
};

use super::{FONT, column, cut::reaches_out, key_caps, keys::key_cap, row};
use crate::theme::ActiveTheme;

/// A short label that appears when the pointer rests on something.
pub struct Tooltip {
    text: SharedString,
    keys: Vec<SharedString>,
    /// What the label does not say, on lines of its own. Often empty.
    about: SharedString,
}

impl Tooltip {
    /// Builds what GPUI's `tooltip` wants. `keys` is a binding like `ctrl-p`, or empty.
    pub fn build(
        text: impl Into<SharedString>,
        keys: impl Into<SharedString>,
    ) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
        Tooltip::build_while(text, keys, "", Rc::new(Cell::new(true)))
    }

    /// The same with an explanation, and only while it is `wanted`. A label that has begun to wait
    /// for its time comes even when a menu lies over its element by then.
    pub fn build_while(
        text: impl Into<SharedString>,
        keys: impl Into<SharedString>,
        about: impl Into<SharedString>,
        wanted: Rc<Cell<bool>>,
    ) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
        let (text, keys, about) = (text.into(), keys.into(), about.into());
        move |_, cx| {
            if !wanted.get() {
                return cx.new(|_| EmptyView).into();
            }
            let keys = if keys.is_empty() { Vec::new() } else { key_caps(&keys) };
            cx.new(|_| Tooltip { text: text.clone(), keys, about: about.clone() }).into()
        }
    }
}

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let has_more = !self.about.is_empty();
        let label =
            row().gap(px(8.)).h(px(25.)).child(self.text.clone()).when(!self.keys.is_empty(), |label| {
                label.child(row().gap(px(2.)).children(self.keys.iter().map(|key| key_cap(key.clone(), cx))))
            });
        // The outer element keeps the label away from the pointer.
        div().pt(px(10.)).pl(px(2.)).font_family(FONT).child(
            column()
                .debug_selector(|| "tooltip".to_owned())
                .px(px(9.))
                .rounded(px(8.))
                .bg(theme.popover)
                .border_1()
                .border_color(theme.line)
                .shadow_md()
                .text_size(px(12.))
                .text_color(theme.ink)
                .child(reaches_out(px(8.)))
                .child(label.when(has_more, |label| label.mt(px(2.)).font_weight(FontWeight::MEDIUM)))
                .when(has_more, |tip| {
                    let about = div().max_w(px(220.)).line_height(px(16.)).text_color(theme.ink2);
                    tip.pb(px(7.)).child(about.child(self.about.clone()))
                }),
        )
    }
}
