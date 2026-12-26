//! Puts the picture and everything drawn on it together, at the full resolution of the
//! screen.

use std::sync::Arc;

use gpui::{RenderImage, SvgRenderer};
use image::{
    ExtendedColorType, ImageEncoder,
    codecs::png::{CompressionType, FilterType, PngEncoder},
};

use super::{
    drawing::Mark,
    frozen::{Frozen, PIXEL, picture, pixels},
    geometry::Area,
    outline,
    stamp::{self, Stamp},
    style::{INKS, Tool},
};

/// All that is needed for the final picture. Can be handed to another thread.
pub struct Order {
    pub frozen: Frozen,
    pub area: Area,
    pub scale: f32,
    /// The blurred and the marked parts exactly as they were shown, from the lowest to the
    /// highest.
    pub patches: Vec<Stamp>,
    /// Everything else with its number, from the lowest to the highest.
    pub marks: Vec<(Arc<Mark>, usize)>,
    pub renderer: SvgRenderer,
}

/// A finished picture: red, green and blue for every pixel.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Order {
    /// Draws everything. `None` when the area is not on the screen, or when something cannot be
    /// drawn: nobody should send a picture that lacks what they drew on it.
    pub fn picture(&self) -> Option<Picture> {
        let mut pixels = self.frozen.part(self.area)?;
        for patch in &self.patches {
            lay(&mut pixels, self.area, &patch.image, patch.area);
        }
        let pieces: String = self.marks.iter().map(|(mark, number)| svg(mark, *number, self.scale)).collect();
        if !pieces.is_empty() {
            let drawn = stamp::draw(&pieces, self.area, &self.renderer)?;
            lay(&mut pixels, self.area, &drawn, self.area);
        }
        let colors = pixels.as_chunks::<PIXEL>().0.iter().flat_map(|[b, g, r, _]| [*r, *g, *b]).collect();
        Some(Picture { width: self.area.width as u32, height: self.area.height as u32, pixels: colors })
    }
}

fn svg(mark: &Mark, number: usize, scale: f32) -> String {
    match mark.tool {
        Tool::Blur | Tool::Marker => String::new(),
        Tool::Text | Tool::Number => stamp::svg(mark, number, scale),
        _ => {
            let color = INKS[mark.ink.min(INKS.len() - 1)].css();
            outline::outlines(mark, scale).iter().map(|outline| outline.svg(&color)).collect()
        }
    }
}

/// Lays a picture over the pixels of an area.
pub fn lay(pixels_below: &mut [u8], below: Area, image: &RenderImage, at: Area) {
    let Some(shared) = at.cut(below) else { return };
    let above = pixels(image);
    let start = |area: Area, line: i32| {
        ((shared.y - area.y + line) as usize * area.width as usize + (shared.x - area.x) as usize) * PIXEL
    };
    let length = shared.width as usize * PIXEL;
    for line in 0..shared.height {
        let (from, to) = (start(at, line), start(below, line));
        let (Some(above), Some(target)) =
            (above.get(from..from + length), pixels_below.get_mut(to..to + length))
        else {
            return;
        };
        for (above, target) in above.as_chunks::<PIXEL>().0.iter().zip(target.as_chunks_mut::<PIXEL>().0) {
            let opacity = u32::from(above[3]);
            match opacity {
                0 => {}
                255 => *target = *above,
                _ => {
                    for part in 0..3 {
                        let mixed =
                            u32::from(above[part]) * opacity + u32::from(target[part]) * (255 - opacity);
                        target[part] = ((mixed + 127) / 255) as u8;
                    }
                }
            }
        }
    }
}

impl Picture {
    /// The picture in the form GPUI draws.
    pub fn image(&self) -> Option<Arc<RenderImage>> {
        let pixels = self.pixels.as_chunks::<3>().0.iter().flat_map(|[r, g, b]| [*b, *g, *r, 255]);
        picture(self.width as i32, self.height as i32, pixels.collect())
    }

