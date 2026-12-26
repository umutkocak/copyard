//! An invented screen, and steps on it, for the pictures of the interface. The real screen is
//! private and never used for them.

use std::sync::OnceLock;

use copyard_platform::{
    screen::{AppWindow, Screen},
    window::Frame,
};
use gpui::{Context, CursorStyle, Entity, SvgRenderer, SvgSize, Task, Window, point, size};

use super::{
    frozen::{Frozen, pixels},
    reading::Reading,
    style::{LastStyle, Style},
};
pub use super::{
    style::{Size, Tool},
    view::Overlay,
};
use crate::{model::Model, request::Purpose};

/// The size of the invented screen in points.
pub const SIZE: (f32, f32) = (1280., 800.);

/// The windows on it from front to back, in points.
const WINDOWS: [(i32, i32, i32, i32); 4] =
    [(820, 400, 330, 270), (120, 150, 620, 470), (590, 90, 560, 430), (0, 752, 1280, 48)];

/// The invented screen in real pixels. Drawing it takes long, so it is done only once.
pub fn screen(scale: f32, renderer: &SvgRenderer) -> Option<Frozen> {
    static PIXELS: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    let (width, height) = ((SIZE.0 * scale) as i32, (SIZE.1 * scale) as i32);
    let drawn = PIXELS.get_or_init(|| {
        let parsed = renderer.parse_svg(include_bytes!("demo.svg")).ok()?;
        let exact = SvgSize::ExactSize(size(width.into(), height.into()));
        Some(pixels(&*renderer.render_parsed(&parsed, exact).ok()?).to_vec())
    });
    Frozen::new(width, height, drawn.clone()?)
}

pub fn windows(scale: f32) -> Vec<AppWindow> {
    let pixels = |points: i32| (points as f32 * scale).round() as i32;
    WINDOWS
        .iter()
        .map(|(x, y, width, height)| AppWindow {
            frame: Frame { x: pixels(*x), y: pixels(*y), width: pixels(*width), height: pixels(*height) },
            id: 0,
        })
        .collect()
}

impl Overlay {
    /// A frozen invented screen.
    pub fn demo(model: Entity<Model>, window: &mut Window, cx: &mut Context<Self>) -> Overlay {
        let scale = window.scale_factor();
        let frozen = screen(scale, &cx.svg_renderer());
        let (width, height) = frozen.as_ref().map_or((1, 1), |frozen| (frozen.width, frozen.height));
        let screen = Screen { id: 0, frame: Frame { x: 0, y: 0, width, height }, scale };
        cx.set_global(LastStyle::default());
        let mut overlay = Overlay::new(model, Purpose::Picture, screen, window, cx);
        if let Some(frozen) = frozen {
            overlay.freeze(frozen, &windows(scale), None, window, cx);
        }
        overlay
    }

    fn demo_spot(&self, (x, y): (f32, f32)) -> super::geometry::Spot {
        point((x * self.stage.scale).round(), (y * self.stage.scale).round())
    }

    /// Moves the pointer to a place given in points.
    pub fn demo_point(&mut self, at: (f32, f32), cx: &mut Context<Self>) {
        self.pointer_moved(self.demo_spot(at), true, false, cx);
    }

    pub fn demo_press(&mut self, at: (f32, f32), window: &mut Window, cx: &mut Context<Self>) {
        self.pointer_pressed(self.demo_spot(at), 1, window, cx);
    }

    /// Presses at the first place, goes through all others and lets go at the last one.
    pub fn demo_drag(&mut self, way: &[(f32, f32)], window: &mut Window, cx: &mut Context<Self>) {
        let Some((first, rest)) = way.split_first() else { return };
        self.demo_press(*first, window, cx);
        rest.iter().for_each(|at| self.demo_point(*at, cx));
        self.pointer_released(window, cx);
    }

    pub fn demo_tool(&mut self, tool: Tool, ink: usize, size: Size, cx: &mut Context<Self>) {
        self.change(cx, |stage| {
            if stage.style() != (Style { tool: Some(tool), ..stage.style() }) {
                stage.pick_tool(Some(tool));
            }
            stage.pick_ink(ink);
            stage.pick_size(size);
        });
    }

    pub fn demo_no_tool(&mut self, cx: &mut Context<Self>) {
        self.change(cx, |stage| stage.pick_tool(None));
    }

    pub fn demo_write(&mut self, text: &str, cx: &mut Context<Self>) {
        self.change(cx, |stage| stage.edit(|typing| typing.replace(None, text)));
    }

    pub fn demo_all(&mut self, cx: &mut Context<Self>) {
        self.change(cx, |stage| stage.take_all());
    }

    pub fn demo_message(&mut self, text: &'static str, cx: &mut Context<Self>) {
        self.message = Some(text.into());
        cx.notify();
    }

    /// How the pointer looks now.
    pub fn demo_sign(&self) -> &'static str {
        match self.cursor() {
            CursorStyle::Crosshair => "cross",
            CursorStyle::IBeam => "beam",
            _ => "arrow",
        }
    }

    /// As if the words were being read, which never ends here.
    pub fn demo_read(&mut self, cx: &mut Context<Self>) {
        self.reading = Some(Reading::new(Task::ready(())));
        self.settle(cx);
    }
}
