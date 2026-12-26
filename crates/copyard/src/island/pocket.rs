//! The pocket from Copyard's sign, small, with the cards that are in it.
//!
//! The numbers are those of the logo (`assets/app/copyard.svg`), a square of 256.

use std::{f32::consts::TAU, sync::Arc};

use gpui::{
    Background, Bounds, ContentMask, Hsla, IntoElement, ObjectFit, PathBuilder, Pixels, Point, RenderImage,
    Styled, Window, canvas, linear_color_stop, linear_gradient, point, px, rgb, size, white,
};

use super::motion;

/// The logo's pocket reaches from here to there.
const LEFT: f32 = 22.;
const RIGHT: f32 = 234.;
const TOP: f32 = 94.;
const BOTTOM: f32 = 251.;
/// Where the turned-over edge at the top ends.
const HEM: f32 = 123.;

/// How many dashes the seam has. In this size, more would run into each other.
const DASHES: usize = 13;
/// The part of a dash and its gap that is thread.
const THREAD: f32 = 0.6;

/// Cards end behind the cloth, wherever they are.
const CARDS_END: f32 = 180.;
/// A card this much lower is out of sight.
const DEEP: f32 = 84.;

/// How far the pocket sits below the middle of the island, which leaves room for the cards. It
/// is a share of the pocket's width.
const BELOW_MIDDLE: f32 = 0.175;

/// What is in the pocket.
#[derive(Clone)]
pub enum Card {
    Paper,
    Amber,
    Coral,
    Color(Hsla),
    Picture(Arc<RenderImage>),
}

pub struct Contents {
    /// From the back to the front.
    pub cards: Vec<Card>,
    /// The one that moves with [`motion::Pocket::raised`]. The others lie still.
    pub newest: usize,
    /// The card before it, while it makes room.
    pub sinking: Option<Card>,
}

/// The colours of the cloth: at its top and at its bottom.
#[derive(Clone, Copy)]
pub struct Cloth {
    top: Hsla,
    bottom: Hsla,
    hem: Hsla,
}

impl Cloth {
    pub fn denim() -> Cloth {
        Cloth { top: rgb(0x4A7FEE).into(), bottom: rgb(0x2145AC).into(), hem: rgb(0x7BA6FC).into() }
    }

    /// Cloth in the colour of a folder.
    pub fn of(color: Hsla) -> Cloth {
        let shade =
            |by: f32, colorful: f32| Hsla { l: (color.l + by).clamp(0., 1.), s: color.s * colorful, ..color };
        Cloth { top: shade(-0.06, 0.92), bottom: shade(-0.27, 0.72), hem: shade(0.08, 1.) }
    }

    fn towards(self, other: Cloth, share: f32) -> Cloth {
        let mix = |from: Hsla, to: Hsla| from.blend(to.opacity(share));
        Cloth {
            top: mix(self.top, other.top),
            bottom: mix(self.bottom, other.bottom),
            hem: mix(self.hem, other.hem),
        }
    }
}

/// Between two cloths, for the moment the pocket changes its colour.
pub fn dyed(from: Cloth, to: Cloth, share: f32) -> Cloth {
    from.towards(to, share.clamp(0., 1.))
}

/// Draws the pocket `width` wide in the middle of the element's height, which has to clip
/// what falls into it from above.
pub fn pocket(
    width: f32,
    contents: Contents,
    pose: motion::Pocket,
    cloth: Cloth,
    thread: Hsla,
) -> impl IntoElement + Styled {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let sight = Sight::new(bounds, width);
            let end = sight.at(0., CARDS_END).y;
            let mouth = Bounds::from_corners(bounds.origin, point(bounds.right(), end));
            window.with_content_mask(Some(ContentMask { bounds: mouth }), |window| {
                // The cards ride on the pocket when it gives way, though not all the way.
                let riding = sight.moved(pose.dip * 0.6);
                if let Some(card) = &contents.sinking {
                    riding.moved(sight.deep(pose.sunk)).card(card, 1, window);
                }
                for (index, card) in contents.cards.iter().enumerate() {
                    let raised = if index == contents.newest { sight.raised(pose.raised) } else { 0. };
                    riding.moved(-raised).card(card, contents.cards.len(), window);
                }
            });
            let front = sight.moved(pose.dip);
            front.cloth(cloth, window);
            front.seam(pose, thread, window);
        },
    )
}

