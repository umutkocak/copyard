//! Drawings about finding a clip again.

use copyard_core::{GroupColor, lang::text, mark, t};
use gpui::{Div, Hsla, ParentElement, Styled, div, prelude::FluentBuilder, white};

use super::stage::{App, Area, CARD, Stage, flight, mix};
use crate::{
    phrase::quoted,
    ui::{Icon, column, row},
};

/// The pane of the drawings that show nothing but the list.
const LIST: Area = (142., 8., 320., 210.);
/// The space between two clips.
const GAP: f32 = 4.;

const ADDRESS: &str = "Rua Augusta 24, Lisboa";
const TRAM: &str = "visit-lisboa.example/tram-28";
const PACKING: &str = mark!("Passports, chargers, sun cream");
const SEAT: &str = mark!("Seat 14A, by the window");

/// The clips below the search.
fn clips(s: &Stage) -> Div {
    column().flex_1().min_h_0().overflow_hidden().px(s.px(6.))
}

fn stays(s: &Stage, shown: f32, clip: Div) -> Div {
    s.folded(CARD, GAP, shown, clip)
}

/// The colour behind what was searched for.
fn mark(s: &Stage, chosen: f32) -> Hsla {
    if chosen > 0.5 { white().opacity(0.3) } else { s.theme.mark }
}

/// An address goes from the history into a letter.
pub fn open(s: &Stage) -> Div {
    let theme = &s.theme;
    let line = |top: f32, name: &'static str, words: &'static str| {
        s.at((16., top, 404., 26.))
            .flex()
            .items_center()
            .border_b_1()
            .border_color(theme.line)
            .child(s.text(name, 10.5, theme.ink3).w(s.px(52.)))
            .child(s.text(words, 11.5, theme.ink))
    };
    let shown = s.there(1.05, 3.4);
    let pasted = s.is_past(3.4).then(|| s.selected(s.text(ADDRESS, 13., theme.ink), 1. - s.way(4.2, 5.2)));
    let mail = s
        .window((84., 12., 436., 206.), App::Mail, t!("New message"))
        .child(line(26., t!("To", in "an email"), "Mara Lindt"))
        .child(line(54., t!("Subject"), t!("Our flat in Lisbon")))
        .child(
            s.at((16., 94., 404., 20.))
                .flex()
                .items_center()
                .gap(s.px(3.5))
                .child(s.text(t!("The flat is at"), 13., theme.ink))
                .children(pasted)
                .when(shown < 0.5, |line| line.child(s.caret(15.))),
        );
    let typed = s.typed("rua", 1.75, 2.2);
    let (others, chosen) = (1. - s.way(2.2, 2.45), s.way(2.2, 2.35));
    let address = s.marked_title(ADDRESS, typed, chosen, mark(s, chosen));
    let panel = s.pane((206., 54., 268., 164.), shown).child(s.search(typed)).child(
        clips(s)
            .child(stays(
                s,
                others,
                s.clip(
                    App::Browser,
                    s.title(TRAM, 1. - chosen),
                    t!("Link"),
                    t!("{minutes} min", minutes = 2),
                    1. - chosen,
                ),
            ))
            .child(stays(
                s,
                1.,
                s.clip(App::Browser, address, t!("Text"), t!("{hours} h", hours = 1), chosen),
            ))
            .child(stays(
                s,
                others,
                s.clip(App::Notes, s.title(text(PACKING), 0.), t!("Text"), t!("{hours} h", hours = 3), 0.),
            )),
    );
    s.whole().child(mail).child(panel).child(s.keys(&s.open_keys, 1.)).child(s.keys("enter", 3.2))
}

/// Two sentences, and what stays in the list after each of them.
pub fn ask(s: &Stage) -> Div {
    const LINKS: &str = mark!("links from yesterday");
    const PICTURES: &str = mark!("pictures from Chrome");
    let typed = match s.time {
        time if time < 3.7 => s.typed(text(LINKS), 0.5, 1.6),
        time if time < 4. => "",
        _ => s.typed(text(PICTURES), 4., 5.1),
    };
    let (links, pictures) = (s.there(1.75, 3.85), s.pop(5.25));
    let answer = links.max(pictures);
    let asked = text(if pictures > 0. { PICTURES } else { LINKS });
    let quiet = t!("Nothing contains {typed}.", typed = quoted(asked));
    let loud = if pictures > 0. {
        t!("This is the only image from Chrome.")
    } else {
        t!("These are links from yesterday.")
    };
    let banner = s.banner(Icon::Sparkle, &quiet, loud);
    let picture = s
        .tile(App::Browser, 46., pictures)
        .child(s.beach((62., 34.), 4.))
        .child(s.text("1280 × 800", 10., s.quiet(pictures)))
        .child(s.text(t!("Today"), 9.5, s.quiet(pictures)).ml_auto());
    let link = |words: &'static str, app: App, when: &'static str, chosen: f32| {
        s.clip(app, s.title(words, chosen), t!("Link"), when, chosen)
    };
    let seat = s.clip(App::Mail, s.title(text(SEAT), 0.), t!("Text"), t!("Today"), 0.);
    s.whole().child(
        s.pane(LIST, 1.).child(s.search(typed)).child(
            clips(s)
                .child(s.folded(34., 6., answer, banner))
                .child(stays(s, 1. - answer, seat))
                .child(s.folded(46., GAP, 1. - links, picture))
                .child(stays(s, 1. - pictures, link(TRAM, App::Browser, t!("Yesterday"), links)))
                .child(stays(
                    s,
                    1. - pictures,
                    link("hotel-miradouro.example", App::Notes, t!("Yesterday"), 0.),
                )),
        ),
    )
}

