//! Drawings about folders, about what stays private, and about other programs.

use copyard_core::{GroupColor, lang::text, mark, t};
use gpui::{Div, FontWeight, Hsla, ParentElement, Styled, div, prelude::FluentBuilder, rgb, white};

use super::stage::{App, Area, BAR, CARD, Stage, flight, mix};
use crate::ui::{Icon, column, row};

const TRAM: &str = mark!("Tram 28 from Martim Moniz");
const SUNSET: &str = mark!("Sunset at Miradouro da Graça");
const SEAT: &str = mark!("Seat 14A, by the window");
const HOTEL: &str = mark!("Hotel Miradouro, breakfast until 10:30");

/// Two clips are put into a folder by hand, and the third one finds the way by itself.
pub fn folders(s: &Stage) -> Div {
    const FILED: [f32; 3] = [0.9, 1.8, 4.25];
    const FLIGHT: f32 = 0.42;
    const ARRIVES: f32 = 2.75;
    let theme = &s.theme;
    let lisbon = theme.group(GroupColor::Orange);
    let arrived = FILED.map(|at| at + FLIGHT);
    let count = 4 + arrived.iter().filter(|at| s.is_past(**at)).count();
    let open = arrived.iter().map(|at| s.shake(at - 0.12).max(0.)).fold(0., f32::max);
    let near = FILED.iter().map(|at| s.there(at - 0.2, at + 0.8)).fold(0., f32::max);
    let place = |color: GroupColor, name: &'static str, count: usize, open: f32| {
        row()
            .flex_none()
            .h(s.px(27.))
            .px(s.px(8.))
            .gap(s.px(8.))
            .rounded(s.px(7.))
            .child(s.folder(theme.group(color), 16., open))
            .child(s.text(name, 11.5, theme.ink))
            .child(s.text(count.to_string(), 10., theme.ink3).ml_auto())
    };
    let tree = s
        .pane((44., 12., 150., 206.), 1.)
        .p(s.px(6.))
        .child(s.strong(t!("Folders"), 10., theme.ink2).px(s.px(8.)).pt(s.px(5.)).pb(s.px(5.)))
        .child(place(GroupColor::Orange, t!("Lisbon"), count, open).bg(lisbon.opacity(0.2 * near)))
        .child(place(GroupColor::Blue, t!("Work"), 12, 0.))
        .child(place(GroupColor::Green, t!("Recipes"), 6, 0.))
        .child(place(GroupColor::Violet, t!("Invoices"), 9, 0.));

    let new = s.pop(ARRIVES);
    // The places of the two older clips move down when the new one comes.
    let top = |index: usize| 49. + 41. * index as f32;
    let filed = |index: usize| {
        row()
            .gap(s.px(4.))
            .opacity(s.pop(FILED[index]))
            .child(div().size(s.px(6.)).rounded_full().bg(lisbon))
            .child(s.text(t!("Lisbon"), 9.5, s.quiet(0.)))
    };
    let clip = |app: App, words: &'static str, minutes: u32, index: usize| {
        let title = s.title(words, 0.);
        let note = row().gap(s.px(8.)).child(s.text(t!("Text"), 9.5, s.quiet(0.))).child(filed(index));
        s.tile(app, CARD, 0.).child(column().flex_1().child(title).child(note)).child(s.text(
            t!("{minutes} min", minutes),
            9.5,
            s.quiet(0.),
        ))
    };
    let accepted = s.press(4.2).max(s.way(4.2, 4.4));
    let suggestion = row()
        .flex_none()
        .h(s.px(20.))
        .px(s.px(8.))
        .gap(s.px(4.))
        .rounded_full()
        .border_1()
        .border_dashed()
        .border_color(theme.pin)
        .bg(theme.pin.opacity(0.12 + 0.3 * accepted))
        .opacity(s.there(3.05, 4.6))
        .child(Icon::SparkleSmall.size(s.px(11.)).text_color(theme.pin))
        .child(s.text(t!("Lisbon"), 10.5, theme.ink).font_weight(FontWeight::MEDIUM));
    let hotel = s
        .tile(App::Browser, CARD, 0.)
        .child(
            column()
                .flex_1()
                .child(s.title(text(HOTEL), 0.))
                .child(row().gap(s.px(8.)).child(s.text(t!("Text"), 9.5, s.quiet(0.))).child(filed(2))),
        )
        .child(suggestion);
    let list = s.pane((202., 12., 358., 206.), 1.).child(s.search("")).child(
        column()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .px(s.px(6.))
            .child(s.folded(CARD, 4., new, hotel))
            .child(s.folded(CARD, 4., 1., clip(App::Browser, text(TRAM), 2, 0)))
            .child(s.folded(CARD, 4., 1., clip(App::Browser, text(SUNSET), 4, 1)))
            .child(s.folded(
                CARD,
                4.,
                1.,
                s.clip(
                    App::Mail,
                    s.title(t!("Quarterly numbers"), 0.),
                    t!("Text"),
                    t!("{hours} h", hours = 1),
                    0.,
                ),
            )),
    );
    let flying = (0..3).filter(|index| s.is_past(FILED[*index]) && !s.is_past(arrived[*index]));
    let flying = flying.map(|index| {
        let line = if index == 2 { 0 } else { index };
        let share = s.way(FILED[index], arrived[index]);
        let area = flight((216., top(line), 170., 22.), (58., 44., 18., 14.), share, 26.);
        s.flying(area, text([TRAM, SUNSET, HOTEL][index]), lisbon).opacity(1. - 0.35 * share)
    });
    let pointer =
        s.along(&[(0., (470., 238.)), (3., (470., 238.)), (4.15, (512., 62.)), (5.4, (530., 236.))]);
    s.whole().child(tree).child(list).children(flying).child(s.pointer(pointer, &[4.2]).opacity(s.pop(2.9)))
}