    /// A PNG file, made as fast as possible. A picture of the whole screen has to be on the
    /// clipboard before the user presses paste.
    pub fn png(&self) -> image::ImageResult<Vec<u8>> {
        let mut png = Vec::with_capacity(self.pixels.len() / 4);
        PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Adaptive).write_image(
            &self.pixels,
            self.width,
            self.height,
            ExtendedColorType::Rgb8,
        )?;
        Ok(png)
    }
}

#[cfg(test)]
mod tests {
    use gpui::point;

    use super::*;
    use crate::{
        shot::{
            frozen::{picture, tests::numbered},
            geometry::Spot,
            marker,
            style::{Size, Style},
        },
        ui::icon::Assets,
    };

    /// Red, small, at two spots.
    fn mark(tool: Tool, from: Spot, to: Spot) -> Mark {
        let mut mark = Mark::new(tool, from, Style { tool: None, ink: 0, size: Size::Small });
        if mark.spots.len() == 2 || tool.is_freehand() {
            mark.spots = vec![from, to];
        }
        mark
    }

    fn order(frozen: Frozen, area: Area, marks: Vec<Mark>) -> Order {
        Order {
            frozen,
            area,
            scale: 1.5,
            patches: Vec::new(),
            marks: marks.into_iter().map(|mark| (Arc::new(mark), 1)).collect(),
            renderer: SvgRenderer::new(Arc::new(Assets)),
        }
    }

    fn color(picture: &Picture, x: usize, y: usize) -> [u8; 3] {
        let start = (y * picture.width as usize + x) * 3;
        picture.pixels[start..start + 3].try_into().unwrap()
    }

    fn red() -> [u8; 3] {
        let red = INKS[0].color();
        [red.r, red.g, red.b].map(|part| (part * 255.).round() as u8)
    }

    #[test]
    fn an_untouched_picture_has_the_pixels_of_the_screen() {
        let frozen = numbered(600, 400);
        let picture = order(frozen.clone(), Area::new(290, 120, 37, 19), Vec::new()).picture().unwrap();
        assert_eq!((picture.width, picture.height), (37, 19));
        for (x, y) in [(0, 0), (36, 0), (0, 18), (36, 18), (17, 9)] {
            assert_eq!(color(&picture, x, y), frozen.color(290 + x as i32, 120 + y as i32), "{x}, {y}");
        }
    }

    #[test]
    fn a_line_is_where_it_was_drawn_and_nowhere_else() {
        let frozen = numbered(600, 400);
        // Three pixels thick, from 100 to 200 on the screen.
        let line = mark(Tool::Line, point(100., 150.5), point(200., 150.5));
        let picture = order(frozen.clone(), Area::new(90, 140, 200, 40), vec![line]).picture().unwrap();
        assert_eq!(color(&picture, 60, 10), red());
        assert_eq!(color(&picture, 60, 9), red());
        assert_eq!(color(&picture, 60, 11), red());
        assert_eq!(color(&picture, 60, 13), frozen.color(150, 153), "below the line");
        assert_eq!(color(&picture, 150, 10), frozen.color(240, 150), "behind its end");
    }

    #[test]
    fn what_reaches_over_the_edge_is_cut_off() {
        let frozen = numbered(600, 400);
        let line = mark(Tool::Line, point(0., 100.5), point(600., 100.5));
        let picture = order(frozen, Area::new(300, 100, 50, 20), vec![line]).picture().unwrap();
        assert_eq!((picture.width, picture.height), (50, 20));
        assert_eq!([color(&picture, 0, 0), color(&picture, 49, 0)], [red(), red()]);
    }

    #[test]
    fn patches_replace_what_is_below_them() {
        let frozen = numbered(600, 400);
        let mut order = order(frozen.clone(), Area::new(100, 100, 60, 40), Vec::new());
        // Half of it is outside of the selection.
        let area = Area::new(140, 110, 40, 10);
        let image =
            picture(40, 10, vec![7; 40 * 10 * PIXEL].iter().enumerate().map(opaque).collect()).unwrap();
        order.patches.push(Stamp { area, image });
        let picture = order.picture().unwrap();
        assert_eq!([color(&picture, 40, 10), color(&picture, 59, 19)], [[7; 3], [7; 3]]);
        assert_eq!(color(&picture, 39, 10), frozen.color(139, 110));
        assert_eq!(color(&picture, 40, 20), frozen.color(140, 120));
    }