/// From the one clip that is easy to find to its neighbour.
pub fn around(s: &Stage) -> Div {
    let booking = t!("Booking code {code}", code = "K7Q2MX");
    let typed = if s.is_past(2.05) { "" } else { s.typed("K7Q2", 0.45, 0.95) };
    let (others, near) = (1. - s.way(1., 1.25), s.pop(2.05));
    let moved = s.way(3.7, 3.85);
    let chosen = s.way(1., 1.15) * (1. - moved);
    let code = s.marked_title(&booking, typed, chosen, mark(s, chosen));
    let ring = s.theme.pin.opacity(near);
    let banner = s.banner(Icon::History, "", t!("Copied around this clip"));
    let neighbour = |words: &'static str, when: &'static str, chosen: f32| {
        stays(s, near, s.clip(App::Browser, s.title(words, chosen), t!("Text"), when, chosen))
    };
    let other = |words: &'static str, app: App, kind: &'static str| {
        stays(s, others, s.clip(app, s.title(words, 0.), kind, t!("Today"), 0.))
    };
    let panel = s.pane(LIST, 1.).child(s.search(typed)).child(
        clips(s)
            .child(s.folded(34., 6., near, banner))
            .child(other(text(PACKING), App::Notes, t!("Text")))
            .child(neighbour(t!("Check-in from 15:00"), "14:31", 0.))
            .child(stays(
                s,
                1.,
                s.clip(App::Mail, code, t!("Text"), "14:30", chosen).border(s.px(1.6)).border_color(ring),
            ))
            .child(neighbour("Hotel Miradouro, Rua da Graça 12", "14:29", moved))
            .child(other(TRAM, App::Browser, t!("Link"))),
    );
    s.whole().child(panel).child(s.keys("alt-enter", 2.)).child(s.keys("down", 3.65))
}

/// A word finds another one that means the same.
pub fn meaning(s: &Stage) -> Div {
    let word = t!("vacation");
    let theme = &s.theme;
    let typed = s.typed(word, 0.6, 1.3);
    let found = s.pop(1.65);
    let others = 1. - s.way(1.3, 1.55);
    let other = |words: &'static str, app: App, kind: &'static str| {
        stays(s, others, s.clip(app, s.title(words, 0.), kind, t!("Today"), 0.))
    };
    // The two words get the same colour.
    let same = theme.pin.opacity(0.5 * s.way(2., 2.4));
    let holiday = s.marked_title(t!("Holiday in Lisbon, 14 to 21 March"), t!("Holiday"), 0., same);
    let panel = s.pane(LIST, 1.).child(s.marked_search(typed, same)).child(
        clips(s)
            .child(s.folded(
                34.,
                6.,
                found,
                s.banner(
                    Icon::Sparkle,
                    &t!("Nothing contains {typed}.", typed = quoted(word)),
                    t!("This could be about it."),
                ),
            ))
            .child(stays(s, found, s.clip(App::Notes, holiday, t!("Text"), t!("Yesterday"), 0.)))
            .child(other(TRAM, App::Browser, t!("Link")))
            .child(other(text(SEAT), App::Mail, t!("Text")))
            .child(other(text(PACKING), App::Notes, t!("Text"))),
    );
    s.whole().child(panel)
}