/// Two lanes from a copy through a rule into a folder.
pub fn rules(s: &Stage) -> Div {
    let theme = &s.theme;
    let lane = |top: f32,
                begins: f32,
                clip: (App, &'static str),
                rule: Div,
                folder: (GroupColor, &'static str, usize)| {
        let color = theme.group(folder.0);
        let arrived = begins + 1.1;
        let way = s.way(begins, arrived);
        let filed = row()
            .gap(s.px(4.))
            .opacity(s.pop(arrived))
            .child(div().size(s.px(6.)).rounded_full().bg(color))
            .child(s.text(folder.1, 9.5, s.quiet(0.)));
        let copy = s.at((26., top + 18., 178., CARD)).opacity(s.pop(begins - 0.45)).child(
            s.tile(clip.0, CARD, 0.).child(
                column()
                    .flex_1()
                    .child(s.title(clip.1, 0.))
                    .child(row().gap(s.px(8.)).child(s.text(t!("Text"), 9.5, s.quiet(0.))).child(filed)),
            ),
        );
        // It goes behind the rule and comes out on the other side.
        let through = (way > 0. && way < 1.).then(|| {
            let area = flight((52., top + 24., 146., 22.), (478., top + 23., 22., 14.), way, 0.);
            s.flying(area, clip.1, color)
        });
        let sewn = s.way(begins + 0.25, begins + 0.85);
        let plate = s
            .pane((220., top, 176., 74.), 1.)
            .justify_center()
            .px(s.px(16.))
            .gap(s.px(4.))
            .child(s.text(t!("A rule"), 9.5, theme.ink3))
            .child(rule);
        let edge =
            [(226., top + 6.), (390., top + 6.), (390., top + 68.), (226., top + 68.), (226., top + 6.)];
        let count = folder.2 + usize::from(s.is_past(arrived));
        let target = s
            .at((470., top + 6., 100., 66.))
            .flex()
            .flex_col()
            .child(s.folder(color, 38., s.shake(arrived - 0.12).max(0.)))
            .child(row().gap(s.px(6.)).child(s.strong(folder.1, 11.5, theme.ink)).child(s.text(
                count.to_string(),
                10.5,
                theme.ink3,
            )));
        s.whole().child(target).child(copy).children(through).child(plate).child(s.seam(&edge, sewn))
    };
    // The value looks different, so the words before and after its place stand on their own.
    let condition = |icon: Option<App>, words: &'static str, value: &'static str| {
        let (before, rest) = words.split_once('{').unwrap_or((words, ""));
        let after = rest.split_once('}').map_or("", |(_, after)| after);
        let part = |words: &'static str| {
            let words = words.trim();
            (!words.is_empty()).then(|| s.text(words, 11.5, theme.ink2))
        };
        row()
            .gap(s.px(6.))
            .children(part(before))
            .children(icon.map(|app| s.app(app, 15.)))
            .child(s.strong(value, 11.5, theme.ink))
            .children(part(after))
    };
    s.whole()
        .child(lane(
            22.,
            0.6,
            (App::Mail, t!("Agenda for Monday")),
            condition(Some(App::Mail), t!("Copied in {app}"), t!("Mail")),
            (GroupColor::Blue, t!("Work"), 12),
        ))
        .child(lane(
            126.,
            2.6,
            (App::Browser, t!("Invoice 2026-118")),
            condition(None, t!("Contains {word}"), t!("invoice")),
            (GroupColor::Violet, t!("Invoices"), 9),
        ))
}

