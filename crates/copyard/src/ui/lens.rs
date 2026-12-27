//! What is behind the panel, seen through thick frosted glass.
//!
//! The glass of Windows only blurs. Liquid Glass bends the light, too: near its round edge, what is behind
//! it is pressed together and turned over, a little differently for each color. For that, Copyard needs the
//! picture behind its window. It takes one right before the panel opens, makes it small and soft at once,
//! keeps only that, in memory, and forgets it when the panel closes.
//!
//! The glass is frosted everywhere, so letters behind it become colors that flow around the edge. Letters
//! that can still be read there get in the way of those on the panel.
//!
//! The optics (the bevel, the bending by Snell's law, the tones and the light on the edges) follow
//! `glass.wgsl` of liquid-rust, <https://github.com/al1h3n/liquid-rust>, Apache License 2.0, which was
//! fitted to the glass of Apple. It runs on the graphics card there and on the processor here.

use std::sync::Arc;

use copyard_platform::window::Frame;
use gpui::RenderImage;

use crate::shot::picture;

/// Blue, green, red and opacity of every pixel, and where they are on the screen.
pub struct Backdrop {
    frame: Frame,
    pixels: Vec<u8>,
}

/// How far the round edge reaches into the glass, in points. What is written on a pane begins behind it.
const BEVEL: f32 = 16.;
/// How strongly the bevel bends the light, and how much more it bends blue than red.
const REFRACTION: f32 = 0.95;
const DISPERSION: f32 = 0.03;
/// The index of refraction of glass.
const GLASS: f32 = 1.5;
/// How far the edge scatters the light, and how much further the middle does, in points.
const HAZE: f32 = 2.7;
const FROST: f32 = 8.;
/// Glass looks dull without stronger colors behind it.
const VIVID: f32 = 1.35;
/// How far bright places are dimmed behind white text, and dark ones lifted behind black text.
const CALM: f32 = 0.56;
/// How much of the color of the pane the edge loses.
const BARE: f32 = 0.6;
/// The light inside of the edges, how far it reaches in points, and the bright line at the very edge.
const RIM: f32 = 0.16;
const RIM_REACH: f32 = 4.;
const LINE: f32 = 0.55;
/// The direction to the light: above, a little to the left.
const LIGHT: (f32, f32) = (-0.28, -0.96);

/// The color of the panes, which lies on what is behind them.
#[derive(Clone, Copy, Debug)]
pub struct Tint {
    /// Blue, green and red, from 0 to 255.
    pub color: [f32; 3],
    pub opacity: f32,
    pub dark: bool,
}

/// A pane on the screen, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pane {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
}

impl Pane {
    /// Whether the view through one is good enough for the other, because it only moved a little.
    pub fn is_near(&self, other: &Pane, scale: f32) -> bool {
        let near = |one: f32, other: f32, by: f32| (one - other).abs() <= by * scale;
        near(self.width, other.width, 0.5)
            && near(self.height, other.height, 0.5)
            && near(self.left, other.left, 2.)
            && near(self.top, other.top, 2.)
    }
}

impl Backdrop {
    pub fn new(frame: Frame, pixels: Vec<u8>) -> Option<Backdrop> {
        let (width, height) = (usize::try_from(frame.width).ok()?, usize::try_from(frame.height).ok()?);
        (width > 1 && height > 1 && pixels.len() == 4 * width * height).then_some(Backdrop { frame, pixels })
    }
}

/// The value at a place between four others.
fn mixed(x: f32, y: f32, width: usize, height: usize, value: impl Fn(usize, usize) -> f32) -> f32 {
    let (x, y) = (x.clamp(0., (width - 1) as f32), y.clamp(0., (height - 1) as f32));
    let (left, top) = (x as usize, y as usize);
    let (right, bottom) = ((left + 1).min(width - 1), (top + 1).min(height - 1));
    let (across, down) = (x - left as f32, y - top as f32);
    let upper = value(left, top) * (1. - across) + value(right, top) * across;
    let lower = value(left, bottom) * (1. - across) + value(right, bottom) * across;
    upper * (1. - down) + lower * down
}

/// A smaller picture, with its colors as numbers.
#[derive(Clone)]
struct Soft {
    width: usize,
    height: usize,
    /// How many pixels of the backdrop one of these is wide.
    step: f32,
    colors: Vec<[f32; 3]>,
}

