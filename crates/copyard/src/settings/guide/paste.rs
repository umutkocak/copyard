//! Drawings about pasting in other ways than one clip as it is.

use copyard_core::{
    lang::{self, text},
    mark, t,
};
use gpui::{Div, FontWeight, ParentElement, SharedString, Styled, div, prelude::FluentBuilder, rgb};

use super::stage::{App, Area, CARD, SIZE, Stage, between, flight, mix};
use crate::ui::{Icon, column, row};

/// Where the pocket is when it is the first thing on an island of this width.
fn pocket_in(width: f32) -> Area {
    ((SIZE.0 - width) / 2. + 10., 15., 20., 14.)
}

/// How many of these moments have come.
fn count(s: &Stage, moments: &[f32]) -> usize {
    moments.iter().filter(|at| s.is_past(**at)).count()
}

/// Three lines of one clip go into three fields.
pub fn form(s: &Stage) -> Div {
    const FIELDS: [(&str, &str); 3] = [
        (mark!("Name"), "Mara Lindt"),
        (mark!("Email"), "mara.lindt@example.com"),
        (mark!("Phone"), "+44 20 7946 0958"),
    ];
    const PASTES: [f32; 3] = [2.5, 3.7, 4.9];
    const FLIGHT: f32 = 0.42;
    let theme = &s.theme;
    let taken = s.way(1.15, 1.45);
    let place = |index: usize| {
        let index = index as f32;
        (44., between(92. + 22. * index, 84. + 34. * index, taken), 186., between(22., 28., taken))
    };
    let field = |index: usize| (330., 90. + 43. * index as f32, 226., 25.);
    let strip = |index: usize, area: Area| {
        s.at(area)
            .flex()
            .items_center()
            .px(s.px(9.))
            .rounded(s.px(between(2., 7., taken)))
            .bg(s.card())
            .when(taken > 0., |strip| strip.border_1().border_color(theme.line.opacity(taken)))
            .child(s.text(FIELDS[index].1, 11.5, theme.ink))
    };
    let clip = s
        .pane((34., 56., 206., 134.), 1. - 0.75 * taken)
        .child(row().h(s.px(32.)).px(s.px(10.)).gap(s.px(7.)).child(s.app(App::Mail, 15.)).child(s.text(
            t!("One clip, three lines"),
            10.5,
            theme.ink2,
        )))
        .child(div().flex_1().mx(s.px(7.)).mb(s.px(7.)).rounded(s.px(7.)).bg(s.card()));
    let waiting = (0..3).filter(|index| !s.is_past(PASTES[*index])).map(|index| strip(index, place(index)));
    let flying = (0..3).filter(|index| s.is_past(PASTES[*index]) && !s.is_past(PASTES[*index] + FLIGHT));
    let flying = flying.map(|index| {
        let share = s.way(PASTES[index], PASTES[index] + FLIGHT);
        strip(index, flight(place(index), field(index), share, 22.))
    });
    let done = count(s, &PASTES);
    let focus = PASTES.iter().filter(|at| s.is_past(**at + 0.62)).count();
    let window = s.window((318., 46., 250., 172.), App::Browser, t!("Check in"));
    let fields = (0..3).map(|index| {
        let (left, top, width, height) = field(index);
        let is_full = s.is_past(PASTES[index] + FLIGHT);
        let is_next = index == focus;
        s.at((left, top - 13., width, height + 13.))
            .child(s.text(text(FIELDS[index].0), 9.5, theme.ink3))
            .child(
                s.at((0., 13., width, height))
                    .flex()
                    .items_center()
                    .px(s.px(8.))
                    .rounded(s.px(6.))
                    .bg(theme.field)
                    .border(s.px(1.4))
                    .border_color(theme.accent_ink.opacity(if is_next { 1. } else { 0. }))
                    .when(is_full, |field| field.child(s.text(FIELDS[index].1, 11.5, theme.ink)))
                    .when(is_next && !is_full, |field| field.child(s.caret(13.))),
            )
    });
    let left = 3 - done;
    let words =
        if done == 0 { t!("{number} to paste", number = 3) } else { t!("{number} left", number = left) };
    let island = s
        .island(212., s.there(1.3, 5.7))
        .child(s.pocket(left, &[], &PASTES))
        .child(s.strong(words, 11.5, gpui::white()))
        .children(FIELDS.get(done).map(|(_, next)| {
            s.text(t!("Next: {clip}", clip = next), 10., gpui::white().opacity(0.6))
                .flex_1()
                .min_w_0()
                .truncate()
        }));
    s.whole()
        .child(clip)
        .child(window)
        .children(fields)
        .children(waiting)
        .children(flying)
        .child(island)
        .child(s.keys("secondary-enter", 1.1))
        .child(s.held_keys("secondary-v", &PASTES))
}