/// A password is covered at once, and gone after a day if the user wants that.
pub fn passwords(s: &Stage) -> Div {
    const SECRET: &str = "hT7#pl0v-Wq2";
    const GONE: f32 = 4.6;
    let theme = &s.theme;
    let covered = s.way(1., 1.35);
    let gone = s.way(GONE, GONE + 0.35);
    let hours = (24. * s.way(2.2, GONE - 0.2)).round() as u32;
    let since = |copied: u32| match copied + hours {
        0 => t!("now").to_owned(),
        hours if hours <= 24 => t!("{hours} h", hours),
        _ => t!("Yesterday").to_owned(),
    };
    // One letter after the other becomes a dot.
    let dots = (covered * SECRET.len() as f32).round() as usize;
    let words = row().child(s.title("•".repeat(dots), 0.)).child(s.code(&SECRET[dots..], 11.5, theme.ink));
    let left = 1. - s.way(2.2, GONE - 0.2);
    let secret = div()
        .relative()
        .child(
            s.tile(App::Browser, 44., 0.)
                .child(
                    column().flex_1().child(words).child(
                        row()
                            .gap(s.px(4.))
                            .opacity(covered)
                            .child(Icon::Lock.size(s.px(10.)).text_color(theme.pin))
                            .child(s.text(t!("Password or key"), 9.5, s.quiet(0.))),
                    ),
                )
                .child(s.text(since(0), 9.5, s.quiet(0.))),
        )
        .child(s.at((9., 40., 290. * left, 2.)).rounded_full().bg(theme.pin).opacity(covered));
    let other = |app: App, words: &'static str, copied: u32| {
        s.folded(CARD, 4., 1., s.clip(app, s.title(words, 0.), t!("Text"), since(copied), 0.))
    };
    let erased = s
        .at((142., 196., 320., 18.))
        .flex()
        .justify_center()
        .opacity(s.pop(GONE + 0.3))
        .child(s.text(t!("Erased after a day"), 10.5, theme.ink3));
    let panel = s.pane((142., 12., 320., 206.), 1.).child(s.search("")).child(
        column()
            .flex_1()
            .min_h_0()
            .overflow_hidden()
            .px(s.px(6.))
            .child(s.folded(44., 4., s.pop(0.35) * (1. - gone), secret))
            .child(other(App::Mail, text(SEAT), 1))
            .child(other(App::Browser, text(TRAM), 3)),
    );
    s.whole().child(panel).child(erased)
}

