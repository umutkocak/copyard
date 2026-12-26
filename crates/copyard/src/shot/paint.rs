//! Draws the frozen screen: the picture, what was drawn on it, the shade around the
//! selection and its edge.

use std::sync::Arc;

use gpui::{
    BorderStyle, Bounds, ContentMask, Corners, Hsla, Path, Pixels, RenderImage, Rgba, Window, fill, point,
    px, quad, rgba, size, transparent_black,
};

use super::{
    geometry::{Area, Handle, Spot},
    stamp::Stamp,
};
use crate::theme::Theme;

/// Laid over everything that is not chosen. The screen is not part of the interface, so this
/// is the same in light and dark.
fn shade() -> Rgba {
    rgba(0x0A0E1A7A)
}

/// The edge of the selection, in points: a line, and a seam of stitches a little outside of it
/// like the one on the pocket of the logo.
const LINE: f32 = 1.5;
const SEAM_AWAY: f32 = 3.;
const SEAM: f32 = 1.;
const STITCH: f32 = 6.;
const STITCH_STEP: f32 = 10.;

/// Something that was drawn, ready for the screen.
pub enum Drawn {
    Path(Path, Hsla),
    Stamp(Stamp),
}

/// Everything that is painted in one frame.
pub struct Scene {
    pub picture: Arc<RenderImage>,
    pub screen: Area,
    pub scale: f32,
    pub patches: Vec<Stamp>,
    pub drawn: Vec<Drawn>,
    /// The part that is not shaded: left, top, right and bottom.
    pub bright: Option<[f32; 4]>,
    /// What can be drawn on.
    pub selection: Option<Area>,
    /// How much of the shade is there already.
    pub shade: f32,
    /// Whether the dots for resizing are shown.
    pub handles: bool,
    /// The frame around the mark that is chosen.
    pub chosen: Option<(Spot, Spot)>,
    /// Where the next letter goes: its top and its height.
    pub caret: Option<(Spot, f32)>,
    pub theme: Theme,
}

impl Scene {
    fn at(&self, x: f32, y: f32) -> gpui::Point<Pixels> {
        point(px(x / self.scale), px(y / self.scale))
    }

    fn bounds(&self, left: f32, top: f32, right: f32, bottom: f32) -> Bounds<Pixels> {
        Bounds::from_corners(self.at(left, top), self.at(right, bottom))
    }

    fn area(&self, area: Area) -> Bounds<Pixels> {
        self.bounds(area.x as f32, area.y as f32, area.right() as f32, area.bottom() as f32)
    }

    pub fn paint(mut self, window: &mut Window) {
        self.image(&self.picture.clone(), self.screen, window);
        if let Some(selection) = self.selection {
            let mask = ContentMask { bounds: self.area(selection) };
            let (patches, drawn) = (std::mem::take(&mut self.patches), std::mem::take(&mut self.drawn));
            window.with_content_mask(Some(mask), |window| {
                for patch in &patches {
                    self.image(&patch.image, patch.area, window);
                }
                for drawn in drawn {
                    match drawn {
                        Drawn::Path(path, color) => window.paint_path(path, color),
                        Drawn::Stamp(stamp) => self.image(&stamp.image, stamp.area, window),
                    }
                }
            });
        }
        self.shade(window);
        if let Some(bright) = self.bright {
            self.edge(bright, window);
        }
        if let Some((least, most)) = self.chosen {
            self.chosen(least, most, window);
        }
        if let Some((top, height)) = self.caret {
            let caret = self.bounds(top.x, top.y, top.x + (1.5 * self.scale).round(), top.y + height);
            window.paint_quad(fill(caret, self.theme.accent));
        }
    }

    /// Draws a picture pixel by pixel.
    fn image(&self, image: &Arc<RenderImage>, area: Area, window: &mut Window) {
        let bounds = self.area(area);
        if let Err(error) = window.paint_image(bounds, bounds, Corners::default(), image.clone(), 0, false) {
            log::error!("a picture could not be drawn: {error}");
        }
    }

    fn shade(&self, window: &mut Window) {
        let mut color: Hsla = shade().into();
        color.a *= self.shade;
        let (right, bottom) = (self.screen.right() as f32, self.screen.bottom() as f32);
        let Some([x1, y1, x2, y2]) = self.bright else {
            return window.paint_quad(fill(self.area(self.screen), color));
        };
        for (left, top, right, bottom) in
            [(0., 0., right, y1), (0., y2, right, bottom), (0., y1, x1, y2), (x2, y1, right, y2)]
        {
            if right > left && bottom > top {
                window.paint_quad(fill(self.bounds(left, top, right, bottom), color));
            }
        }
    }