/// Three things from a page go into the pocket, and in the same order into a note.
pub fn stack(s: &Stage) -> Div {
    const COPIES: [f32; 3] = [1.1, 2.1, 3.1];
    const PASTES: [f32; 3] = [4.7, 5.5, 6.3];
    const FLIGHT: f32 = 0.42;
    const ISLAND: f32 = 196.;
    let places = [
        t!("Tram 28 from Martim Moniz"),
        t!("Custard tarts, best before ten"),
        t!("Sunset at Miradouro da Graça"),
    ];
    let theme = &s.theme;
    let source = |index: usize| (44., 80. + 45. * index as f32, 186., 18.);
    let target = |index: usize| (342., 82. + 27. * index as f32, 200., 18.);
    let line = |index: usize, area: Area, shown: f32| {
        s.at(area)
            .flex()
            .items_center()
            .overflow_hidden()
            .px(s.px(4.))
            .rounded(s.px(4.))
            .bg(theme.accent)
            .opacity(shown)
            .child(s.text(places[index], 11.5, theme.on_accent))
    };
    let page = s.window((30., 46., 262., 172.), App::Browser, "visit-lisboa.example");
    let words = (0..3).map(|index| {
        let (left, top, width, height) = source(index);
        let chosen = s.typed(places[index], COPIES[index] - 0.5, COPIES[index] - 0.1);
        let gone = s.way(COPIES[index] + 0.25, COPIES[index] + 0.5);
        let wash = theme.accent_wash.opacity(1. - gone);
        s.at((left, top, width, 40.))
            .child(s.at((4., 1., width, height)).child(s.marked(
                places[index],
                chosen,
                11.5,
                theme.ink,
                wash,
            )))
            .child(s.at((4., 23., width, 4.)).child(s.gray([212., 190., 204.][index])))
    });
    let note = s
        .window((314., 46., 262., 172.), App::Notes, t!("Day one"))
        .child(s.at((28., 37., 20., 16.)).children((!s.is_past(PASTES[0])).then(|| s.caret(15.))));
    let pasted = (0..3).filter(|index| s.is_past(PASTES[*index] + FLIGHT)).map(|index| {
        let (left, top, width, height) = target(index);
        s.at((left, top, width, height))
            .flex()
            .items_center()
            .gap(s.px(7.))
            .child(div().size(s.px(4.)).rounded_full().bg(theme.pin))
            .child(s.text(places[index], 11.5, theme.ink))
    });
    let copies = (0..3).filter(|index| s.is_past(COPIES[*index]) && !s.is_past(COPIES[*index] + FLIGHT));
    let copies = copies.map(|index| {
        let share = s.way(COPIES[index], COPIES[index] + FLIGHT);
        line(index, flight(source(index), pocket_in(ISLAND), share, 16.), 1. - 0.6 * share)
    });
    let pastes = (0..3).filter(|index| s.is_past(PASTES[*index]) && !s.is_past(PASTES[*index] + FLIGHT));
    let pastes = pastes.map(|index| {
        let share = s.way(PASTES[index], PASTES[index] + FLIGHT);
        line(index, flight(pocket_in(ISLAND), target(index), share, 10.), 0.4 + 0.6 * share)
    });
    let falls = COPIES.map(|at| at + 0.34);
    let (inside, outside) = (count(s, &falls), count(s, &PASTES));
    let label = match (inside, outside) {
        (0, _) => t!("Copy one after another").to_owned(),
        (_, 0) => lang::count(inside as u32, "clip"),
        _ => t!("{number} left", number = 3 - outside),
    };
    let island = s
        .island(ISLAND, s.there(0.15, 7.1))
        .child(s.pocket(inside - outside.min(inside), &falls, &PASTES))
        .child(s.strong(label, 11.5, gpui::white()));
    s.whole()
        .child(page)
        .children(words)
        .child(note)
        .children(pasted)
        .child(island)
        .children(copies)
        .children(pastes)
        .child(s.held_keys("secondary-c", &COPIES))
        .child(s.held_keys("secondary-v", &PASTES))
}