    fn opaque((index, value): (usize, &u8)) -> u8 {
        if index % PIXEL == 3 { 255 } else { *value }
    }

    #[test]
    fn ink_keeps_what_is_black_and_colours_what_is_white() {
        let (width, height) = (200, 60);
        let half = |index: usize| if index / PIXEL % width < 100 { 255 } else { 0 };
        let pixels = (0..width * height * PIXEL).map(|index| opaque((index, &half(index)))).collect();
        let frozen = Frozen::new(width as i32, height as i32, pixels).unwrap();
        let ink = Mark { ink: 1, ..mark(Tool::Marker, point(20., 30.), point(160., 30.)) };
        let area = frozen.area();
        let renderer = SvgRenderer::new(Arc::new(Assets));
        let mut order = order(frozen.clone(), area, Vec::new());
        order.patches.extend(marker::inked(&frozen, &[], &ink, area, 1.5, &renderer));
        let picture = order.picture().unwrap();
        let [red, green, blue] = color(&picture, 60, 30);
        assert!(red > 230 && green < red && blue < 150, "amber on white: {red} {green} {blue}");
        assert_eq!(color(&picture, 130, 30), [0; 3], "black letters stay black");
        assert_eq!(color(&picture, 60, 55), [255; 3], "nothing beside the line");
    }

    #[test]
    fn text_and_numbers_are_in_the_picture() {
        let frozen = Frozen::new(300, 100, vec![255; 300 * 100 * PIXEL]).unwrap();
        let mut text = mark(Tool::Text, point(20., 20.), point(20., 20.));
        text.text = "A < B & C".into();
        let dot = mark(Tool::Number, point(250., 50.), point(250., 50.));
        let picture = order(frozen, Area::new(0, 0, 300, 100), vec![text, dot]).picture().unwrap();
        let drawn = |from: usize, to: usize| {
            (0..100)
                .flat_map(|y| (from..to).map(move |x| (x, y)))
                .filter(|(x, y)| color(&picture, *x, *y) == red())
                .count()
        };
        assert!(drawn(0, 200) > 60, "letters");
        assert!(drawn(230, 270) > 300, "a dot");
        assert_eq!(drawn(200, 230), 0, "nothing between them");
    }

    #[test]
    fn letters_that_nothing_can_draw_are_left_out() {
        let picture = |text: &str| {
            let frozen = Frozen::new(300, 100, vec![255; 300 * 100 * PIXEL]).unwrap();
            let arrow = mark(Tool::Arrow, point(20., 80.), point(200., 80.));
            let words = Mark { text: text.into(), ..mark(Tool::Text, point(20., 20.), point(20., 20.)) };
            order(frozen, Area::new(0, 0, 300, 100), vec![arrow, words]).picture().unwrap()
        };
        let usual = picture("Hello");
        assert!(usual.pixels.as_chunks::<3>().0.iter().filter(|pixel| **pixel == red()).count() > 300);
        assert!(picture("He\u{fffe}l\u{1}lo\u{ffff}") == usual);
    }

    #[test]
    fn a_text_on_the_screen_has_room_for_its_tabs() {
        let renderer = SvgRenderer::new(Arc::new(Assets));
        let width = |text: &str| {
            let words = Mark { text: text.into(), ..mark(Tool::Text, point(0., 0.), point(0., 0.)) };
            stamp::stamp(&words, 1, 1.5, &renderer).unwrap().area.width
        };
        assert_eq!(width("\ta\tb"), width("    a    b"));
        assert_eq!(width(&"W".repeat(1_000)), 16_384, "the graphics card has a limit");
    }

    #[test]
    fn a_png_brings_back_every_pixel() {
        let picture = order(numbered(300, 200), Area::new(10, 10, 255, 150), Vec::new()).picture().unwrap();
        let read = image::load_from_memory(&picture.png().unwrap()).unwrap().to_rgb8();
        assert_eq!((read.width(), read.height()), (255, 150));
        assert_eq!(read.into_raw(), picture.pixels);
    }
}
