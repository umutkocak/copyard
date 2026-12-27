//! The island: its states side by side, and its movements as film strips.

use copyard_core::{
    ClipRow, Kind,
    settings::{IslandLook, IslandMode, Settings},
    store::SkipReason,
};

use super::{HasPanes, Scene};
use crate::{
    island::{
        Island,
        demo::{Film, MOMENTS, Take},
    },
    model::stack::{Stack, Then},
};

/// Long enough for every movement to be over.
const REST: u64 = 1500;

/// The lines of one clip, for the fields of a form.
const FORM: [&str; 6] =
    ["Ada Lovelace", "ada@example.com", "+44 20 7946 0958", "12 St James's Square", "London", "SW1Y 4JH"];

const LONG: &str = "Sehr geehrte Damen und Herren, anbei erhalten Sie die Rechnungsberichtigung für die \
                    Grundstücksverkehrsgenehmigungszuständigkeitsübertragungsverordnung";

impl HasPanes for Film {
    fn panes(&self) -> String {
        "[]".into()
    }

    fn is_loading(&self, _: &gpui::App) -> bool {
        Film::is_loading(self)
    }
}

pub fn scenes() -> Vec<Scene<Film>> {
    let moving: fn(&mut Settings) = |settings| {
        settings.appearance.animations = true;
        settings.island.mode = IslandMode::Always;
    };
    let floating: fn(&mut Settings) = |settings| {
        settings.appearance.animations = true;
        settings.island.mode = IslandMode::Always;
        settings.island.look = IslandLook::Floating;
    };
    let strip = Film::size(3, MOMENTS.len().div_ceil(3));
    let film = |name, prepare| Scene { name, size: strip, settings: moving, prepare };
    let in_place = |name, settings, prepare| Scene { name, size: Film::large_size(4), settings, prepare };
    vec![
        in_place("island-place-notch", moving, |film, _, cx| on_screen(film.large().with_notch(None), cx)),
        in_place("island-place-window", moving, |film, _, cx| on_screen(film.large(), cx)),
        in_place("island-place-mac", moving, |film, _, cx| on_screen(film.large().on_a_mac(), cx)),
        in_place("island-place-floating", floating, |film, _, cx| on_screen(film.large(), cx)),
        in_place("island-housings", moving, |film, _, cx| housings(film.large(), cx)),
        Scene {
            name: "island-notch-receipts",
            size: Film::size(3, 5),
            settings: moving,
            prepare: |film, _, cx| receipts(film.with_notch(None), cx),
        },
        Scene {
            name: "island-notch-rows",
            size: Film::size(3, 5),
            settings: moving,
            prepare: |film, _, cx| rows(film.with_notch(None), cx),
        },
        Scene {
            name: "island-notch-form",
            size: Film::size(3, 5),
            settings: moving,
            prepare: |film, _, cx| form(film.with_notch(None), cx),
        },
        Scene {
            name: "island-receipts",
            size: Film::size(3, 5),
            settings: moving,
            prepare: |film, _, cx| receipts(film, cx),
        },
        Scene {
            name: "island-white",
            size: Film::size(3, 5),
            settings: moving,
            prepare: |film, _, cx| receipts(film.on_white(), cx),
        },
        Scene {
            name: "island-rows",
            size: Film::size(3, 5),
            settings: moving,
            prepare: |film, _, cx| rows(film, cx),
        },
        Scene {
            name: "island-form",
            size: Film::size(3, 5),
            settings: moving,
            prepare: |film, _, cx| form(film, cx),
        },
        film("island-film-steps", |film, _, cx| {
            film.strip(
                |island, take, cx| {
                    island.demo_parts(take, &FORM, |stack| forward(stack, 2), false, cx);
                    island.demo_wait(REST);
                    island.demo_parts(take, &FORM, |stack| forward(stack, 2), true, cx);
                },
                cx,
            );
        }),
        film("island-film-next", |film, _, cx| {
            film.strip(
                |island, take, cx| {
                    island.demo_parts(take, &FORM, |stack| forward(stack, 2), true, cx);
                    island.demo_wait(REST);
                    island.demo_parts(take, &FORM, |stack| forward(stack, 3), true, cx);
                },
                cx,
            );
        }),
        film("island-film-question", |film, _, cx| {
            film.strip(|island, take, cx| island.demo_question(take, cx), cx);
        }),
        film("island-film-arrive", |film, _, cx| {
            film.strip(|island, take, cx| island.demo_copy(&take.row(Kind::Link), true, cx), cx);
        }),
        film("island-film-picture", |film, _, cx| {
            film.strip(|island, take, cx| island.demo_copy(&take.row(Kind::Image), true, cx), cx);
        }),
        film("island-film-roll", |film, _, cx| {
            film.strip(
                |island, take, cx| {
                    island.demo_copy(&take.row(Kind::Link), true, cx);
                    island.demo_wait(REST);
                    island.demo_copy(&take.text("Galata Tower, Bereketzade"), true, cx);
                },
                cx,
            );
        }),
        film("island-film-open", |film, _, cx| {
            film.strip(
                |island, take, cx| {
                    island.demo_copy(&take.row(Kind::Link), true, cx);
                    island.demo_wait(REST);
                    island.demo_open(Some("github.com"), cx);
                },
                cx,
            );
        }),
        film("island-film-file", |film, _, cx| {
            film.strip(
                |island, take, cx| {
                    island.demo_copy(&take.row(Kind::Link), true, cx);
                    island.demo_wait(REST);
                    island.demo_open(Some("github.com"), cx);
                    island.demo_wait(REST);
                    island.demo_file(cx);
                },
                cx,
            );
        }),
        film("island-film-stack", |film, _, cx| {
            film.strip(
                |island, take, cx| {
                    island.demo_stack(take, 1, 0, cx);
                    island.demo_wait(REST);
                    island.demo_stack(take, 2, 0, cx);
                },
                cx,
            );
        }),
        film("island-film-leave", |film, _, cx| {
            film.strip(
                |island, take, cx| {
                    island.demo_copy(&take.row(Kind::Link), true, cx);
                    island.demo_wait(REST);
                    island.demo_leave(cx);
                },
                cx,
            );
        }),
        film("island-film-notch", |film, _, cx| {
            film.with_notch(None)
                .strip(|island, take, cx| island.demo_copy(&take.row(Kind::Link), true, cx), cx);
        }),
        film("island-film-notch-open", |film, _, cx| {
            film.with_notch(None).strip(
                |island, take, cx| {
                    island.demo_copy(&take.row(Kind::Link), true, cx);
                    island.demo_wait(REST);
                    island.demo_open(Some("github.com"), cx);
                },
                cx,
            );
        }),
        film("island-film-notch-stack", |film, _, cx| {
            film.with_notch(None).strip(
                |island, take, cx| {
                    island.demo_stack(take, 5, 1, cx);
                    island.demo_wait(REST);
                    island.demo_stack(take, 5, 2, cx);
                },
                cx,
            );
        }),
        film("island-film-notch-leave", |film, _, cx| {
            film.with_notch(None).strip(
                |island, take, cx| {
                    island.demo_copy(&take.row(Kind::Link), true, cx);
                    island.demo_wait(REST);
                    island.demo_leave(cx);
                },
                cx,
            );
        }),
        Scene {
            name: "island-film-floating",
            size: strip,
            settings: floating,
            prepare: |film, _, cx| {
                film.strip(|island, take, cx| island.demo_copy(&take.row(Kind::Link), true, cx), cx);
            },
        },
        // The window keeps the scale of this computer, so it is made larger to hold them all.
        Scene {
            name: "island-scale-100",
            size: Film::size(2, 3),
            settings: moving,
            prepare: |film, window, cx| a_few(film.at_scale(1., window), cx),
        },
        Scene {
            name: "island-scale-125",
            size: Film::size(2, 3),
            settings: moving,
            prepare: |film, window, cx| a_few(film.at_scale(1.25, window), cx),
        },
        Scene {
            name: "island-scale-200",
            size: Film::size(4, 6),
            settings: moving,
            prepare: |film, window, cx| a_few(film.at_scale(2., window), cx),
        },
        Scene {
            name: "island-scale-notch-100",
            size: Film::size(2, 3),
            settings: moving,
            prepare: |film, window, cx| a_few(film.with_notch(None).at_scale(1., window), cx),
        },
        Scene {
            name: "island-scale-notch-200",
            size: Film::size(4, 6),
            settings: moving,
            prepare: |film, window, cx| a_few(film.with_notch(None).at_scale(2., window), cx),
        },
        film("island-film-turn", |film, _, cx| {
            film.strip(
                |island, take, cx| {
                    island.demo_copy(&take.row(Kind::Link), true, cx);
                    island.demo_wait(REST);
                    island.demo_leave(cx);
                    island.demo_wait(50);
                    island.demo_copy(&take.row(Kind::Color), true, cx);
                },
                cx,
            );
        }),
    ]
}

