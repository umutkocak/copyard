//! Drawings about what Copyard does on the screen itself.

use copyard_core::{GroupColor, lang::text, mark, t};
use gpui::{Div, FontWeight, Hsla, ParentElement, Styled, black, div, rgb, white};

use super::stage::{App, Area, ROUND, SIZE, Stage, between, flight, mix};
use crate::ui::{Icon, column, row};

/// The rest of the screen gets dark around this part of it, or all of it without a part.
fn dimmed(s: &Stage, part: Option<Area>, strength: f32) -> Div {
    let dark = black().opacity(0.46 * strength);
    let Some((left, top, width, height)) = part else { return s.whole().rounded(s.px(ROUND)).bg(dark) };
    let side = |area: Area| s.at(area).bg(dark);
    let (right, bottom) = (left + width, top + height);
    s.whole()
        .child(side((0., 0., SIZE.0, top)).rounded_t(s.px(ROUND)))
        .child(side((0., top, left, height)))
        .child(side((right, top, SIZE.0 - right, height)))
        .child(side((0., bottom, SIZE.0, SIZE.1 - bottom)).rounded_b(s.px(ROUND)))
}

/// The line around the chosen part, with a grip at every corner.
fn frame(s: &Stage, (left, top, width, height): Area) -> Div {
    let color = s.theme.accent;
    let grip = |x: f32, y: f32| {
        s.at((x - 3., y - 3., 6., 6.)).rounded_full().bg(white()).border(s.px(1.4)).border_color(color)
    };
    s.at((left, top, width, height))
        .border(s.px(1.6))
        .border_color(color)
        .children([(0., 0.), (width, 0.), (0., height), (width, height)].map(|(x, y)| grip(x - 1.6, y - 1.6)))
}

/// What lies between two corners.
fn spanned(from: (f32, f32), to: (f32, f32)) -> Area {
    (from.0, from.1, (to.0 - from.0).max(0.), (to.1 - from.1).max(0.))
}

/// The part of the screen between a corner and the pointer, which is at both ends at these moments.
fn chosen(s: &Stage, from: ((f32, f32), f32), until: ((f32, f32), f32), pointer: (f32, f32)) -> Option<Area> {
    let end = if s.is_past(until.1) { until.0 } else { pointer };
    s.is_past(from.1).then(|| spanned(from.0, end))
}

