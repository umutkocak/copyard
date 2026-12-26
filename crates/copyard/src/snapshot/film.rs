//! Film strips: pictures of several moments of one movement, with the clock stopped at each
//! of them. Drawn when the part of the name starts with `film`.
//!
//! The moving pictures of the README are `film-tour-suggest`, `film-folders`, `film-shot` and those
//! of the guide: every frame of a visit that uses the pointer and the keyboard. Next to the frames
//! is where the pointer is and how it looks.

use std::{
    path::Path,
    time::{Duration, Instant},
};

use copyard_core::{Kind, settings::PanelView};
use gpui::{
    AnyWindowHandle, AsyncApp, Context, Entity, Keystroke, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, PlatformInput, Point, Render, Window, WindowHandle, px,
};

use super::{Error, HasPanes, Scene, draw_frame, guide, open, save, settle, shot};
use crate::{clip::actions::Act, model::Model, panel::Panel, shot::demo::Overlay, ui::motion::stop_clock};

type Action<V> = fn(&mut V, &mut Window, &mut Context<V>);

pub struct Film<V: 'static> {
    pub scene: Scene<V>,
    /// What happens, and after how many milliseconds.
    pub steps: Vec<(u64, Step<V>)>,
    /// When a picture is taken.
    pub moments: Vec<u64>,
}

pub enum Step<V: 'static> {
    Do(Action<V>),
    /// The pointer goes there, which takes it so many milliseconds.
    Go((f32, f32), u64),
    /// The button of the mouse goes down.
    Hold,
    LetGo,
    Click,
    Press(&'static str),
}

/// How long the pointer is on its way most of the time.
pub const WAY: u64 = 520;
/// Where it waits first.
const START: (f32, f32) = (770., 560.);

pub async fn draw_all(dir: &Path, only: Option<&str>, cx: &mut AsyncApp) -> Result<(), Error> {
    cx.update(|cx| cx.set_reduce_motion(false));
    guide::film(dir, only, cx).await?;
    for dark in [false, true] {
        for film in films() {
            draw(&film, dark, dir, only, Panel::new, cx).await?;
        }
        draw(&shot::film(), dark, dir, only, Overlay::demo, cx).await?;
    }
    Ok(())
}

async fn draw<V: Render + HasPanes>(
    film: &Film<V>,
    dark: bool,
    dir: &Path,
    only: Option<&str>,
    build: fn(Entity<Model>, &mut Window, &mut Context<V>) -> V,
    cx: &mut AsyncApp,
) -> Result<(), Error> {
    let (name, theme) = (film.scene.name, if dark { "dark" } else { "light" });
    if only.is_some_and(|only| !format!("{name}-{theme}").contains(only)) {
        return Ok(());
    }
    let window = open(&film.scene, name, dark, build, cx).await?;
    settle(window, cx).await?;
    let start = Instant::now();
    let mut steps = film.steps.iter().peekable();
    let mut held = None;
    for moment in &film.moments {
        stop_clock(Some(start + Duration::from_millis(*moment)));
        let pointer = film.pointer(*moment);
        if let Some(pointer) = pointer {
            let position = Point::new(px(pointer.0), px(pointer.1));
            let moved = MouseMoveEvent { position, pressed_button: held, ..Default::default() };
            send(window, PlatformInput::MouseMove(moved), cx)?;
        }
        while let Some((_, step)) = steps.next_if(|(at, _)| at <= moment) {
            take(step, pointer.unwrap_or_default(), window, cx)?;
            match step {
                Step::Hold => held = Some(MouseButton::Left),
                Step::LetGo => held = None,
                _ => {}
            }
            // Changes of the history come back from another thread.
            for _ in 0..4 {
                cx.background_executor().timer(Duration::from_millis(40)).await;
                draw_frame(window, cx)?;
            }
        }
        // What waits for a while, like a folder below the pointer, gets a chance to go on.
        cx.background_executor().timer(Duration::from_millis(1)).await;
        window.update(cx, |_, _, cx| cx.notify())?;
        draw_frame(window, cx)?;
        let name = format!("{name}-{moment:04}-{theme}");
        save(window, &name, dir, cx)?;
        if let Some((x, y)) = pointer {
            let sign = window.update(cx, |view, _, _| view.sign())?;
            std::fs::write(dir.join(format!("{name}.pointer")), format!("{x} {y} {sign}"))?;
        }
    }
    stop_clock(None);
    window.update(cx, |_, window, _| window.remove_window())?;
    Ok(())
}