/// Turns the logo's numbers into places on the window.
#[derive(Clone, Copy)]
struct Sight {
    origin: Point<Pixels>,
    scale: f32,
    /// The height of the element, in the logo's numbers.
    height: f32,
}

impl Sight {
    fn new(bounds: Bounds<Pixels>, width: f32) -> Sight {
        let scale = width / (RIGHT - LEFT);
        let middle = f32::from(bounds.size.height) / 2. + BELOW_MIDDLE * width;
        let top = middle - (BOTTOM - TOP) * scale / 2.;
        let origin = bounds.origin + point(px(-LEFT * scale), px(top - TOP * scale));
        Sight { origin, scale, height: f32::from(bounds.size.height) / scale }
    }

    /// How many pixels higher a card is. See [`motion::Pocket::raised`].
    fn raised(&self, share: f32) -> f32 {
        if share > 0. { share * self.height * self.scale * 0.8 } else { -self.deep(-share) }
    }

    fn deep(&self, share: f32) -> f32 {
        share * DEEP * self.scale
    }

    fn moved(self, down: f32) -> Sight {
        Sight { origin: self.origin + point(px(0.), px(down)), ..self }
    }

    fn at(&self, x: f32, y: f32) -> Point<Pixels> {
        self.origin + point(px(x * self.scale), px(y * self.scale))
    }

    /// Fills an outline made of corners. Every corner is rounded by the third number.
    fn fill(&self, corners: &[(f32, f32, f32)], paint: impl Into<Background>, window: &mut Window) {
        let mut path = PathBuilder::fill();
        let count = corners.len();
        for index in 0..count {
            let (x, y, round) = corners[index];
            let towards = |other: (f32, f32, f32)| {
                let (dx, dy) = (other.0 - x, other.1 - y);
                let length = (dx * dx + dy * dy).sqrt().max(0.01);
                let share = (round / length).min(0.5);
                self.at(x + dx * share, y + dy * share)
            };
            let (before, after) =
                (towards(corners[(index + count - 1) % count]), towards(corners[(index + 1) % count]));
            if index == 0 {
                path.move_to(before)
            } else {
                path.line_to(before)
            }
            path.curve_to(after, self.at(x, y));
        }
        path.close();
        if let Ok(path) = path.build() {
            window.paint_path(path, paint);
        }
    }

    fn cloth(&self, cloth: Cloth, window: &mut Window) {
        let body = [
            (LEFT - 1., TOP, 14.),
            (RIGHT + 1., TOP, 14.),
            (226.5, 200., 15.),
            (128., 251.5, 16.),
            (29.5, 200., 15.),
        ];
        let gradient =
            linear_gradient(180., linear_color_stop(cloth.top, 0.), linear_color_stop(cloth.bottom, 1.));
        self.fill(&body, gradient, window);
        let hem = [(LEFT - 1., TOP, 14.), (RIGHT + 1., TOP, 14.), (232.4, HEM, 0.), (23.6, HEM, 0.)];
        self.fill(&hem, cloth.hem, window);
    }