impl Soft {
    fn of(backdrop: &Backdrop, scale: f32) -> Soft {
        // Nobody sees the pixels that are missing, because they are blurred anyway.
        let step = if scale >= 1.5 { 4 } else { 3 };
        let (wide, high) = (backdrop.frame.width as usize, backdrop.frame.height as usize);
        let (width, height) = (wide.div_ceil(step), high.div_ceil(step));
        let mut colors = vec![[0_f32; 3]; width * height];
        for (y, row) in colors.chunks_mut(width).enumerate() {
            for (x, color) in row.iter_mut().enumerate() {
                let (mut sum, mut count) = ([0_u32; 3], 0);
                for line in (y * step..(y + 1) * step).take_while(|line| *line < high) {
                    for column in (x * step..(x + 1) * step).take_while(|column| *column < wide) {
                        let at = 4 * (line * wide + column);
                        (0..3).for_each(|part| sum[part] += u32::from(backdrop.pixels[at + part]));
                        count += 1;
                    }
                }
                *color = sum.map(|part| part as f32 / count.max(1) as f32);
            }
        }
        Soft { width, height, step: step as f32, colors }
    }

    /// `by` is in physical pixels of the screen.
    fn blurred(mut self, by: f32) -> Soft {
        let reach = ((by / self.step).round() as usize).max(1);
        for _ in 0..2 {
            self.blur_rows(reach);
            self.turn();
            self.blur_rows(reach);
            self.turn();
        }
        self
    }

    /// Every color becomes the mean of those at its left and right.
    fn blur_rows(&mut self, reach: usize) {
        let width = self.width;
        for row in self.colors.chunks_mut(width) {
            let before = row.to_vec();
            let at = |x: isize| before[x.clamp(0, width as isize - 1) as usize];
            let reach = reach as isize;
            let mut sum = [0_f32; 3];
            for x in -reach..=reach {
                (0..3).for_each(|part| sum[part] += at(x)[part]);
            }
            let share = 1. / (2 * reach + 1) as f32;
            for (x, color) in row.iter_mut().enumerate() {
                *color = sum.map(|part| part * share);
                let (next, last) = (at(x as isize + reach + 1), at(x as isize - reach));
                (0..3).for_each(|part| sum[part] += next[part] - last[part]);
            }
        }
    }

    /// Rows become columns, so that one blur is enough for both.
    fn turn(&mut self) {
        let (width, height) = (self.width, self.height);
        let before = std::mem::take(&mut self.colors);
        self.colors = vec![[0.; 3]; before.len()];
        for (x, column) in self.colors.chunks_mut(height).enumerate() {
            column.iter_mut().enumerate().for_each(|(y, color)| *color = before[y * width + x]);
        }
        (self.width, self.height) = (height, width);
    }

    /// One part of the color at a place of the backdrop.
    fn at(&self, x: f32, y: f32, part: usize) -> f32 {
        let color = |x: usize, y: usize| self.colors[y * self.width + x][part];
        mixed(x / self.step - 0.5, y / self.step - 0.5, self.width, self.height, color)
    }
}

/// A part of a pane, in physical pixels from its corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// What is seen through a pane, in the order in which it is painted.
#[derive(Clone)]
pub struct Seen {
    pub parts: Vec<(Part, Arc<RenderImage>)>,
}

/// Glass for all panes of a window.
pub struct Lens {
    edge: Soft,
    middle: Soft,
    scale: f32,
}

impl Lens {
    pub fn new(backdrop: Backdrop, scale: f32) -> Lens {
        let edge = Soft::of(&backdrop, scale).blurred(HAZE * scale);
        let middle = edge.clone().blurred(FROST * scale);
        Lens { edge, middle, scale }
    }

    /// What one sees through a pane of the window, with its color on top. `None` when it has no size.
    ///
    /// Behind a dark pane nothing is bright, and behind a light one nothing is dark, so that text on it can
    /// be read whatever is there.
    ///
    /// The middle is blurred, so a small picture of it is enough. Every pixel counts only where the edge
    /// bends the light much. That is an eighth of the work and of the memory.
    pub fn through(&self, pane: Pane, tint: Tint) -> Option<Seen> {
        let (width, height) = (pane.width.round() as i32, pane.height.round() as i32);
        if width < 1 || height < 1 {
            return None;
        }
        let edge = (0.7 * BEVEL * self.scale).ceil() as i32;
        let step = self.middle.step;
        let mut parts = Vec::with_capacity(5);
        let small = (width as f32 / step, height as f32 / step);
        let whole = Part { left: 0, top: 0, width, height };
        parts.push((whole, self.draw(&pane, whole, (small.0.ceil() as i32, small.1.ceil() as i32), tint)?));
        let (across, down) = (edge.min(width), edge.min(height));
        let between = height - 2 * down;
        let edges = [
            Part { left: 0, top: 0, width, height: down },
            Part { left: 0, top: height - down, width, height: down },
            Part { left: 0, top: down, width: across, height: between },
            Part { left: width - across, top: down, width: across, height: between },
        ];
        for part in edges.into_iter().filter(|part| part.height > 0) {
            parts.push((part, self.draw(&pane, part, (part.width, part.height), tint)?));
        }
        Some(Seen { parts })
    }