/// A part of the screen is chosen, marked, made unreadable where it has to be, and copied.
pub fn shot(s: &Stage) -> Div {
    const CORNER: (f32, f32) = (122., 38.);
    const END: (f32, f32) = (482., 172.);
    const RED: ((f32, f32), (f32, f32)) = ((286., 101.), (358., 126.));
    const HIDDEN: ((f32, f32), (f32, f32)) = ((290., 143.), (430., 162.));
    const COPY: (f32, f32) = (442., 196.);
    const BEGUN: f32 = 0.95;
    const DONE: f32 = 5.75;
    let theme = &s.theme;
    let trip = s
        .window((112., 12., 380., 206.), App::Browser, t!("Your trip"))
        .child(s.at((18., 32., 300., 24.)).child(s.strong(t!("Lisbon, 14 to 21 March"), 16., theme.ink)))
        .child(s.at((18., 56., 300., 16.)).child(s.text(t!("Two people, one bag each"), 10.5, theme.ink2)))
        .child(s.at((18., 80., 140., 74.)).child(s.beach((140., 74.), 6.)))
        .child(s.at((180., 73., 160., 14.)).child(s.text(t!("Booking code"), 9.5, theme.ink3)))
        .child(s.at((180., 90., 160., 20.)).child(s.strong("K7Q2MX", 14., theme.ink)))
        .child(s.at((180., 117., 160., 14.)).child(s.text(t!("Paid with"), 9.5, theme.ink3)))
        .child(s.at((180., 131., 180., 18.)).child(s.text("4539 1488 0343 6467", 11.5, theme.ink)))
        .child(
            s.at((18., 170., 120., 24.))
                .rounded(s.px(7.))
                .bg(theme.accent)
                .flex()
                .items_center()
                .justify_center()
                .child(s.text(t!("Check in"), 11., theme.on_accent)),
        );
    let pointer = s.along(&[
        (0., (540., 240.)),
        (1.35, CORNER),
        (2.25, END),
        (2.95, RED.0),
        (3.5, RED.1),
        (4.2, HIDDEN.0),
        (4.75, HIDDEN.1),
        (5.6, COPY),
        (6.4, COPY),
    ]);
    let there = s.there(BEGUN, DONE + 0.3);
    let part = chosen(s, (CORNER, 1.4), (END, 2.25), pointer);

    let drawn = |(from, to): ((f32, f32), (f32, f32)), begins: f32, ends: f32| {
        let end = if s.is_past(ends) { to } else { (pointer.0.min(to.0), pointer.1.min(to.1)) };
        s.is_past(begins).then(|| spanned(from, end))
    };
    let red = drawn(RED, 2.95, 3.5)
        .map(|area| s.at(area).rounded(s.px(5.)).border(s.px(2.2)).border_color(rgb(0xE5383B)));
    let blur = drawn(HIDDEN, 4.2, 4.75).map(|area| blurred(s, area));
    let tools = [
        Icon::Cursor,
        Icon::Pen,
        Icon::ArrowUpRight,
        Icon::Rectangle,
        Icon::Highlight,
        Icon::TextT,
        Icon::Blur,
    ];
    let used = |icon: Icon| match icon {
        Icon::Rectangle => s.there(2.5, 3.95),
        Icon::Blur => s.there(3.85, 5.2),
        _ => 0.,
    };
    let copied = s.press(DONE - 0.1);
    let bar = s
        .pane((196., 182., 286., 30.), s.pop(2.35) * (1. - s.way(DONE, DONE + 0.2)))
        .flex_row()
        .items_center()
        .gap(s.px(5.))
        .px(s.px(6.))
        .rounded(s.px(15.))
        .bg(theme.popover)
        .children(tools.map(|icon| {
            let on = used(icon);
            row()
                .flex_none()
                .justify_center()
                .size(s.px(22.))
                .rounded_full()
                .bg(theme.accent.opacity(on))
                .child(icon.size(s.px(13.)).text_color(mix(
                    theme.popover.blend(theme.ink2),
                    theme.on_accent,
                    on,
                )))
        }))
        .child(
            row()
                .ml_auto()
                .justify_center()
                .w(s.px(72.))
                .h(s.px(22.))
                .rounded_full()
                .bg(theme.accent.opacity(1. - 0.25 * copied))
                .child(s.text(t!("Copy"), 11., theme.on_accent).font_weight(FontWeight::MEDIUM)),
        );
    // The finished picture becomes the newest clip.
    let leaves = s.way(DONE + 0.05, DONE + 0.6);
    let whole = spanned(CORNER, END);
    let result = (leaves > 0. && leaves < 1.).then(|| {
        s.at(flight(whole, (290., 14., 24., 14.), leaves, 0.))
            .rounded(s.px(4.))
            .bg(theme.popover)
            .border(s.px(1.6))
            .border_color(theme.accent)
            .opacity(1. - 0.5 * leaves)
    });
    let island = s
        .island(150., s.there(DONE + 0.15, 7.6))
        .child(s.pocket(usize::from(s.is_past(DONE + 0.5)), &[DONE + 0.5], &[]))
        .child(s.strong(t!("Copied"), 11.5, white()))
        .child(s.text("900 × 335", 10., white().opacity(0.6)));
    s.whole()
        .child(trip)
        .children(red)
        .children(blur)
        .child(dimmed(s, part, there))
        .children(part.map(|part| frame(s, part).opacity(there)))
        .child(bar)
        .children(result)
        .child(island)
        .child(s.pointer(pointer, &[1.4, 5.65]))
        .child(s.keys(&s.shot_keys, 0.85).opacity(s.there(0.3, 1.5)))
}

/// Squares where words were.
fn blurred(s: &Stage, (left, top, width, height): Area) -> Div {
    const SIDE: f32 = 7.;
    let theme = &s.theme;
    let shade = |column: usize, line: usize| {
        let mixed = (column * 7 + line * 13 + column * column * 3) % 11;
        theme.popover.blend(theme.ink.opacity(0.08 + 0.045 * mixed as f32))
    };
    let columns = (width / SIDE).ceil() as usize;
    let lines = (height / SIDE).ceil() as usize;
    let squares = (0..lines).flat_map(|line| (0..columns).map(move |column| (column, line)));
    s.at((left, top, width, height)).overflow_hidden().children(squares.map(|(column, line)| {
        s.at((column as f32 * SIDE, line as f32 * SIDE, SIDE + 0.5, SIDE + 0.5)).bg(shade(column, line))
    }))
}