const LONG_MESSAGE: &str = "Press \u{2318}V to paste. Copyard does it for you once you allow it in System \
                            Settings, under Privacy & Security, System & App Protection Override";

/// What the island does most, each on a piece of a screen.
fn on_screen(film: &mut Film, cx: &mut gpui::Context<Film>) {
    film.still(
        "arriving, after 60 ms",
        |island, take, cx| {
            island.demo_copy(&take.row(Kind::Link), true, cx);
            island.demo_wait(60);
        },
        cx,
    )
    .still("arrived", |island, take, cx| copy(island, &take.row(Kind::Link), cx), cx)
    .still("a question", ask, cx)
    .still("open, with folders", offer, cx)
    .still(
        "a stack that is being pasted",
        |island, take, cx| {
            island.demo_stack(take, 5, 2, cx);
            island.demo_wait(REST);
        },
        cx,
    )
    .still(
        "the same stack, open",
        |island, take, cx| parts(island, take, &FORM, |stack| forward(stack, 2), true, cx),
        cx,
    )
    .still("a problem with a long text", |island, _, cx| tell(island, LONG_MESSAGE, cx), cx)
    .still(
        "a problem with a short one",
        |island, _, cx| tell(island, "Settings could not be saved", cx),
        cx,
    );
}

/// Housings of other MacBooks and with other sizes of the text, in points.
fn housings(film: &mut Film, cx: &mut gpui::Context<Film>) {
    film.with_notch(Some((125., 22.)))
        .still("125 \u{d7} 22, large text", ask, cx)
        .still("the same, open", offer, cx)
        .with_notch(Some((204., 33.)))
        .still("204 \u{d7} 33", ask, cx)
        .still("the same, open", offer, cx)
        .with_notch(Some((232., 40.)))
        .still("232 \u{d7} 40, more space", ask, cx)
        .still("the same, a message", |island, _, cx| tell(island, LONG_MESSAGE, cx), cx)
        .with_notch(Some((300., 48.)))
        .still("300 \u{d7} 48, larger than any", ask, cx)
        .still("the same, open", offer, cx);
}