    /// Draws a part of a pane with this many pixels.
    fn draw(&self, pane: &Pane, part: Part, size: (i32, i32), tint: Tint) -> Option<Arc<RenderImage>> {
        let (width, height) = (size.0 as usize, size.1 as usize);
        let (wide, high) = (part.width as f32 / width as f32, part.height as f32 / height as f32);
        let mut pixels = vec![0_u8; 4 * width * height];
        for (y, row) in pixels.chunks_mut(4 * width).enumerate() {
            let y = part.top as f32 + (y as f32 + 0.5) * high;
            for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let x = part.left as f32 + (x as f32 + 0.5) * wide;
                let color = self.color(pane, x, y, tint);
                let [blue, green, red] = color.map(|part| part.clamp(0., 255.) as u8);
                // The corners of the pane are cut out here, because a part of it alone has no room for
                // them.
                let cover = (depth(pane, x, y).0 + 0.5).clamp(0., 1.);
                *pixel = [blue, green, red, (255. * cover) as u8];
            }
        }
        picture(size.0, size.1, pixels)
    }

    fn color(&self, pane: &Pane, x: f32, y: f32, tint: Tint) -> [f32; 3] {
        let bevel = (BEVEL * self.scale).min(pane.width / 2.).min(pane.height / 2.);
        let (inside, away) = depth(pane, x, y);
        let (place_x, place_y) = (pane.left + x, pane.top + y);
        // 0 where the glass is flat, 1 at its very edge.
        let near = 1. - (inside / bevel).clamp(0., 1.);
        let color = if near > 0. {
            let (slope, hazy) = (slope(1. - near), smooth(near));
            [0, 1, 2].map(|part| {
                let index = GLASS + DISPERSION * (1. - part as f32);
                let moved = REFRACTION * bevel * bent(slope, index);
                let (x, y) = (place_x - away.0 * moved, place_y - away.1 * moved);
                self.middle.at(x, y, part) * (1. - hazy) + self.edge.at(x, y, part) * hazy
            })
        } else {
            [0, 1, 2].map(|part| self.middle.at(place_x, place_y, part))
        };
        let vivid = saturated(color, VIVID);
        let calm = calmed(vivid, tint.dark, CALM * (1. - near * 0.4));
        let opacity = tint.opacity * (1. - BARE * near * near);
        let face = [0, 1, 2].map(|part| calm[part] * (1. - opacity) + tint.color[part] * opacity);
        if inside < 6. * RIM_REACH * self.scale { self.lit(face, pane, x, y, inside, away) } else { face }
    }

    /// Light falls on glass from above and leaves it below, so two edges that face each other are bright.
    fn lit(&self, color: [f32; 3], pane: &Pane, x: f32, y: f32, inside: f32, away: (f32, f32)) -> [f32; 3] {
        const SPREAD: f32 = 0.35;
        let facing = away.0 * LIGHT.0 + away.1 * LIGHT.1;
        let share = match facing > 0. {
            true => SPREAD + (1. - SPREAD) * facing * facing,
            false => SPREAD + (0.45 - SPREAD) * facing * facing,
        };
        // A brighter copy of what is there, so that the line takes on its color.
        let line = (-inside / (0.8 * self.scale)).exp() * share * LINE;
        let bright = saturated(color, 1.8).map(|part| (part * 1.45 + 70.).min(255.));
        // The soft glow: what a shadow would be if the light came from the inside.
        let far = 40. * self.scale;
        let glow = |sign: f32| {
            let moved = (x - sign * -LIGHT.0 * far, y - sign * -LIGHT.1 * far);
            let hole = -depth(pane, moved.0, moved.1).0 - far;
            share_outside(hole / (RIM_REACH * self.scale))
        };
        let glow = RIM * 255. * (glow(1.) + 0.6 * glow(-1.));
        [0, 1, 2].map(|part| color[part] * (1. - line) + bright[part] * line + glow)
    }
}

/// How steep the edge is, from its rim at 0 to the flat glass at 1. Its profile is a squircle, which goes
/// over into the flat part without a crease.
fn slope(place: f32) -> f32 {
    let far = 1. - place;
    let cube = far * far * far;
    cube * (1. - cube * far).max(1e-5).powf(-0.75)
}

/// From 0 to 1 without a corner at either end.
fn smooth(share: f32) -> f32 {
    share * share * (3. - 2. * share)
}

/// How far a ray from straight above is moved aside in glass of thickness 1, by Snell's law.
fn bent(slope: f32, index: f32) -> f32 {
    let angle = slope.atan();
    (angle - (angle.sin() / index).clamp(-1., 1.).asin()).tan()
}