    /// The seam, a dash at a time. The stitch lights them up on its way around, and the one
    /// it is at shines.
    fn seam(&self, pose: motion::Pocket, thread: Hsla, window: &mut Window) {
        const CORNERS: [(f32, f32); 5] = [(128., 229.), (52., 191.), (46., 140.), (210., 140.), (204., 191.)];
        let lengths: Vec<f32> = (0..5).map(|side| distance(CORNERS[side], CORNERS[(side + 1) % 5])).collect();
        let around: f32 = lengths.iter().sum();
        let place = |along: f32| {
            let mut left = along.rem_euclid(around);
            for side in 0..5 {
                if left <= lengths[side] {
                    let (from, to, share) = (CORNERS[side], CORNERS[(side + 1) % 5], left / lengths[side]);
                    return (from.0 + (to.0 - from.0) * share, from.1 + (to.1 - from.1) * share);
                }
                left -= lengths[side];
            }
            CORNERS[0]
        };
        let step = around / DASHES as f32;
        // The needle goes a little beyond the end, so its light is gone when it stops.
        let needle = pose.stitch * 1.2;
        for dash in 0..DASHES {
            let share = dash as f32 / DASHES as f32;
            let lit = ((needle - share) * DASHES as f32).clamp(0., 1.).max(pose.rest);
            let shine = (1. - (needle - share - 0.05).abs() * 9.).clamp(0., 1.);
            let shine = if pose.stitch > 0. && pose.stitch < 1. { shine } else { 0. };
            let color = thread.opacity(0.34 + 0.66 * lit).blend(white().opacity(shine * 0.75));
            let mut path = PathBuilder::stroke(px((11.5 + 4. * shine) * self.scale));
            let from = dash as f32 * step - step * THREAD / 2.;
            let bends = 4;
            for bend in 0..=bends {
                let (x, y) = place(from + step * THREAD * bend as f32 / bends as f32);
                let at = self.at(x, y);
                if bend == 0 { path.move_to(at) } else { path.line_to(at) }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        }
    }

    fn card(&self, card: &Card, count: usize, window: &mut Window) {
        // The logo's three: amber leans to the left, coral to the right, paper is in front.
        let (left, top, turn) = match (card, count) {
            (_, 1) => (74., 19., 0.),
            (Card::Amber, _) => (46., 36., -10.),
            (Card::Coral, _) => (104., 33., 9.),
            _ => (74., 19., 0.),
        };
        let (width, height) = (108., 150.);
        let middle = (left + width / 2., top + height / 2.);
        let (sin, cos) = (turn / 360. * TAU).sin_cos();
        let corner = |x: f32, y: f32| {
            let (dx, dy) = (x - middle.0, y - middle.1);
            (middle.0 + dx * cos - dy * sin, middle.1 + dx * sin + dy * cos)
        };
        let sheet = |x: f32, y: f32, width: f32, height: f32, round: f32| {
            [(x, y), (x + width, y), (x + width, y + height), (x, y + height)].map(|(x, y)| {
                let (x, y) = corner(x, y);
                (x, y, round)
            })
        };
        let shades = |top: u32, bottom: u32| {
            linear_gradient(180., linear_color_stop(rgb(top), 0.), linear_color_stop(rgb(bottom), 0.6))
        };
        let whole = sheet(left, top, width, height, 15.);
        match card {
            Card::Paper => {
                self.fill(&whole, white(), window);
                for (line, width) in [(26., 62.), (49., 42.)] {
                    let line = sheet(left + 21., top + line, width, 11., 5.);
                    self.fill(&line, rgb(0xA9BBDD), window);
                }
            }
            Card::Amber => self.fill(&whole, shades(0xFFD771, 0xFFB02A), window),
            Card::Coral => self.fill(&whole, shades(0xFF9474, 0xF65B38), window),
            Card::Color(color) => {
                self.fill(&whole, *color, window);
                let light = Hsla { l: (color.l + 0.14).min(1.), ..*color };
                self.fill(&sheet(left, top, width, 12., 6.), light, window);
            }
            Card::Picture(image) => {
                let bounds =
                    Bounds::new(self.at(left, top), size(px(width * self.scale), px(height * self.scale)));
                let whole = ObjectFit::Cover.get_bounds(bounds, image.size(0));
                let radius = px(15. * self.scale).into();
                if let Err(error) = window.paint_image(bounds, whole, radius, image.clone(), 0, false) {
                    log::warn!("a picture could not be drawn: {error}");
                }
            }
        }
    }
}

fn distance(a: (f32, f32), b: (f32, f32)) -> f32 {
    ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
}