/// Two screens in the same meeting.
pub fn unseen(s: &Stage) -> Div {
    let theme = &s.theme;
    let shown = s.pop(1.1);
    let screen = |left: f32, name: &'static str, mine: bool| {
        let panel = s
            .pane((118., 24., 108., 104.), shown)
            .child(
                row()
                    .h(s.px(20.))
                    .px(s.px(7.))
                    .gap(s.px(5.))
                    .child(Icon::Search.size(s.px(9.)).text_color(theme.ink3))
                    .child(s.gray(38.)),
            )
            .children([1., 0., 0.].map(|chosen| {
                row()
                    .flex_none()
                    .h(s.px(23.))
                    .mx(s.px(5.))
                    .mb(s.px(3.))
                    .px(s.px(6.))
                    .gap(s.px(6.))
                    .rounded(s.px(5.))
                    .bg(mix(s.card(), theme.accent, chosen))
                    .child(s.app(App::Mail, 11.))
                    .child(s.gray(54.).bg(s.loud(chosen).opacity(0.5)))
            }));
        let slide = s
            .at((16., 18., 208., 118.))
            .rounded(s.px(5.))
            .bg(theme.popover)
            .shadow_sm()
            .child(s.at((14., 12., 100., 20.)).child(s.strong(t!("Our trip"), 13., theme.ink)))
            .child(s.at((14., 36., 92., 66.)).child(s.beach((92., 66.), 4.)))
            .children([40., 52., 64., 76.].map(|top| s.at((118., top, 70., 4.)).child(s.gray(66.))));
        let backdrop = gpui::linear_gradient(
            150.,
            gpui::linear_color_stop(rgb(0x4A7FEE), 0.),
            gpui::linear_color_stop(rgb(0x2145AC), 1.),
        );
        s.at((left, 16., 252., 204.))
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .relative()
                    .w(s.px(250.))
                    .h(s.px(164.))
                    .rounded(s.px(9.))
                    .bg(rgb(0x14171C))
                    .shadow_md()
                    .child(
                        s.at((5., 5., 240., 154.))
                            .rounded(s.px(5.))
                            .bg(backdrop)
                            .child(slide)
                            .when(mine, |screen| screen.child(panel)),
                    ),
            )
            .child(div().w(s.px(26.)).h(s.px(9.)).bg(rgb(0x3A424E)))
            .child(
                row()
                    .gap(s.px(6.))
                    .pt(s.px(5.))
                    .child(
                        (if mine { Icon::Eye } else { Icon::EyeOff }).size(s.px(13.)).text_color(theme.ink2),
                    )
                    .child(s.strong(name, 11.5, theme.ink)),
            )
    };
    s.whole()
        .child(screen(36., t!("What you see"), true))
        .child(screen(318., t!("What the others see"), false))
        .child(s.keys(&s.open_keys, 1.))
}

/// An assistant looks something up in the one folder it may read.
pub fn assistant(s: &Stage) -> Div {
    const FIRST: &str = mark!("At 10:55 on Saturday, 14 March.");
    const SECOND: &str = mark!("Your seat is 14A, by the window.");
    let theme = &s.theme;
    let asks = s.pop(0.5);
    let question = s.at((18., 34., 372., 28.)).flex().justify_end().opacity(asks).child(
        row().h(s.px(28.)).px(s.px(12.)).rounded(s.px(14.)).bg(theme.accent).child(s.text(
            t!("When do we land, and where do I sit?"),
            11.5,
            theme.on_accent,
        )),
    );
    let looks = s.pop(1.4);
    let sewn = s.way(1.5, 2.4);
    let source = s
        .at((18., 74., 230., 28.))
        .flex()
        .items_center()
        .gap(s.px(8.))
        .px(s.px(8.))
        .rounded(s.px(9.))
        .bg(theme.field)
        .opacity(looks)
        .child(s.sign(18.))
        .child(s.text(t!("Looked in Copyard, folder Lisbon"), 11., theme.ink));
    let answer = s
        .at((18., 112., 320., 40.))
        .child(s.text(s.typed(text(FIRST), 2.6, 3.7).to_owned(), 13., theme.ink))
        .child(s.text(s.typed(text(SECOND), 3.75, 4.9).to_owned(), 13., theme.ink));
    let folder = |color: GroupColor, name: &'static str, allowed: bool| {
        let color = if allowed { theme.group(color) } else { theme.ink3 };
        row()
            .h(s.px(22.))
            .px(s.px(8.))
            .gap(s.px(5.))
            .rounded(s.px(7.))
            .bg(theme.field)
            .child(s.folder(color, 13., 0.))
            .child(s.text(name, 10.5, if allowed { theme.ink } else { theme.ink3 }))
            .child((if allowed { Icon::Check } else { Icon::Lock }).size(s.px(11.)).text_color(if allowed {
                theme.accent_ink
            } else {
                theme.ink3
            }))
    };
    let may = s
        .at((18., 168., 372., 24.))
        .flex()
        .items_center()
        .gap(s.px(6.))
        .child(s.text(t!("It may read"), 10., theme.ink3).pr(s.px(3.)))
        .child(folder(GroupColor::Orange, t!("Lisbon"), true))
        .child(folder(GroupColor::Blue, t!("Work"), false))
        .child(folder(GroupColor::Violet, t!("Invoices"), false));
    let window = s
        .window((98., 10., 408., 208.), App::Assistant, t!("Assistant"))
        .child(question)
        .child(source)
        .child(answer)
        .child(may);
    let thread: [(f32, f32); 2] = [(108. + 18., 10. + 105.), (108. + 230., 10. + 105.)];
    s.whole().child(window).child(s.seam(&thread, sewn).opacity(looks))
}