fn ask(island: &mut Island, take: &mut Take, cx: &mut gpui::Context<Island>) {
    island.demo_question(take, cx);
    island.demo_wait(REST);
}

fn offer(island: &mut Island, take: &mut Take, cx: &mut gpui::Context<Island>) {
    copy(island, &take.row(Kind::Link), cx);
    island.demo_open(Some("github.com"), cx);
    island.demo_wait(REST);
}

fn tell(island: &mut Island, text: &str, cx: &mut gpui::Context<Island>) {
    island.tell(text, cx);
    island.demo_wait(REST);
}

/// One of each, to compare scales.
fn a_few(film: &mut Film, cx: &mut gpui::Context<Film>) {
    film.still("link", |island, take, cx| copy(island, &take.row(Kind::Link), cx), cx)
        .still("picture", |island, take, cx| copy(island, &take.row(Kind::Image), cx), cx)
        .still(
            "open",
            |island, take, cx| {
                copy(island, &take.text("Galata Tower, Bereketzade"), cx);
                island.demo_open(Some("from Browser"), cx);
                island.demo_wait(REST);
            },
            cx,
        )
        .still(
            "stack of 3",
            |island, take, cx| {
                island.demo_stack(take, 3, 0, cx);
                island.demo_wait(REST);
            },
            cx,
        )
        .still(
            "message",
            |island, _, cx| {
                island.tell("Another app uses Ctrl+Shift+V. Until it is free, Ctrl+Alt+V opens Copyard.", cx);
                island.demo_wait(REST);
            },
            cx,
        )
        .still("code", |island, take, cx| copy(island, &take.row(Kind::Code), cx), cx);
}