/// The share of a blurred half that lies on the other side.
fn share_outside(distance: f32) -> f32 {
    let far = (distance / std::f32::consts::SQRT_2).clamp(-4., 4.);
    0.5 + 0.5 * (far * (std::f32::consts::FRAC_2_SQRT_PI + 0.1003 * far * far)).tanh()
}

fn saturated(color: [f32; 3], strength: f32) -> [f32; 3] {
    let gray = 0.11 * color[0] + 0.59 * color[1] + 0.3 * color[2];
    color.map(|part| (gray + (part - gray) * strength).clamp(0., 255.))
}

fn calmed(color: [f32; 3], dark: bool, strength: f32) -> [f32; 3] {
    let light = (0.114 * color[0] + 0.587 * color[1] + 0.299 * color[2]) / 255.;
    color.map(|part| match dark {
        true => part * (1. - strength * light),
        false => 255. - (255. - part) * (1. - strength * (1. - light)),
    })
}

/// How far a place is inside of the pane, and the direction to the nearest edge.
fn depth(pane: &Pane, x: f32, y: f32) -> (f32, (f32, f32)) {
    let (half_width, half_height) = (pane.width / 2., pane.height / 2.);
    let radius = pane.radius.min(half_width).min(half_height);
    let (from_middle_x, from_middle_y) = (x - half_width, y - half_height);
    let (over_x, over_y) =
        (from_middle_x.abs() - (half_width - radius), from_middle_y.abs() - (half_height - radius));
    let (sign_x, sign_y) = (from_middle_x.signum(), from_middle_y.signum());
    if over_x > 0. && over_y > 0. {
        let length = over_x.hypot(over_y).max(0.001);
        return (radius - length, (sign_x * over_x / length, sign_y * over_y / length));
    }
    if over_x > over_y { (radius - over_x, (sign_x, 0.)) } else { (radius - over_y, (0., sign_y)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PANE: Pane = Pane { left: 40., top: 30., width: 200., height: 120., radius: 18. };

    /// Dark at the left and bright at the right.
    fn hillside() -> Backdrop {
        let (width, height) = (300, 200);
        let pixels = (0..height)
            .flat_map(|_| (0..width).flat_map(move |x| [(x * 255 / width) as u8; 3].into_iter().chain([255])))
            .collect();
        Backdrop::new(Frame { x: 0, y: 0, width, height }, pixels).unwrap()
    }

    const CLEAR: Tint = Tint { color: [0.; 3], opacity: 0., dark: true };

    #[test]
    fn the_middle_is_clear_and_the_edge_bends() {
        let lens = Lens::new(hillside(), 1.);
        // Dimmed alike everywhere, so only the places count.
        let gray = |x: f32| lens.color(&PANE, x, 60., CLEAR)[2];
        let falls = (60..140).map(|x| gray(x as f32)).collect::<Vec<_>>();
        assert!(falls.is_sorted(), "straight through in the middle");
        // Glass bends the light toward its middle, most at the very edge, and blue more than red.
        assert!(bent(slope(0.), GLASS) > 1.1 && bent(slope(1.), GLASS) == 0.);
        assert!(bent(slope(0.1), GLASS) > bent(slope(0.4), GLASS));
        assert!(bent(slope(0.1), GLASS + DISPERSION) > bent(slope(0.1), GLASS));
    }

    #[test]
    fn text_can_be_read_over_white_and_black() {
        assert!(calmed([255.; 3], true, CALM)[0] < 120.);
        assert!(calmed([0.; 3], false, CALM)[0] > 135.);
        // What already fits stays as it is.
        let same = (calmed([0.; 3], true, CALM), calmed([255.; 3], false, CALM));
        assert_eq!(same, ([0.; 3], [255.; 3]));
    }

    #[test]
    fn every_place_knows_its_edge() {
        assert_eq!(depth(&PANE, 100., 1.), (1., (0., -1.)));
        assert_eq!(depth(&PANE, 198., 60.), (2., (1., 0.)));
        let (inside, away) = depth(&PANE, 18. - 9., 18. - 12.);
        assert!((inside - 3.).abs() < 0.01 && (away.0 + 0.6).abs() < 0.01 && (away.1 + 0.8).abs() < 0.01);
    }

    #[test]
    fn a_picture_of_another_size_is_refused() {
        let frame = Frame { x: 0, y: 0, width: 10, height: 10 };
        assert!(Backdrop::new(frame, vec![0; 12]).is_none());
        assert!(Backdrop::new(Frame { width: -1, ..frame }, Vec::new()).is_none());
        let lens = Lens::new(hillside(), 1.5);
        assert!(lens.through(Pane { width: 0., ..PANE }, CLEAR).is_none());
        assert!(lens.through(PANE, CLEAR).is_some());
    }
}
