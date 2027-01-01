use copyard_core::{ClipRow, Kind, settings::Density, time};
use gpui::{
    AnyElement, App, Div, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement, RenderOnce,
    SharedString, Styled, Window, div, prelude::FluentBuilder, px, white,
};

use super::{
    Item, kind_icon,
    parts::{
        Tones, app_icon, check_mark, folder_dot, marks, number_cap, styled, swatch, thumbnail, thumbnail_size,
    },
    when,
};
use crate::{
    model::Model,
    theme::{ActiveTheme, Theme},
    ui::{Icon, MONO, column, row},
};

/// The name of the hover group around a card.
const HOVER_GROUP: &str = "card";

/// One clip with a few lines of its content. The list around it handles clicks.
#[derive(IntoElement)]
pub struct Card {
    item: Item,
    model: Entity<Model>,
    roomy: bool,
    dated: bool,
    selected: bool,
    marked: bool,
    number: Option<usize>,
    pinned_for: Option<f32>,
    suggestion: Option<AnyElement>,
    /// Shown instead of the time while the pointer is on the card.
    actions: Option<AnyElement>,
}

impl Card {
    pub fn new(item: Item, model: Entity<Model>) -> Card {
        Card {
            item,
            model,
            roomy: false,
            dated: false,
            selected: false,
            marked: false,
            number: None,
            pinned_for: None,
            suggestion: None,
            actions: None,
        }
    }

    pub fn density(mut self, density: Density) -> Self {
        self.roomy = density == Density::Roomy;
        self
    }

    /// Shows the day of an older clip, because no name of a day stands above it.
    pub fn dated(mut self, dated: bool) -> Self {
        self.dated = dated;
        self
    }

    /// The clip the keyboard acts on.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// One of several clips chosen together.
    pub fn marked(mut self, marked: bool) -> Self {
        self.marked = marked;
        self
    }

    /// The digit that pastes this clip.
    pub fn number(mut self, number: Option<usize>) -> Self {
        self.number = number;
        self
    }

    /// Seconds since it was pinned, while the pin still moves.
    pub fn pinned_for(mut self, pinned_for: Option<f32>) -> Self {
        self.pinned_for = pinned_for;
        self
    }

    pub fn suggestion(mut self, suggestion: Option<AnyElement>) -> Self {
        self.suggestion = suggestion;
        self
    }

    pub fn actions(mut self, actions: impl IntoElement) -> Self {
        self.actions = Some(actions.into_any_element());
        self
    }
}

impl RenderOnce for Card {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let tones = Tones::new(&theme, self.selected);
        let suggestion = self.suggestion.take();
        let actions = self.actions.take();
        let clip = &self.item.row;
        let icon = app_icon(clip.app, kind_icon(clip.kind), 30., self.selected, &self.model, window, cx);
        let background = match (self.selected, self.marked) {
            (true, _) => theme.accent,
            (false, true) => theme.accent_wash,
            _ => theme.card,
        };
        row()
            .group(HOVER_GROUP)
            .relative()
            .w_full()
            .gap(px(12.))
            .py(px(if self.roomy { 12. } else { 9. }))
            .pl(px(12.))
            .pr(px(13.))
            .rounded(px(13.))
            .bg(background)
            .when(!self.selected && !self.marked, |card| card.hover(|style| style.bg(theme.card_hover)))
            .child(icon.when(self.marked, |icon| icon.child(check_mark(&theme))))
            .child(
                column()
                    .flex_1()
                    .min_w_0()
                    .when(!self.item.head.text.is_empty(), |text| text.child(self.head(&tones, &theme)))
                    .children(self.body(&tones, &theme))
                    .when(clip.kind == Kind::Image, |text| {
                        let size = thumbnail_size(clip.image, if self.roomy { 168. } else { 88. });
                        text.child(thumbnail(clip.id, size, 9., &self.model, cx).my(px(1.)))
                    })
                    .child(self.meta(suggestion, &tones, &theme, cx)),
            )
            .child(self.corner(&tones, &theme))
            .when_some(actions, |card, actions| {
                card.child(
                    row()
                        .absolute()
                        .top(px(6.))
                        .right(px(6.))
                        .rounded(px(9.))
                        .p(px(2.))
                        .bg(theme.popover)
                        .shadow_sm()
                        .invisible()
                        .group_hover(HOVER_GROUP, |style| style.visible())
                        .child(actions),
                )
            })
    }
}

