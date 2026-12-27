//! Small drawings of the interface for the choices about it. They are made of the same
//! colours as the real thing, so they follow the theme and the accent.

use copyard_core::{
    GroupColor,
    settings::{Accent, IslandLook, IslandMode},
};
use gpui::{Div, Hsla, ParentElement, Styled, black, div, prelude::FluentBuilder, px, relative, rgb, white};

use crate::{
    island,
    theme::Theme,
    ui::{Icon, TILE_CORNER, column, row},
};

/// A line of text from far away.
fn words(width: f32, color: Hsla) -> Div {
    div().flex_none().w(px(width)).h(px(3.)).rounded_full().bg(color)
}

/// The same, as wide as this part of what it is in.
fn words_over(part: f32, color: Hsla) -> Div {
    words(0., color).w(relative(part))
}

fn pane(theme: &Theme) -> Div {
    column().flex_none().rounded(px(7.)).bg(theme.popover).border_1().border_color(theme.line).shadow_sm()
}

/// What is behind the panel.
fn desktop(theme: &Theme) -> Div {
    row().size_full().justify_center().rounded(px(TILE_CORNER)).bg(theme.accent_wash)
}

/// Folders, cards and the details of a clip side by side.
pub fn hybrid(theme: &Theme) -> Div {
    let (soft, faint) = (theme.ink.opacity(0.42), theme.ink.opacity(0.22));
    let folder = |color: GroupColor, part: f32| {
        row()
            .gap(px(4.))
            .child(div().flex_none().size(px(6.)).rounded(px(1.5)).bg(theme.group(color)))
            .child(row().flex_1().child(words_over(part, soft)))
    };
    let kinds = row()
        .flex_none()
        .gap(px(6.))
        .h(px(12.))
        .pl(px(2.5))
        .pr(px(6.))
        .rounded_full()
        .bg(theme.popover)
        .border_1()
        .border_color(theme.line)
        .shadow_sm()
        .child(row().h(px(7.)).px(px(4.)).rounded_full().bg(theme.line_strong).child(words(7., theme.ink)))
        .children([11., 13., 9., 12., 10.].map(|width| words(width, soft)));
    let places = pane(theme)
        .w(relative(0.235))
        .h_full()
        .p(px(6.))
        .gap(px(6.))
        .child(
            row()
                .mx(px(-2.))
                .h(px(11.))
                .px(px(3.))
                .rounded(px(3.5))
                .bg(theme.field)
                .child(words_over(0.62, theme.ink.opacity(0.7))),
        )
        .child(words_over(0.48, soft))
        .child(words_over(0.68, soft))
        .child(folder(GroupColor::Blue, 0.62).mt(px(4.)))
        .child(folder(GroupColor::Orange, 0.8))
        .child(folder(GroupColor::Violet, 0.5));
    let card = |lines: Div| column().flex_none().rounded(px(4.5)).bg(theme.field).p(px(6.)).child(lines);
    let on_accent = theme.on_accent;
    let clips = pane(theme)
        .flex_1()
        .min_w_0()
        .h_full()
        .px(px(6.))
        .pt(px(6.))
        .gap(px(4.))
        .overflow_hidden()
        .child(
            row()
                .flex_none()
                .h(px(9.))
                .justify_between()
                .child(words_over(0.36, faint))
                .child(words_over(0.1, soft)),
        )
        .child(
            column()
                .flex_none()
                .rounded(px(4.5))
                .bg(theme.accent)
                .p(px(6.))
                .gap(px(4.))
                .child(words_over(0.7, on_accent.opacity(0.95)))
                .child(words_over(0.32, on_accent.opacity(0.6))),
        )
        .child(card(column().gap(px(4.)).child(words_over(0.8, soft)).child(words_over(0.52, faint))))
        .child(card(row().h(px(22.)).w(relative(0.56)).rounded(px(3.)).bg(theme.pin.opacity(0.75))));
    let details = pane(theme)
        .w(relative(0.28))
        .h_full()
        .p(px(6.))
        .gap(px(6.))
        .child(words_over(0.58, soft))
        .child(column().h(px(30.)).rounded(px(4.)).bg(theme.field).p(px(5.)).gap(px(4.)).children([
            words_over(0.92, soft),
            words_over(0.7, faint),
            words_over(0.46, faint),
        ]))
        .child(div().w(relative(0.66)).h(px(10.)).rounded(px(3.)).bg(theme.accent))
        .child(words_over(0.8, faint));
    desktop(theme).child(
        column()
            .w(relative(0.86))
            .max_w(px(240.))
            .items_center()
            .gap(px(5.))
            .child(kinds)
            .child(row().w_full().h(px(98.)).gap(px(5.)).child(places).child(clips).child(details)),
    )
}

