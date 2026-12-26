//! What pages are made of: sections with a title, and in them one setting below the other.

use std::rc::Rc;

use copyard_core::{exchange::Progress, settings::Settings};
use gpui::{
    AnyElement, App, Div, Entity, FontWeight, IntoElement, ParentElement, RenderOnce, Role, SharedString,
    Styled, Window, div, prelude::*, px, relative,
};

use crate::{
    model::Model,
    theme::{ActiveTheme, Theme},
    ui::{column, focus_ring, row},
};

/// Everything a page shows below its title.
pub fn sections() -> Div {
    column().gap(px(24.))
}

/// Settings that belong together.
#[derive(IntoElement)]
pub struct Section {
    title: SharedString,
    note: Option<SharedString>,
    lines: Vec<AnyElement>,
    bare: bool,
}

impl Section {
    /// The first section of a page may do without a title.
    pub fn new(title: impl Into<SharedString>) -> Section {
        Section { title: title.into(), note: None, lines: Vec::new(), bare: false }
    }

    /// A sentence about the whole section, below its title.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// Without lines and background, for tiles.
    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    pub fn line(mut self, line: impl IntoElement) -> Self {
        self.lines.push(line.into_any_element());
        self
    }

    pub fn lines<E: IntoElement>(mut self, lines: impl IntoIterator<Item = E>) -> Self {
        self.lines.extend(lines.into_iter().map(IntoElement::into_any_element));
        self
    }
}

/// The background that holds the lines of a section together.
pub fn sheet(theme: &Theme) -> Div {
    column().rounded(px(12.)).bg(theme.sheet)
}

impl RenderOnce for Section {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let count = self.lines.len();
        let body = if self.bare {
            column().gap(px(12.)).children(self.lines)
        } else {
            let lines = self.lines.into_iter().enumerate().map(|(index, line)| {
                column().child(line).when(index + 1 < count, |line| {
                    line.child(div().mx(px(14.)).h(px(1.)).flex_none().bg(theme.hairline()))
                })
            });
            sheet(&theme).children(lines)
        };
        column()
            .when(!self.title.is_empty(), |section| {
                section.child(
                    column()
                        .pb(px(8.))
                        .gap(px(2.))
                        .child(
                            div()
                                .id(self.title.clone())
                                .role(Role::Heading)
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.ink)
                                .child(self.title),
                        )
                        .children(self.note.map(|note| help(note, &theme))),
                )
            })
            .child(body)
    }
}

/// A sentence that explains something.
pub fn help(text: impl Into<SharedString>, theme: &Theme) -> Div {
    div().text_size(px(12.)).line_height(px(16.)).text_color(theme.ink3).child(text.into())
}

/// What a setting is about at the left, and what changes it at the right.
#[derive(IntoElement)]
pub struct Setting {
    label: SharedString,
    help: Option<SharedString>,
    lead: Option<AnyElement>,
    control: Option<AnyElement>,
    below: Option<AnyElement>,
}

impl Setting {
    pub fn new(label: impl Into<SharedString>) -> Setting {
        Setting { label: label.into(), help: None, lead: None, control: None, below: None }
    }

    /// One line, only where the label leaves a question open.
    pub fn help(mut self, help: impl Into<SharedString>) -> Self {
        self.help = Some(help.into());
        self
    }

    /// A picture before the label.
    pub fn lead(mut self, lead: impl IntoElement) -> Self {
        self.lead = Some(lead.into_any_element());
        self
    }

    pub fn control(mut self, control: impl IntoElement) -> Self {
        self.control = Some(control.into_any_element());
        self
    }

    /// Something that only sometimes needs room of its own, like a message.
    pub fn below(mut self, below: Option<impl IntoElement>) -> Self {
        self.below = below.map(IntoElement::into_any_element);
        self
    }
}