fn send<V: Render>(window: WindowHandle<V>, input: PlatformInput, cx: &mut AsyncApp) -> Result<(), Error> {
    // Through the handle without a type, because the view hears of it.
    AnyWindowHandle::from(window).update(cx, |_, window, cx| window.dispatch_event(input, cx))?;
    Ok(())
}

fn take<V: Render>(
    step: &Step<V>,
    at: (f32, f32),
    window: WindowHandle<V>,
    cx: &mut AsyncApp,
) -> Result<(), Error> {
    let (button, position, click_count) = (MouseButton::Left, Point::new(px(at.0), px(at.1)), 1);
    let down = MouseDownEvent { button, position, click_count, ..Default::default() };
    let up = MouseUpEvent { button, position, click_count, ..Default::default() };
    match step {
        Step::Do(action) => window.update(cx, *action)?,
        Step::Go(..) => {}
        Step::Hold => send(window, PlatformInput::MouseDown(down), cx)?,
        Step::LetGo => send(window, PlatformInput::MouseUp(up), cx)?,
        Step::Click => {
            send(window, PlatformInput::MouseDown(down), cx)?;
            draw_frame(window, cx)?;
            send(window, PlatformInput::MouseUp(up), cx)?;
        }
        Step::Press(key) => {
            let key = Keystroke::parse(key).map_err(|error| error.to_string())?;
            AnyWindowHandle::from(window).update(cx, |_, window, cx| window.dispatch_keystroke(key, cx))?;
        }
    }
    Ok(())
}

impl<V: 'static> Film<V> {
    /// Where the pointer is. `None` in a film without one.
    fn pointer(&self, moment: u64) -> Option<(f32, f32)> {
        let mut ways = self.steps.iter().filter_map(|(at, step)| match step {
            Step::Go(to, time) => Some((*at, *to, *time)),
            _ => None,
        });
        let first = ways.next()?;
        let place = std::iter::once(first).chain(ways).fold(START, |from, (at, to, time)| {
            let part = (moment.saturating_sub(at) as f32 / time as f32).min(1.);
            let part = part * part * (3. - 2. * part);
            (from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part)
        });
        Some(place)
    }
}

/// Somebody types this, beginning at that moment.
pub fn typed<V: 'static>(from: u64, text: &'static str) -> impl Iterator<Item = (u64, Step<V>)> {
    let letters = text.split_inclusive(|_: char| true);
    let key = |letter| if letter == " " { "space" } else { letter };
    letters.zip(0..).map(move |(letter, index)| (from + index * 66, Step::Press(key(letter))))
}

/// When the pictures of a moving picture of this length are taken.
pub fn every_frame(length: u64) -> Vec<u64> {
    (0..=length).step_by(33).collect()
}

/// A recipe goes into its folder with one click, and a sentence finds something from yesterday.
fn tour() -> Film<Panel> {
    let mut steps = vec![
        (0, Step::Do(|panel: &mut Panel, window, cx| panel.demo_open(PanelView::Hybrid, window, cx))),
        (0, Step::Do(|panel, _, cx| panel.demo_suggest("Recipes", cx))),
        (700, Step::Go((428., 241.), WAY)),
        (1450, Step::Click),
        (2700, Step::Go((880., 560.), WAY)),
    ];
    steps.extend(typed(3400, "links from yesterday"));
    Film {
        scene: Scene {
            name: "film-tour-suggest",
            size: HYBRID,
            settings: |_| {},
            prepare: |panel, window, cx| panel.demo_open(PanelView::Hybrid, window, cx),
        },
        steps,
        moments: every_frame(5400),
    }
}