impl Card {
    fn head(&self, tones: &Tones, theme: &Theme) -> Div {
        let item = &self.item;
        let code = item.row.kind == Kind::Code && item.row.title.is_none();
        // A lone paragraph may use a second line for its headline.
        let lines = match (item.body.is_empty(), self.roomy) {
            (true, true) => 5,
            (true, false) if item.row.kind == Kind::Text => 2,
            _ => 1,
        };
        row()
            .min_w_0()
            .gap(px(7.))
            .children(item.swatch.map(|color| swatch(color, 15., self.selected, theme)))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .text_size(px(if code { 11.5 } else { 13. }))
                    .line_height(px(18.))
                    .text_color(tones.head)
                    .map(|head| match code {
                        true => head.font_family(MONO),
                        false => head.font_weight(FontWeight::MEDIUM),
                    })
                    .map(|head| match lines {
                        1 => head.truncate(),
                        _ => head.line_clamp(lines).text_ellipsis(),
                    })
                    .child(styled(&item.head, self.selected, theme)),
            )
    }

    fn body(&self, tones: &Tones, theme: &Theme) -> Option<Div> {
        let item = &self.item;
        let code = item.row.kind == Kind::Code;
        let lines = match (code, self.roomy) {
            (true, false) | (false, false) => 2,
            (true, true) => 6,
            (false, true) => 4,
        };
        let pieces = item.body.iter().take(if code { lines } else { 1 }).map(|piece| {
            let text = styled(piece, self.selected, theme);
            match code {
                true => div().overflow_hidden().whitespace_nowrap().child(text),
                false => div().line_clamp(lines).text_ellipsis().child(text),
            }
        });
        (!item.body.is_empty()).then(|| {
            div()
                .min_w_0()
                .text_size(px(if code { 11.5 } else { 12. }))
                .line_height(px(17.))
                .text_color(tones.body)
                .when(code, |body| body.font_family(MONO))
                .children(pieces)
        })
    }

    /// The last line: facts, the folder, and what is special about the clip.
    fn meta(&self, suggestion: Option<AnyElement>, tones: &Tones, theme: &Theme, cx: &App) -> Div {
        let ClipRow { group, pinned, has_note, .. } = self.item.row;
        let folder = group.and_then(|group| self.model.read(cx).group(group)).map(|group| {
            let color = if self.selected { white() } else { theme.group(group.color) };
            let name = SharedString::from(group.name.clone());
            row().min_w_0().gap(px(6.)).child(folder_dot(color)).child(div().min_w_0().truncate().child(name))
        });
        let site = self.item.site.as_ref().map(|site| {
            let name = styled(site, self.selected, theme);
            let name = div().min_w_0().truncate().child(name);
            row().min_w_0().gap(px(4.)).child(Icon::Globe.size(px(12.5))).child(name)
        });
        let device = self.item.row.device.as_ref().map(|device| {
            let name = div().min_w_0().truncate().child(SharedString::from(device.clone()));
            row().min_w_0().gap(px(4.)).child(Icon::Devices.size(px(12.5))).child(name)
        });
        row()
            .mt(px(2.))
            .h(px(18.))
            .gap(px(10.))
            .text_size(px(11.5))
            .line_height(px(16.))
            .text_color(tones.meta)
            .child(div().flex_none().child(self.item.facts.clone()))
            .children(site)
            .children(device)
            .children(folder)
            .children(suggestion)
            .when(pinned || has_note, |meta| {
                meta.child(marks(pinned, has_note, self.pinned_for, self.selected, theme))
            })
    }

    /// The time at the top right, or the digit that pastes the clip.
    fn corner(&self, tones: &Tones, theme: &Theme) -> Div {
        let corner = row().flex_none().self_start().justify_end().h(px(18.));
        if let Some(number) = self.number {
            return corner.child(number_cap(number, self.selected, theme));
        }
        let time = if self.dated { when::in_menu } else { when::below_day };
        let time = time(self.item.row.used_at, time::now());
        corner.text_size(px(11.5)).text_color(tones.meta).child(SharedString::from(time))
    }
}