/// The panel becomes the menu, a digit pastes, and it becomes the panel again.
pub fn views(s: &Stage) -> Div {
    const PANEL: Area = (190., 32., 212., 186.);
    const MENU: Area = (204., 6., 196., 214.);
    let theme = &s.theme;
    let menu = s.way(1.75, 2.05) * (1. - s.way(5.35, 5.65));
    let side = 1. - (menu * 1.8).min(1.);
    let folders = [
        (GroupColor::Orange, t!("Lisbon")),
        (GroupColor::Blue, t!("Work")),
        (GroupColor::Green, t!("Recipes")),
    ];
    let place = |icon: Div, name: &'static str, height: f32| {
        row()
            .flex_none()
            .h(s.px(height))
            .px(s.px(8.))
            .gap(s.px(7.))
            .child(icon)
            .child(s.text(name, 11., theme.ink))
    };
    let folder = |color, size: f32| s.folder(theme.group(color), size, 0.);

    let kinds = s
        .pane((210., 5., 172., 21.), side)
        .flex_row()
        .items_center()
        .justify_between()
        .px(s.px(12.))
        .rounded(s.px(10.5))
        .children(
            [t!("All"), t!("Text"), t!("Links"), t!("Images")].map(|kind| s.text(kind, 9.5, theme.ink2)),
        );
    let tree = s
        .pane((84. + 40. * (1. - side), 32., 100., 186.), side)
        .p(s.px(6.))
        .child(
            place(row().child(Icon::History.size(s.px(13.)).text_color(theme.ink2)), t!("Latest"), 24.)
                .rounded(s.px(7.))
                .bg(theme.field),
        )
        .child(place(row().child(Icon::PinFilled.size(s.px(13.)).text_color(theme.pin)), t!("Pinned"), 24.))
        .child(s.text(t!("Folders"), 9.5, theme.ink3).pl(s.px(8.)).pt(s.px(9.)).pb(s.px(3.)))
        .children(folders.map(|(color, name)| place(folder(color, 13.), name, 24.)));
    let details = s
        .pane((408. - 40. * (1. - side), 32., 112., 186.), side)
        .p(s.px(9.))
        .gap(s.px(8.))
        .child(s.strong(t!("Text"), 11., theme.ink))
        .child(
            column()
                .p(s.px(7.))
                .gap(s.px(2.))
                .rounded(s.px(7.))
                .bg(s.card())
                .child(s.text("Rua Augusta 24", 10., theme.ink))
                .child(s.text("Lisboa", 10., theme.ink)),
        )
        .child(row().justify_center().h(s.px(23.)).rounded(s.px(7.)).bg(theme.accent).child(s.text(
            t!("Paste"),
            10.5,
            theme.on_accent,
        )))
        .child(s.gray(70.))
        .child(s.gray(52.));

    let list = column().absolute().inset_0().opacity(1. - menu).child(s.search("")).child(
        clips(s)
            .child(stays(s, 1., s.clip(App::Browser, s.title(ADDRESS, 1.), t!("Text"), "", 1.)))
            .child(stays(s, 1., s.clip(App::Mail, s.title(text(SEAT), 0.), t!("Text"), "", 0.)))
            .child(stays(
                s,
                1.,
                s.clip(App::Notes, s.title(t!("Passports, chargers"), 0.), t!("Text"), "", 0.),
            )),
    );
    let pasted = s.press(3.75).max(s.there(3.75, 4.5));
    let numbered = [
        (App::Browser, ADDRESS),
        (App::Mail, text(SEAT)),
        (App::Notes, t!("Passports, chargers")),
        (App::Browser, "visit-lisboa.example"),
    ];
    let lines = numbered.into_iter().enumerate().map(|(index, (app, words))| {
        let chosen = if index == 1 { pasted } else { 0. };
        let number = row()
            .flex_none()
            .justify_center()
            .size(s.px(15.))
            .rounded(s.px(4.))
            .bg(mix(theme.surface.blend(theme.field), theme.accent.blend(white().opacity(0.25)), chosen))
            .child(s.text((index + 1).to_string(), 9.5, s.loud(chosen)));
        row()
            .flex_none()
            .h(s.px(25.))
            .px(s.px(7.))
            .gap(s.px(7.))
            .rounded(s.px(7.))
            .bg(theme.accent.opacity(chosen))
            .child(s.app(app, 14.))
            .child(number)
            .child(s.text(words, 11., s.loud(chosen)))
    });
    let next = |color, name| {
        place(folder(color, 14.), name, 25.)
            .child(Icon::ChevronRight.size(s.px(10.)).ml_auto().text_color(theme.ink3))
    };
    let small = column()
        .absolute()
        .inset_0()
        .px(s.px(5.))
        .opacity(menu)
        .child(s.search(""))
        .children(lines)
        .child(div().flex_none().h(s.px(1.)).mx(s.px(6.)).my(s.px(5.)).bg(theme.line))
        .child(next(GroupColor::Orange, t!("Lisbon")))
        .child(next(GroupColor::Blue, t!("Work")));
    let middle = s.pane(flight(PANEL, MENU, menu, 0.), 1.).overflow_hidden().child(list).child(small);
    s.whole()
        .child(kinds)
        .child(tree)
        .child(details)
        .child(middle)
        .child(s.keys("secondary-b", 1.7))
        .child(s.keys("2", 3.75))
        .child(s.keys("secondary-b", 5.3))
}