/// A menu with one line for every clip, and the folders behind it.
pub fn compact(theme: &Theme) -> Div {
    let (soft, faint) = (theme.ink.opacity(0.42), theme.ink.opacity(0.22));
    let line = |width: f32| {
        row()
            .h(px(11.))
            .px(px(5.))
            .gap(px(5.))
            .child(div().size(px(5.)).rounded(px(1.5)).bg(faint))
            .child(words(width, soft))
    };
    let folder = |color: GroupColor, width: f32, active: bool| {
        let text = if active { theme.on_accent } else { soft };
        row()
            .h(px(12.))
            .px(px(5.))
            .gap(px(5.))
            .rounded(px(3.5))
            .when(active, |line| line.bg(theme.accent))
            .child(div().size(px(6.)).rounded(px(1.5)).bg(if active { text } else { theme.group(color) }))
            .child(div().flex_1().child(words(width, text)))
            .child(Icon::ChevronRight.size(px(7.)).text_color(text))
    };
    let menu = pane(theme)
        .w(px(104.))
        .p(px(4.))
        .child(row().h(px(12.)).px(px(5.)).child(words(30., faint)))
        .child(div().h(px(1.)).my(px(3.)).bg(theme.line))
        .children([line(58.), line(44.), line(64.), line(36.)])
        .child(div().h(px(1.)).my(px(3.)).bg(theme.line))
        .child(folder(GroupColor::Blue, 26., true))
        .child(folder(GroupColor::Orange, 34., false));
    let flyout = pane(theme).w(px(88.)).p(px(4.)).mt(px(66.)).children([line(50.), line(38.), line(54.)]);
    desktop(theme).child(row().items_start().gap(px(3.)).child(menu).child(flyout))
}

/// A window in the colours of a theme, cut off at the bottom.
fn window_in(theme: &Theme) -> Div {
    let backdrop: Hsla = if theme.dark { rgb(0x0C0E11) } else { rgb(0xDCE3EA) }.into();
    let (soft, faint) = (theme.ink.opacity(0.42), theme.ink.opacity(0.2));
    let sidebar = column()
        .flex_none()
        .w(relative(0.32))
        .h_full()
        .p(px(8.))
        .gap(px(7.))
        .child(words(20., theme.ink.opacity(0.75)))
        .child(words(28., soft))
        .child(words(16., soft))
        .child(words(24., soft));
    let page = column()
        .flex_1()
        .h_full()
        .p(px(8.))
        .gap(px(6.))
        .child(words(30., theme.ink.opacity(0.75)))
        .child(
            row().h(px(15.)).px(px(6.)).rounded(px(4.)).bg(theme.accent).child(words(34., theme.on_accent)),
        )
        .child(row().h(px(15.)).px(px(6.)).rounded(px(4.)).bg(theme.field).child(words(46., soft)))
        .child(row().h(px(15.)).px(px(6.)).rounded(px(4.)).bg(theme.field).child(words(26., faint)));
    div().relative().size_full().rounded(px(TILE_CORNER)).bg(backdrop).child(
        row()
            .absolute()
            .left(relative(0.12))
            .right(relative(0.12))
            .top(px(16.))
            .bottom(px(-8.))
            .items_start()
            .rounded(px(7.))
            .overflow_hidden()
            .bg(theme.window)
            .border_1()
            .border_color(theme.line)
            .child(sidebar)
            .child(page),
    )
}

/// The light or the dark theme, or one half of each for "like the system".
pub fn theme(dark: Option<bool>, accent: Accent) -> Div {
    let drawn = |dark: bool| window_in(&Theme::new(dark, accent, false));
    let Some(dark) = dark else {
        // Each half shows its part of a drawing that is as wide as both.
        let half = |dark: bool| {
            let whole = div().absolute().top_0().h_full().w(relative(2.)).child(drawn(dark));
            div().relative().flex_1().h_full().overflow_hidden().child(if dark {
                whole.right_0()
            } else {
                whole.left_0()
            })
        };
        return row().size_full().child(half(false)).child(half(true));
    };
    drawn(dark)
}

/// The top of a screen with the island as it is in this mode.
pub fn island(mode: IslandMode, look: IslandLook, theme: &Theme) -> Div {
    let pill = row().relative().flex_none().h(px(18.)).px(px(7.)).gap(px(5.));
    let pill = match look {
        // Its corners need some room, so what is in it stands a little further inside.
        IslandLook::Notch => pill.px(px(9.)).child(island::outline(6., 7.5, black()).absolute().inset_0()),
        IslandLook::Floating => pill
            .mt(px(7.))
            .rounded_full()
            .bg(rgb(0x101215))
            .when(theme.dark, |pill| pill.border_1().border_color(white().opacity(0.16))),
    };
    let pill = match mode {
        IslandMode::Off => None,
        IslandMode::Stack => Some(pill.child(Icon::Stack.size(px(11.)).text_color(white())).children(
            [0.95, 0.95, 0.4].map(|shade| div().size(px(4.)).rounded_full().bg(white().opacity(shade))),
        )),
        IslandMode::Helpful => {
            let folder = Icon::FolderFront.size(px(9.)).text_color(theme.pin);
            let patch = row()
                .px(px(4.))
                .h(px(11.))
                .rounded_full()
                .border_1()
                .border_dashed()
                .border_color(theme.pin.opacity(0.8))
                .child(folder);
            Some(
                pill.pr(px(if look == IslandLook::Notch { 6. } else { 4. }))
                    .child(words(20., white().opacity(0.85)))
                    .child(patch),
            )
        }
        IslandMode::Always => Some(
            pill.child(Icon::Check.size(px(11.)).text_color(rgb(0x55CFA7)))
                .child(words(34., white().opacity(0.85))),
        ),
    };
    let window = column()
        .absolute()
        .left(relative(0.16))
        .right(relative(0.16))
        .top(px(36.))
        .bottom(px(-8.))
        .rounded(px(6.))
        .bg(theme.popover)
        .border_1()
        .border_color(theme.line)
        .p(px(8.))
        .gap(px(6.))
        .child(words(36., theme.ink.opacity(0.42)))
        .child(words(64., theme.ink.opacity(0.22)))
        .child(words(50., theme.ink.opacity(0.22)));
    desktop(theme).relative().items_start().child(window).children(pill)
}