impl RenderOnce for Setting {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        column()
            .px(px(14.))
            .py(px(8.))
            .child(
                row()
                    .min_h(px(30.))
                    .gap(px(16.))
                    .child(
                        row().flex_1().min_w_0().gap(px(10.)).children(self.lead).child(
                            column()
                                .flex_1()
                                .min_w_0()
                                .gap(px(1.))
                                .child(div().line_height(px(18.)).child(self.label))
                                .children(self.help.map(|text| help(text, &theme))),
                        ),
                    )
                    .children(self.control),
            )
            .children(self.below)
    }
}

/// What the picture at the start of a line says besides what is on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Normal,
    Done,
    /// Something the user may want to do something about, but does not have to.
    News,
    Problem,
}

/// Side of a [`tile`].
const TILE: f32 = 30.;

/// The square at the start of a line, for an icon or a letter.
pub fn tile(tone: Tone, theme: &Theme) -> Div {
    let (background, ink) = match tone {
        Tone::Normal => (theme.field, theme.ink2),
        Tone::Done => (theme.accent_wash, theme.accent_ink),
        Tone::News => (theme.pin.opacity(0.16), theme.pin),
        Tone::Problem => (theme.warning.opacity(0.14), theme.warning),
    };
    row()
        .flex_none()
        .justify_center()
        .size(px(TILE))
        .rounded(px(8.))
        .bg(background)
        .text_color(ink)
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
}

/// A thin line that fills up, below a [`Setting`] with a [`tile`].
pub fn bar(label: impl Into<SharedString>, progress: Progress, theme: &Theme) -> Div {
    let (label, part) = (label.into(), part(progress));
    column().pl(px(TILE + 10.)).pt(px(6.)).pb(px(6.)).child(
        div()
            .id(label.clone())
            .role(Role::ProgressIndicator)
            .aria_label(label)
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(100.)
            .aria_numeric_value(f64::from((part * 100.).round()))
            .h(px(4.))
            .w_full()
            .rounded_full()
            .overflow_hidden()
            .bg(theme.line_strong)
            .child(div().h_full().rounded_full().w(relative(part)).bg(theme.accent_ink)),
    )
}

/// How much is done, from 0 to 1.
fn part(progress: Progress) -> f32 {
    if progress.total == 0 { 0. } else { (progress.done as f32 / progress.total as f32).min(1.) }
}

/// Words that open a page on the internet.
#[derive(IntoElement)]
pub struct Link {
    text: SharedString,
    address: SharedString,
}

impl Link {
    pub fn new(text: impl Into<SharedString>, address: impl Into<SharedString>) -> Link {
        Link { text: text.into(), address: address.into() }
    }
}

impl RenderOnce for Link {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let link = div().id(self.address.clone()).role(Role::Link).aria_label(self.text.clone());
        focus_ring(link, &self.address.clone().into(), window, cx)
            .flex_none()
            .rounded(px(5.))
            .cursor_pointer()
            .text_color(theme.accent_ink)
            .hover(|style| style.underline())
            .on_click(move |_, _, cx| cx.open_url(&self.address))
            .child(self.text)
    }
}

/// A fact at the right of a [`Setting`].
pub fn fact(text: impl Into<SharedString>, theme: &Theme) -> Div {
    div().flex_none().text_color(theme.ink2).child(text.into())
}

/// Changes a setting when a control is used.
pub fn set<T: 'static>(
    model: &Entity<Model>,
    change: fn(&mut Settings, T),
) -> impl Fn(T, &mut Window, &mut App) + use<T> {
    let model = model.clone();
    move |value, _, cx| {
        model.update(cx, |model, cx| model.update_settings(|settings| change(settings, value), cx));
    }
}

/// The same for tiles, which stand for one value each.
pub fn choose<T: Clone + 'static>(
    model: &Entity<Model>,
    value: T,
    change: fn(&mut Settings, T),
) -> impl Fn(&mut Window, &mut App) + use<T> {
    let set = Rc::new(set(model, change));
    move |window, cx| set(value.clone(), window, cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bar_is_never_more_than_full() {
        let part = |done, total| part(Progress { done, total });
        assert_eq!((part(0, 0), part(1, 4), part(9, 4)), (0., 0.25, 1.));
    }
}
