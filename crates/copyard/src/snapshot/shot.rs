//! Pictures of the screenshot tool on an invented screen.

use copyard_core::settings::Settings;
use gpui::{App, Context, Window};

use super::{
    HasPanes, Scene,
    film::{Film, Step, WAY, every_frame, typed},
};
use crate::shot::demo::{Overlay, SIZE, Size, Tool};

impl HasPanes for Overlay {
    /// The overlay covers the whole screen and brings its own background.
    fn panes(&self) -> String {
        "[]".into()
    }

    fn is_loading(&self, _: &App) -> bool {
        false
    }

    fn sign(&self) -> &'static str {
        self.demo_sign()
    }
}

type Steps = fn(&mut Overlay, &mut Window, &mut Context<Overlay>);

/// The part most scenes work on: the page about the trip.
const FROM: (f32, f32) = (130., 200.);
const TO: (f32, f32) = (729., 535.);

pub fn scenes() -> Vec<Scene<Overlay>> {
    let plain: fn(&mut Settings) = |_| {};
    let scene = |name, prepare: Steps| Scene { name, size: SIZE, settings: plain, prepare };
    vec![
        scene("shot-window", |overlay, _, cx| overlay.demo_point((300., 420.), cx)),
        scene("shot-drag", |overlay, window, cx| {
            overlay.demo_press(FROM, window, cx);
            overlay.demo_point((400., 300.), cx);
            overlay.demo_point((598., 402.), cx);
        }),
        scene("shot-chosen", |overlay, window, cx| overlay.demo_drag(&[FROM, (300., 300.), TO], window, cx)),
        scene("shot-drawn", |overlay, window, cx| {
            overlay.demo_drag(&[FROM, (300., 300.), TO], window, cx);
            draw_everything(overlay, window, cx);
        }),
        scene("shot-typing", |overlay, window, cx| {
            overlay.demo_drag(&[FROM, (300., 300.), TO], window, cx);
            overlay.demo_tool(Tool::Text, 0, Size::Medium, cx);
            overlay.demo_drag(&[(470., 240.)], window, cx);
            overlay.demo_write("Güneş gözlüğü!", cx);
        }),
        scene("shot-tiny", |overlay, window, cx| {
            overlay.demo_drag(&[(1262., 770.), (1270., 790.), (1279., 799.)], window, cx);
        }),
        scene("shot-full", |overlay, window, cx| {
            overlay.demo_all(cx);
            overlay.demo_tool(Tool::Arrow, 0, Size::Large, cx);
            overlay.demo_drag(&[(560., 700.), (500., 640.), (290., 580.)], window, cx);
        }),
        scene("shot-top", |overlay, window, cx| {
            overlay.demo_drag(&[(600., 420.), (700., 500.), (1100., 749.)], window, cx);
            overlay.demo_tool(Tool::Number, 3, Size::Medium, cx);
            overlay.demo_drag(&[(830., 462.)], window, cx);
            overlay.demo_drag(&[(830., 518.)], window, cx);
        }),
        scene("shot-moved", |overlay, window, cx| {
            overlay.demo_drag(&[FROM, (300., 300.), TO], window, cx);
            draw_everything(overlay, window, cx);
            overlay.demo_no_tool(cx);
            overlay.demo_drag(&[(330., 497.)], window, cx);
        }),
        scene("shot-reading", |overlay, window, cx| {
            overlay.demo_drag(&[FROM, (300., 300.), TO], window, cx);
            overlay.demo_read(cx);
        }),
        scene("shot-nothing", |overlay, window, cx| {
            overlay.demo_drag(&[(900., 130.), (1000., 200.), (1140., 260.)], window, cx);
            overlay.demo_message("No words found here", cx);
        }),
    ]
}

/// A part of the screen is chosen, a number made unreadable and a hint written next to the code.
/// It ends before the picture is copied, because the clipboard is a real one.
pub fn film() -> Film<Overlay> {
    let button = |x: f32| (x, 569.);
    let mut steps = vec![
        (0, Step::Go((880., 640.), 1)),
        (200, Step::Go((420., 420.), WAY)),
        (1000, Step::Go(FROM, WAY)),
        (1600, Step::Hold),
        (1640, Step::Go(TO, 900)),
        (2600, Step::LetGo),
        // Unreadable: the number of the card.
        (2800, Step::Go(button(377.), WAY)),
        (3360, Step::Click),
        (3440, Step::Go((440., 370.), WAY)),
        (4000, Step::Hold),
        (4030, Step::Go((616., 394.), 560)),
        (4640, Step::LetGo),
        (4760, Step::Go(button(161.), WAY)),
        (5320, Step::Click),
        (5400, Step::Go((660., 262.), WAY)),
        (5960, Step::Hold),
        (5990, Step::Go((556., 318.), 480)),
        (6520, Step::LetGo),
        (6620, Step::Press("t")),
        (6640, Step::Go((476., 244.), WAY)),
        (7200, Step::Click),
    ];
    steps.extend(typed(7300, "Needed at the gate"));
    steps.push((8600, Step::Go(button(684.), 640)));
    Film {
        scene: Scene { name: "film-shot", size: SIZE, settings: |_| {}, prepare: |_, _, _| {} },
        steps,
        moments: every_frame(9400),
    }
}

/// One of each kind, the way somebody would explain the page to a friend.
fn draw_everything(overlay: &mut Overlay, window: &mut Window, cx: &mut Context<Overlay>) {
    overlay.demo_tool(Tool::Blur, 0, Size::Medium, cx);
    overlay.demo_drag(&[(440., 370.), (500., 380.), (612., 393.)], window, cx);
    overlay.demo_tool(Tool::Marker, 1, Size::Medium, cx);
    overlay.demo_drag(&[(152., 257.), (250., 258.), (330., 257.), (430., 258.)], window, cx);
    overlay.demo_tool(Tool::Rectangle, 0, Size::Medium, cx);
    overlay.demo_drag(&[(436., 310.), (500., 320.), (540., 338.)], window, cx);
    overlay.demo_tool(Tool::Arrow, 0, Size::Medium, cx);
    overlay.demo_drag(&[(660., 262.), (600., 300.), (556., 318.)], window, cx);
    overlay.demo_tool(Tool::Ellipse, 2, Size::Medium, cx);
    overlay.demo_drag(&[(322., 476.), (400., 490.), (444., 498.)], window, cx);
    overlay.demo_tool(Tool::Line, 4, Size::Small, cx);
    overlay.demo_drag(&[(480., 496.), (520., 496.), (570., 496.)], window, cx);
    overlay.demo_tool(Tool::Pen, 3, Size::Medium, cx);
    let wave: Vec<(f32, f32)> = (0..60)
        .map(|step| step as f32)
        .map(|step| (170. + step * 3.4, 330. + (step / 6.).sin() * 16.))
        .collect();
    overlay.demo_drag(&wave, window, cx);
    overlay.demo_tool(Tool::Text, 0, Size::Medium, cx);
    overlay.demo_drag(&[(476., 244.)], window, cx);
    overlay.demo_write("Needed at the gate", cx);
    overlay.demo_tool(Tool::Number, 3, Size::Small, cx);
    overlay.demo_drag(&[(711., 485.)], window, cx);
    overlay.demo_drag(&[(711., 513.)], window, cx);
}