/// One clip, and what comes out of the menu "Paste as".
pub fn change(s: &Stage) -> Div {
    const WAYS: [&str; 6] = [
        mark!("Plain text"),
        mark!("Upper case"),
        mark!("Join lines"),
        mark!("Format JSON"),
        mark!("HTML to text"),
        mark!("Remove link tracking"),
    ];
    const TURNS: [f32; 2] = [2.2, 3.9];
    let theme = &s.theme;
    let step = count(s, &TURNS);
    let chosen: f32 = TURNS.iter().map(|at| s.way(*at, at + 0.2)).sum();
    let lines = WAYS.into_iter().enumerate().map(|(index, name)| {
        let near = (1. - (chosen - index as f32).abs()).max(0.);
        row().flex_none().h(s.px(27.)).px(s.px(10.)).child(s.text(text(name), 11.5, s.loud(near)))
    });
    let menu = s
        .pane((40., 12., 186., 206.), 1.)
        .child(
            row()
                .flex_none()
                .h(s.px(33.))
                .px(s.px(11.))
                .gap(s.px(7.))
                .child(Icon::Wand.size(s.px(14.)).text_color(theme.ink2))
                .child(s.strong(t!("Paste as"), 11.5, theme.ink)),
        )
        .child(
            column()
                .relative()
                .px(s.px(5.))
                .child(s.at((5., 27. * chosen, 174., 27.)).rounded(s.px(7.)).bg(theme.accent))
                .children(lines),
        );
    let sheet = |top: f32, name: &'static str| {
        s.at((254., top, 310., 88.))
            .flex()
            .flex_col()
            .px(s.px(14.))
            .pt(s.px(8.))
            .rounded(s.px(10.))
            .bg(theme.popover)
            .border_1()
            .border_color(theme.line)
            .child(s.text(name, 9.5, theme.ink3).pb(s.px(4.)))
    };
    let clip = sheet(14., t!("The clip"))
        .child(s.strong("Rua Augusta 24", 18., rgb(0xE8762D).into()))
        .child(s.text("1100-053 Lisboa", 13., theme.accent_ink).italic().underline());
    let result: &[&str] = match step {
        0 => &["Rua Augusta 24", "1100-053 Lisboa"],
        1 => &["RUA AUGUSTA 24", "1100-053 LISBOA"],
        _ => &["Rua Augusta 24 1100-053 Lisboa"],
    };
    let since = if step == 0 { 0. } else { TURNS[step - 1] + 0.1 };
    let result = column()
        .pt(s.px(2.))
        .gap(s.px(1.))
        .opacity(s.pop(since))
        .children(result.iter().map(|line| s.text(SharedString::from(*line), 13., theme.ink)));
    let arrow = s
        .at((254., 104., 310., 24.))
        .flex()
        .items_center()
        .justify_center()
        .child(Icon::ChevronDown.size(s.px(15.)).text_color(theme.ink3));
    s.whole().child(menu).child(clip).child(arrow).child(sheet(130., t!("What is pasted")).child(result))
}