fn receipts(film: &mut Film, cx: &mut gpui::Context<Film>) {
    film.still("link", |island, take, cx| copy(island, &take.row(Kind::Link), cx), cx)
        .still("code", |island, take, cx| copy(island, &take.row(Kind::Code), cx), cx)
        .still("picture", |island, take, cx| copy(island, &take.row(Kind::Image), cx), cx)
        .still("colour", |island, take, cx| copy(island, &take.row(Kind::Color), cx), cx)
        .still("files", |island, take, cx| copy(island, &take.row(Kind::Files), cx), cx)
        .still("secret", |island, take, cx| copy(island, &take.secret(), cx), cx)
        .still("very short", |island, take, cx| copy(island, &take.text("ok"), cx), cx)
        .still("very long", |island, take, cx| copy(island, &take.text(LONG), cx), cx)
        .still(
            "long with lines",
            |island, take, cx| {
                let row = take.text(&format!("{LONG}\nzweite Zeile\ndritte Zeile"));
                copy(island, &row, cx);
            },
            cx,
        )
        .still(
            "again",
            |island, take, cx| {
                island.demo_copy(&take.row(Kind::Link), false, cx);
                island.demo_wait(REST);
            },
            cx,
        )
        .still(
            "again, in a folder",
            |island, take, cx| {
                let row = ClipRow { group: take.group(0), ..take.row(Kind::Text) };
                island.demo_copy(&row, false, cx);
                island.demo_wait(REST);
            },
            cx,
        )
        .still(
            "filed by a rule",
            |island, take, cx| copy(island, &ClipRow { group: take.group(1), ..take.row(Kind::Text) }, cx),
            cx,
        )
        .still(
            "no icon",
            |island, take, cx| copy(island, &ClipRow { app: None, ..take.text("Oat milk, eggs, basil") }, cx),
            cx,
        )
        .still(
            "filed",
            |island, take, cx| {
                copy(island, &take.row(Kind::Link), cx);
                island.demo_open(None, cx);
                island.demo_file(cx);
                island.demo_wait(REST);
            },
            cx,
        )
        .still(
            "pinned",
            |island, take, cx| {
                copy(island, &take.row(Kind::Link), cx);
                island.demo_pin(cx);
                island.demo_wait(REST);
            },
            cx,
        );
}

fn rows(film: &mut Film, cx: &mut gpui::Context<Film>) {
    film.still(
        "a question",
        |island, take, cx| {
            island.demo_question(take, cx);
            island.demo_wait(REST);
        },
        cx,
    )
    .still(
        "not kept",
        |island, _, cx| {
            island.demo_not_kept(SkipReason::Secret, cx);
            island.demo_wait(REST);
        },
        cx,
    )
    .still(
        "not kept either",
        |island, _, cx| {
            island.demo_not_kept(SkipReason::TooLarge, cx);
            island.demo_wait(REST);
        },
        cx,
    )
    .still(
        "as long as messages get",
        |island, _, cx| {
            island.tell(
                "Press ⌘V to paste. Copyard does it for you once you allow it in System Settings, under \
                 Privacy & Security, System & App Protection Override",
                cx,
            );
            island.demo_wait(REST);
        },
        cx,
    )
    .still(
        "open, with a suggestion",
        |island, take, cx| {
            copy(island, &take.row(Kind::Link), cx);
            island.demo_open(Some("github.com"), cx);
            island.demo_wait(REST);
        },
        cx,
    )
    .still(
        "open, very short",
        |island, take, cx| {
            copy(island, &take.text("ok"), cx);
            island.demo_open(None, cx);
            island.demo_wait(REST);
        },
        cx,
    )
    .still(
        "open, very long",
        |island, take, cx| {
            copy(island, &take.text(LONG), cx);
            island.demo_open(Some("from Browser"), cx);
            island.demo_wait(REST);
        },
        cx,
    )
    .still(
        "stack, empty",
        |island, take, cx| {
            island.demo_stack(take, 0, 0, cx);
            island.demo_wait(REST);
        },
        cx,
    )
    .still(
        "stack of 2",
        |island, take, cx| {
            island.demo_stack(take, 2, 0, cx);
            island.demo_wait(REST);
        },
        cx,
    )
    .still(
        "stack of 5, 2 pasted",
        |island, take, cx| {
            island.demo_stack(take, 5, 2, cx);
            island.demo_wait(REST);
        },
        cx,
    )
    .still(
        "short message",
        |island, _, cx| {
            island.tell("Settings could not be saved", cx);
            island.demo_wait(REST);
        },
        cx,
    )
    .still(
        "message",
        |island, _, cx| {
            island.tell("Another app uses Ctrl+Shift+V. Until it is free, Ctrl+Alt+V opens Copyard.", cx);
            island.demo_wait(REST);
        },
        cx,
    )
    .still(
        "long message",
        |island, _, cx| {
            island.tell(
                "Starting with the system could not be changed: the administrator of this computer turned \
                 the setting off, and Copyard cannot turn it on again by itself. Ask whoever looks after \
                 this computer.",
                cx,
            );
            island.demo_wait(REST);
        },
        cx,
    );
}