/// Words in a film, which nobody could select, become a clip.
pub fn words(s: &Stage) -> Div {
    const CORNER: (f32, f32) = (166., 60.);
    const END: (f32, f32) = (402., 150.);
    const NAME: &str = "Praça do Comércio";
    const TIMES: &str = mark!("Tram 28, every 10 minutes");
    let theme = &s.theme;
    let blue: Hsla = rgb(0x2145AC).into();
    let wall = gpui::linear_gradient(
        170.,
        gpui::linear_color_stop(rgb(0xF0CF9A), 0.),
        gpui::linear_color_stop(rgb(0xCB8C5E), 1.),
    );
    let sign = s
        .at((42., 38., 212., 68.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .rounded(s.px(5.))
        .bg(rgb(0xF6F9FE))
        .border(s.px(4.))
        .border_color(rgb(0x4A7FEE))
        .shadow_md()
        .child(s.strong(NAME, 18., blue))
        .child(s.text(text(TIMES), 11.5, blue));
    let film = s
        .window((134., 12., 300., 206.), App::Photos, t!("Walk through Lisbon"))
        .child(s.at((0., 23., 298., 158.)).bg(wall).child(sign))
        .child(
            s.at((10., 184., 278., 16.))
                .flex()
                .items_center()
                .gap(s.px(8.))
                .child(Icon::Play.size(s.px(11.)).text_color(theme.ink2))
                .child(
                    div()
                        .flex_1()
                        .h(s.px(3.))
                        .rounded_full()
                        .bg(theme.line_strong)
                        .child(div().h_full().w(s.px(88.)).rounded_full().bg(theme.accent_ink)),
                )
                .child(s.text("1:12", 9.5, theme.ink3)),
        );
    let pointer = s.along(&[(0., (520., 236.)), (0.95, CORNER), (1.95, END), (3.45, (500., 240.))]);
    let there = s.there(0.5, 3.5);
    let part = chosen(s, (CORNER, 1.), (END, 1.95), pointer);
    let read = s.way(2.15, 3.);
    let light = s
        .at((CORNER.0, between(CORNER.1, END.1 - 14., read), END.0 - CORNER.0, 14.))
        .opacity(if read > 0. && read < 1. { 1. } else { 0. })
        .bg(gpui::linear_gradient(
            180.,
            gpui::linear_color_stop(theme.pin.opacity(0.), 0.),
            gpui::linear_color_stop(theme.pin.opacity(0.65), 1.),
        ));
    let clip = s
        .pane((330., 156., 236., 62.), s.pop(3.35))
        .flex_row()
        .items_center()
        .gap(s.px(10.))
        .px(s.px(12.))
        .child(Icon::ScanText.size(s.px(20.)).text_color(theme.accent_ink))
        .child(
            column()
                .child(s.text(NAME, 12., theme.ink).font_weight(FontWeight::MEDIUM))
                .child(s.text(text(TIMES), 11., theme.ink))
                .child(s.text(t!("Copied as text"), 9.5, theme.ink3)),
        );
    s.whole()
        .child(film)
        .child(dimmed(s, part, there))
        .children(part.map(|part| frame(s, part).opacity(there)))
        .child(light)
        .child(clip)
        .child(s.pointer(pointer, &[1.]))
}

/// A clip stays in sight while the windows behind it change.
pub fn keep(s: &Stage) -> Div {
    const WINDOW: Area = (56., 14., 344., 204.);
    const CODE: &str = "K7Q2MX";
    let theme = &s.theme;
    let change = s.way(2.3, 2.75);
    let mail = s
        .window((WINDOW.0 - 26. * change, WINDOW.1, WINDOW.2, WINDOW.3), App::Mail, t!("Your booking"))
        .opacity(1. - change)
        .child(s.at((18., 34., 300., 22.)).child(s.strong(t!("Thank you, Mara"), 15., theme.ink)))
        .child(s.at((18., 64., 260., 4.)).child(s.gray(250.)))
        .child(s.at((18., 76., 260., 4.)).child(s.gray(214.)))
        .child(s.at((18., 98., 200., 14.)).child(s.text(t!("Booking code"), 10., theme.ink3)))
        .child(
            s.at((18., 113., 200., 22.))
                .flex()
                .items_center()
                .child(s.selected(s.strong(CODE, 14., theme.ink), 1.)),
        )
        .child(s.at((18., 148., 260., 4.)).child(s.gray(236.)))
        .child(s.at((18., 160., 260., 4.)).child(s.gray(120.)));
    let typed = s.typed(CODE, 3.4, 4.4);
    let pressed = s.press(5.);
    let check_in = s
        .window((WINDOW.0 + 26. * (1. - change), WINDOW.1, WINDOW.2, WINDOW.3), App::Browser, t!("Check in"))
        .opacity(change)
        .child(s.at((18., 34., 300., 22.)).child(s.strong(t!("Check in"), 15., theme.ink)))
        .child(s.at((18., 66., 200., 14.)).child(s.text(t!("Booking code"), 10., theme.ink3)))
        .child(
            s.at((18., 82., 190., 30.))
                .flex()
                .items_center()
                .px(s.px(10.))
                .rounded(s.px(7.))
                .bg(theme.field)
                .border(s.px(1.4))
                .border_color(theme.accent_ink)
                .child(s.text(typed.to_owned(), 13., theme.ink))
                .child(s.caret(15.)),
        )
        .child(
            s.at((18., 124., 90., 27.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(s.px(7.))
                .bg(theme.accent.opacity(1. - 0.3 * pressed))
                .child(s.text(t!("Go on"), 11., theme.on_accent)),
        )
        .child(
            s.at((120., 124., 200., 27.))
                .flex()
                .items_center()
                .gap(s.px(6.))
                .opacity(s.pop(5.15))
                .child(Icon::Check.size(s.px(14.)).text_color(theme.accent_ink))
                .child(s.text(t!("Seat 14A, by the window"), 11., theme.ink)),
        );
    let shown = s.pop(1.2);
    let card = s
        .at((376., between(52., 40., shown), 176., 74.))
        .opacity(shown)
        .rounded(s.px(5.))
        .bg(theme.popover)
        .shadow_lg()
        .child(
            s.at((4., 4., 168., 66.))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .border(s.px(1.4))
                .border_dashed()
                .border_color(theme.pin)
                .child(s.strong(CODE, 21., theme.ink)),
        );
    s.whole()
        .child(mail)
        .child(check_in)
        .child(card)
        .child(s.keys("secondary-shift-p", 1.05))
        .child(s.held_keys("enter", &[5.]))
}

/// The island asks one question, and says once that something was left out.
pub fn island(s: &Stage) -> Div {
    const SITE: &str = "visit-lisboa.example";
    const CHOSEN: f32 = 2.55;
    const PASTES: [f32; 2] = [5.2, 6.];
    let places = [
        t!("Tram 28 from Martim Moniz"),
        t!("Custard tarts, best before ten"),
        t!("Sunset at Miradouro da Graça"),
    ];
    let theme = &s.theme;
    let folder = theme.group(GroupColor::Orange);
    let copied = s.way(0.35, 0.7) * (1. - s.way(1.2, 1.6));
    let later = s.way(4.1, 4.45);
    let page = s
        .window((92., 58., 420., 160.), App::Browser, t!("Lisbon in a week"))
        .child(
            s.at((14., 34., 390., 24.))
                .flex()
                .items_center()
                .px(s.px(10.))
                .rounded(s.px(12.))
                .bg(theme.field)
                .child(s.selected(s.text(SITE, 11.5, theme.ink), copied)),
        )
        .child(s.at((14., 70., 120., 72.)).child(s.beach((120., 72.), 6.)))
        .children(
            [(76., 210.), (90., 236.), (104., 180.), (118., 222.)]
                .map(|(top, width)| s.at((150., top, width, 4.)).child(s.gray(width))),
        );
    let pasted = PASTES.iter().filter(|paste| s.is_past(**paste)).count();
    let note = s.window((92., 58., 420., 160.), App::Notes, t!("Day one")).opacity(later).children(
        (0..=pasted).map(|index| {
            let shown = index.checked_sub(1).map_or(1., |paste| s.way(PASTES[paste], PASTES[paste] + 0.15));
            s.at((20., 42. + 27. * index as f32, 300., 18.))
                .flex()
                .items_center()
                .gap(s.px(7.))
                .opacity(shown)
                .child(div().size(s.px(4.)).rounded_full().bg(theme.pin))
                .child(s.text(places[index], 11.5, theme.ink))
        }),
    );
    let pointer = s.along(&[
        (0., (430., 236.)),
        (0.9, (430., 200.)),
        (CHOSEN - 0.05, (346., 26.)),
        (CHOSEN + 0.15, (346., 26.)),
        (CHOSEN + 0.7, (420., 238.)),
    ]);
    let asks = s.there(0.95, CHOSEN + 0.35);
    let question = s
        .island(258., asks)
        .child(s.app(App::Browser, 18.))
        .child(s.strong(SITE, 11., white()))
        .child(s.chip(folder, t!("Lisbon?"), s.pop(CHOSEN)).ml_auto())
        .child(s.pocket(1, &[1.15], &[]));
    let answer = s
        .island(132., s.there(CHOSEN + 0.3, 4.1))
        .child(s.folder(folder, 18., s.shake(CHOSEN + 0.4).max(0.)))
        .child(s.strong(t!("In Lisbon"), 11.5, white()))
        .child(div().flex_1())
        .child(Icon::Check.size(s.px(14.)).text_color(rgb(0x55CFA7)));
    let left = PASTES.len() - pasted;
    let next = s
        .island(262., s.there(4.4, 6.9))
        .child(s.pocket(left, &[], &PASTES))
        .child(s.strong(t!("{number} left", number = left), 11.5, white()))
        .children(places.get(pasted + 1).map(|next| {
            s.text(t!("Next: {clip}", clip = next), 10., white().opacity(0.6)).flex_1().min_w_0().truncate()
        }));
    s.whole()
        .child(page)
        .child(note)
        .child(question)
        .child(answer)
        .child(next)
        .child(s.pointer(pointer, &[CHOSEN]))
        .child(s.keys("secondary-c", 0.8))
        .child(s.held_keys("secondary-v", &PASTES))
}