/// The small menu: Space shows more of a clip, and a folder opens beside it.
fn folders() -> Film<Panel> {
    let steps = vec![
        (0, Step::Do(|panel: &mut Panel, window, cx| panel.demo_open(PanelView::Compact, window, cx))),
        (500, Step::Go((210., 188.), WAY)),
        (1200, Step::Press("space")),
        (2700, Step::Press("space")),
        (2900, Step::Go((200., 441.), 640)),
        (4200, Step::Go((560., 441.), WAY)),
        (4840, Step::Go((540., 513.), 360)),
    ];
    Film {
        scene: Scene {
            name: "film-folders",
            size: COMPACT,
            settings: |_| {},
            prepare: |panel, window, cx| panel.demo_open(PanelView::Compact, window, cx),
        },
        steps,
        moments: every_frame(5800),
    }
}

const HYBRID: (f32, f32) = (1078., 716.);
const COMPACT: (f32, f32) = (784., 602.);

fn films() -> Vec<Film<Panel>> {
    let film = |scene, action: Action<Panel>, moments: &[u64]| Film {
        scene,
        steps: vec![(0, Step::Do(action))],
        moments: moments.to_vec(),
    };
    let hybrid = |name, action, moments| {
        let prepare: Action<Panel> = |panel, window, cx| panel.demo_open(PanelView::Hybrid, window, cx);
        film(Scene { name, size: HYBRID, settings: |_| {}, prepare }, action, moments)
    };
    let compact = |name, action, moments| {
        let prepare: Action<Panel> = |panel, window, cx| panel.demo_open(PanelView::Compact, window, cx);
        film(Scene { name, size: COMPACT, settings: |_| {}, prepare }, action, moments)
    };
    const QUICK: &[u64] = &[0, 16, 33, 50, 66, 83, 116, 180];
    const LONG: &[u64] = &[0, 60, 120, 180, 240, 280, 330, 450];
    vec![
        tour(),
        folders(),
        hybrid("film-open", |panel, window, cx| panel.demo_open(PanelView::Hybrid, window, cx), QUICK),
        hybrid("film-type", |panel, _, cx| panel.demo_kind(Kind::Code, cx), QUICK),
        hybrid("film-place", |panel, _, cx| panel.demo_folder("Snippets", cx), QUICK),
        film(
            Scene {
                name: "film-details",
                size: HYBRID,
                settings: |settings| settings.panel.details = false,
                prepare: |panel, window, cx| panel.demo_open(PanelView::Hybrid, window, cx),
            },
            |panel, _, cx| panel.demo_details(cx),
            QUICK,
        ),
        hybrid("film-file", |panel, _, cx| panel.demo_file("Recipes", cx), LONG),
        hybrid("film-pin", |panel, window, cx| panel.demo_act(Act::Pin(true), window, cx), QUICK),
        hybrid("film-delete", |panel, window, cx| panel.demo_act(Act::Delete, window, cx), QUICK),
        compact("film-menu", |panel, window, cx| panel.demo_open(PanelView::Compact, window, cx), QUICK),
        compact(
            "film-flyout",
            |panel, window, cx| {
                panel.demo_folder("Work", cx);
                panel.demo_go_in(window, cx);
            },
            QUICK,
        ),
        compact("film-menu-file", |panel, _, cx| panel.demo_file("Recipes", cx), LONG),
        hybrid(
            "film-around",
            |panel, window, cx| {
                panel.demo_search("phone yesterday", window, cx);
                panel.demo_act(Act::Around, window, cx);
            },
            &[300, 900, 1100, 1300, 1500, 1900],
        ),
        compact("film-menu-delete", |panel, window, cx| panel.demo_act(Act::Delete, window, cx), QUICK),
    ]
}