/// As after this many pastes.
fn forward(stack: &mut Stack, pastes: usize) {
    for _ in 0..pastes {
        stack.advance();
    }
}

fn form(film: &mut Film, cx: &mut gpui::Context<Film>) {
    film.still("6 lines, not begun", |island, take, cx| parts(island, take, &FORM, |_| (), false, cx), cx)
        .still(
            "2 pasted",
            |island, take, cx| parts(island, take, &FORM, |stack| forward(stack, 2), false, cx),
            cx,
        )
        .still(
            "the last one",
            |island, take, cx| parts(island, take, &FORM, |stack| forward(stack, 5), false, cx),
            cx,
        )
        .still("open, not begun", |island, take, cx| parts(island, take, &FORM, |_| (), true, cx), cx)
        .still(
            "open, 2 pasted",
            |island, take, cx| parts(island, take, &FORM, |stack| forward(stack, 2), true, cx),
            cx,
        )
        .still(
            "open, the last one",
            |island, take, cx| parts(island, take, &FORM, |stack| forward(stack, 5), true, cx),
            cx,
        )
        .still(
            "Tab, with an empty cell",
            |island, take, cx| {
                let cells = ["North", "", "41,200", "47,950"];
                parts(island, take, &cells, |stack| stack.set_then(Then::Tab), true, cx);
            },
            cx,
        )
        .still(
            "an empty cell is next",
            |island, take, cx| {
                let cells = ["North", "", "41,200", "47,950"];
                let change = |stack: &mut Stack| {
                    stack.set_then(Then::Tab);
                    forward(stack, 1);
                };
                parts(island, take, &cells, change, true, cx);
            },
            cx,
        )
        .still(
            "Enter",
            |island, take, cx| {
                let change = |stack: &mut Stack| {
                    stack.set_then(Then::Enter);
                    forward(stack, 1);
                };
                parts(island, take, &["1", "2", "3", "4", "5", "6", "7", "8", "9"], change, true, cx);
            },
            cx,
        )
        .still(
            "long parts",
            |island, take, cx| parts(island, take, &[LONG, LONG, LONG], |stack| forward(stack, 1), true, cx),
            cx,
        )
        .still(
            "asleep",
            |island, take, cx| {
                let change = |stack: &mut Stack| {
                    forward(stack, 2);
                    stack.set_sleeping(true);
                };
                parts(island, take, &FORM, change, false, cx);
            },
            cx,
        )
        .still(
            "asleep, open",
            |island, take, cx| {
                let change = |stack: &mut Stack| {
                    forward(stack, 2);
                    stack.set_sleeping(true);
                };
                parts(island, take, &FORM, change, true, cx);
            },
            cx,
        )
        .still(
            "a copy in between",
            |island, take, cx| {
                let copy = take.row(Kind::Link).id;
                let change = |stack: &mut Stack| {
                    forward(stack, 2);
                    stack.take(Some(copy));
                };
                parts(island, take, &FORM, change, true, cx);
            },
            cx,
        )
        .still(
            "a private copy in between",
            |island, take, cx| {
                let change = |stack: &mut Stack| {
                    forward(stack, 2);
                    stack.take(None);
                };
                parts(island, take, &FORM, change, true, cx);
            },
            cx,
        );
}

fn parts(
    island: &mut Island,
    take: &mut Take,
    parts: &[&'static str],
    change: impl FnOnce(&mut Stack),
    opens: bool,
    cx: &mut gpui::Context<Island>,
) {
    island.demo_parts(take, parts, change, opens, cx);
    island.demo_wait(REST);
}

fn copy(island: &mut crate::island::Island, row: &ClipRow, cx: &mut gpui::Context<crate::island::Island>) {
    island.demo_copy(row, true, cx);
    island.demo_wait(REST);
}