    /// A length in points as whole pixels.
    fn whole(&self, points: f32) -> f32 {
        (points * self.scale).round().max(1.)
    }

    /// A fine line right outside of the bright part, so that no pixel of it is covered. Where
    /// the part ends with the screen, the line moves inside to stay visible.
    fn edge(&self, bright: [f32; 4], window: &mut Window) {
        let [x1, y1, x2, y2] = bright;
        let (right, bottom) = (self.screen.right() as f32, self.screen.bottom() as f32);
        let line = self.whole(LINE);
        let around = self.bounds(
            (x1 - line).max(0.),
            (y1 - line).max(0.),
            (x2 + line).min(right),
            (y2 + line).min(bottom),
        );
        let (width, color) = (px(line / self.scale), self.theme.accent);
        window.paint_quad(quad(around, px(0.), transparent_black(), width, color, BorderStyle::Solid));
        if self.selection.is_some() {
            self.seam(bright, window);
        }
        if !self.handles {
            return;
        }
        let area = Area::new(x1 as i32, y1 as i32, (x2 - x1) as i32, (y2 - y1) as i32);
        for handle in shown_handles(area, self.scale) {
            self.dot(handle.spot(area), window);
        }
    }

    fn seam(&self, [x1, y1, x2, y2]: [f32; 4], window: &mut Window) {
        let (thick, stitch, step) = (self.whole(SEAM), self.whole(STITCH), self.whole(STITCH_STEP));
        let away = self.whole(SEAM_AWAY);
        let (left, top, right, bottom) = (x1 - away - thick, y1 - away - thick, x2 + away, y2 + away);
        let mut sew = |left: f32, top: f32, right: f32, bottom: f32| {
            window.paint_quad(fill(self.bounds(left, top, right, bottom), self.theme.pin));
        };
        // Always counted from the upper left corner, so that nothing shimmers while the lower
        // right one is dragged.
        let stitches = |start: f32, end: f32| {
            (0..).map(move |index| start + index as f32 * step).take_while(move |at| *at < end)
        };
        for at in stitches(left, right) {
            let end = (at + stitch).min(right);
            sew(at, top, end, top + thick);
            sew(at, bottom, end, bottom + thick);
        }
        for at in stitches(top, bottom) {
            let end = (at + stitch).min(bottom);
            sew(left, at, left + thick, end);
            sew(right, at, right + thick, end);
        }
    }

    /// A dot for resizing, completely on the screen.
    fn dot(&self, middle: Spot, window: &mut Window) {
        let radius = (4.5 * self.scale).round();
        let on_screen = |at: f32, length: i32| at.round().clamp(radius, length as f32 - radius);
        let (x, y) = (on_screen(middle.x, self.screen.width), on_screen(middle.y, self.screen.height));
        let bounds = self.bounds(x - radius, y - radius, x + radius, y + radius);
        window.paint_quad(quad(
            bounds,
            px(radius / self.scale),
            gpui::white(),
            px((1.5 * self.scale).round() / self.scale),
            self.theme.accent,
            BorderStyle::Solid,
        ));
    }

    fn chosen(&self, least: Spot, most: Spot, window: &mut Window) {
        let bounds = self.bounds(least.x.round(), least.y.round(), most.x.round(), most.y.round());
        let line = px((1.5 * self.scale).round() / self.scale);
        let frame = |color: Hsla, style| quad(bounds, px(4.), transparent_black(), line, color, style);
        window.paint_quad(frame(gpui::white(), BorderStyle::Solid));
        window.paint_quad(frame(self.theme.accent, BorderStyle::Dashed));
    }
}

/// All dots where there is room for them, fewer around small selections.
fn shown_handles(area: Area, scale: f32) -> impl Iterator<Item = Handle> {
    let has_room = |length: i32| length as f32 >= 48. * scale;
    let (wide, high) = (has_room(area.width), has_room(area.height));
    Handle::ALL.into_iter().filter(move |handle| match (handle.x, handle.y) {
        (0, _) => wide,
        (_, 0) => high,
        _ => true,
    })
}

/// A part of the screen in the coordinates of its window.
pub fn on_window(area: Area, scale: f32) -> Bounds<Pixels> {
    let logical = |value: i32| px(value as f32 / scale);
    Bounds::new(point(logical(area.x), logical(area.y)), size(logical(area.width), logical(area.height)))
}