/// A field that refuses to be pasted into, and takes the same letters when they are typed.
pub fn typing(s: &Stage) -> Div {
    const NUMBER: &str = "GB33 BUKB 2020 1555 5555 55";
    let theme = &s.theme;
    let refused = s.there(1.1, 2.9);
    let typed = s.typed(NUMBER, 3.45, 5.3);
    let done = s.pop(5.45);
    let edge = mix(theme.popover.blend(theme.line_strong), theme.danger, refused);
    let window = s
        .window((134., 12., 336., 206.), App::Remote, t!("Remote desktop"))
        .child(s.at((20., 32., 200., 24.)).child(s.strong(t!("New payment"), 15., theme.ink)))
        .child(s.at((20., 63., 200., 14.)).child(s.text(t!("Account number"), 10.5, theme.ink2)))
        .child(
            s.at((20. + 6. * s.shake(1.1), 81., 294., 32.))
                .flex()
                .items_center()
                .px(s.px(10.))
                .rounded(s.px(7.))
                .bg(theme.field)
                .border(s.px(1.4))
                .border_color(edge)
                .child(s.code(typed.to_owned(), 12.5, theme.ink))
                .child(s.caret(16.))
                .child(
                    row()
                        .ml_auto()
                        .opacity(done)
                        .child(Icon::Check.size(s.px(15.)).text_color(theme.accent_ink)),
                ),
        )
        .child(s.at((20., 119., 294., 16.)).opacity(refused).child(s.text(
            t!("Pasting is not allowed here."),
            10.5,
            theme.danger,
        )))
        .child(
            s.at((20., 146., 84., 27.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(s.px(7.))
                .bg(theme.accent.opacity(between(0.35, 1., done)))
                .child(s.text(t!("Continue"), 11., theme.on_accent)),
        );
    s.whole().child(window).child(s.keys("secondary-v", 1.)).child(s.keys("secondary-shift-enter", 3.2))
}

/// A picture is taken from the panel and dropped into a letter.
pub fn drag(s: &Stage) -> Div {
    const TAKEN: f32 = 1.1;
    const DROPPED: f32 = 2.6;
    const SMALL: (f32, f32) = (104., 60.);
    let theme = &s.theme;
    let pointer = s.along(&[
        (0., (278., 236.)),
        (0.95, (112., 104.)),
        (1.2, (112., 104.)),
        (2.4, (424., 150.)),
        (4.4, (470., 238.)),
    ]);
    let picture = s.tile(App::Photos, 84., 0.).items_start().pt(s.px(8.)).child(s.beach((146., 68.), 5.));
    let clips = column()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .px(s.px(6.))
        .child(s.folded(84., 4., 1., picture))
        .child(s.folded(
            CARD,
            4.,
            1.,
            s.clip(
                App::Browser,
                s.title(t!("Tram 28 from Martim Moniz"), 0.),
                t!("Text"),
                t!("{hours} h", hours = 1),
                0.,
            ),
        ))
        .child(s.folded(
            CARD,
            4.,
            1.,
            s.clip(
                App::Notes,
                s.title(t!("Passports, chargers"), 0.),
                t!("Text"),
                t!("{hours} h", hours = 3),
                0.,
            ),
        ));
    let panel = s.pane((34., 12., 228., 206.), 1.).child(s.search("")).child(clips);
    let over = s.there(1.8, DROPPED);
    let place = (316., 94., SMALL.0, SMALL.1);
    let mail = s
        .window((300., 12., 270., 206.), App::Mail, t!("New message"))
        .child(s.at((16., 26. + 10., 230., 18.)).child(s.text(
            t!("This is the beach I meant:"),
            12.5,
            theme.ink,
        )))
        .child(
            s.at((10., 74., 248., 78.))
                .rounded(s.px(8.))
                .border(s.px(1.4))
                .border_dashed()
                .border_color(theme.accent_ink.opacity(over))
                .bg(theme.accent_wash.opacity(over)),
        );
    let carried = (pointer.0 - 46., pointer.1 - 30., SMALL.0, SMALL.1);
    let picture = s.is_past(TAKEN).then(|| {
        let area = flight(carried, place, s.way(DROPPED, DROPPED + 0.22), 0.);
        s.at(area).opacity(if s.is_past(DROPPED) { 1. } else { 0.88 }).child(s.beach(SMALL, 5.))
    });
    let name = s
        .at((316., 158., 200., 30.))
        .opacity(s.pop(DROPPED + 0.2))
        .child(s.text("beach.png", 11., theme.ink).font_weight(FontWeight::MEDIUM))
        .child(s.text("1280 × 800, 96 KB", 9.5, theme.ink3));
    s.whole()
        .child(panel)
        .child(mail)
        .children(picture)
        .child(name)
        .child(s.pointer(pointer, &[TAKEN - 0.05]))
}