/// Two commands and what they answer.
pub fn terminal(s: &Stage) -> Div {
    const COPY: &str = "copyard copy 18";
    const AREA: Area = (66., 10., 472., 208.);
    let find = format!("copyard search {}", t!("lisbon"));
    let (ink, soft): (Hsla, Hsla) = (rgb(0xE8ECF1).into(), rgb(0x98A2B0).into());
    let (blue, amber): (Hsla, Hsla) = (rgb(0x82B0FF).into(), rgb(0xFFC04D).into());
    let size = 11.;
    let prompt = |typed: String, writes: bool| {
        row()
            .h(s.px(19.))
            .child(s.code("> ", size, amber).w(s.px(16.)))
            .child(s.code(typed, size, ink))
            .when(writes, |line| line.child(div().w(s.px(6.)).h(s.px(13.)).bg(ink.opacity(0.8))))
    };
    let line = |at: f32, parts: [(&'static str, f32, Hsla); 5]| {
        row()
            .h(s.px(18.))
            .opacity(s.pop(at))
            .children(parts.map(|(words, width, color)| s.code(words, size, color).w(s.px(width))))
    };
    // Only the clips are translated: the terminal speaks English everywhere.
    let results = [
        ("21", "2 min ago", "Link", "Browser", "https://visit-lisboa.example"),
        ("18", "1 h ago", "Text", "Mail", t!("Lisbon, 14 to 21 March, K7Q2MX")),
        ("12", "Yesterday", "Text", "Notes", t!("Holiday in Lisbon")),
    ];
    let results = results.into_iter().enumerate().map(|(index, (number, when, kind, app, words))| {
        let parts =
            [(number, 24., blue), (when, 74., soft), (kind, 38., soft), (app, 60., soft), (words, 220., ink)];
        line(1.95 + 0.09 * index as f32, parts)
    });
    let second = s.is_past(2.5);
    let text = column()
        .absolute()
        .left(s.px(16.))
        .top(s.px(BAR + 12.))
        .child(prompt(s.typed(&find, 0.5, 1.6).to_owned(), !s.is_past(1.9)))
        .children(results)
        .child(div().h(s.px(9.)))
        .when(second, |text| {
            text.child(prompt(s.typed(COPY, 3., 3.8).to_owned(), !s.is_past(4.2))).child(
                row().h(s.px(18.)).opacity(s.pop(4.2)).child(s.code(
                    "Clip 18 is on the clipboard.",
                    size,
                    ink,
                )),
            )
        });
    let window = s
        .at(AREA)
        .rounded(s.px(9.))
        .bg(rgb(0x12151B))
        .border_1()
        .border_color(white().opacity(0.12))
        .shadow_lg()
        .child(row().h(s.px(BAR)).px(s.px(10.)).gap(s.px(6.)).child(s.app(App::Terminal, 13.)).child(s.text(
            t!("Terminal"),
            10.5,
            soft,
        )))
        .child(text);
    s.whole().child(window)
}
