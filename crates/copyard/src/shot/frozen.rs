//! The picture of a screen while it is frozen, and other pictures made of pixels.

use std::sync::Arc;

use gpui::RenderImage;
use image::{Frame, RgbaImage};

use super::geometry::Area;

/// Bytes of a pixel: blue, green, red and opacity, the order graphics cards like best.
pub const PIXEL: usize = 4;

/// Makes a picture that GPUI can draw, without copying the pixels.
pub fn picture(width: i32, height: i32, pixels: Vec<u8>) -> Option<Arc<RenderImage>> {
    let image = RgbaImage::from_raw(u32::try_from(width).ok()?, u32::try_from(height).ok()?, pixels)?;
    Some(Arc::new(RenderImage::new(vec![Frame::new(image)])))
}

/// The pixels of a picture made with [`picture`].
pub fn pixels(image: &RenderImage) -> &[u8] {
    image.as_bytes(0).unwrap_or_default()
}

/// A screen as it was when the shortcut was pressed. The pixels exist once in our memory and
/// once on the graphics card.
#[derive(Clone)]
pub struct Frozen {
    image: Arc<RenderImage>,
    pub width: i32,
    pub height: i32,
}

impl Frozen {
    /// Takes the pixels of a capture. `None` when there are not as many as the size says.
    pub fn new(width: i32, height: i32, pixels: Vec<u8>) -> Option<Frozen> {
        if pixels.len() != width.max(0) as usize * height.max(0) as usize * PIXEL {
            return None;
        }
        Some(Frozen { image: picture(width, height, pixels)?, width, height })
    }

    pub fn image(&self) -> &Arc<RenderImage> {
        &self.image
    }

    pub fn area(&self) -> Area {
        Area::new(0, 0, self.width, self.height)
    }

    /// The pixels of one line inside an area that is completely on the screen.
    pub fn line(&self, area: Area, line: i32) -> &[u8] {
        let start = ((area.y + line) as usize * self.width as usize + area.x as usize) * PIXEL;
        &pixels(&self.image)[start..start + area.width as usize * PIXEL]
    }

    /// Red, green and blue of a pixel. Outside of the screen the nearest one counts.
    pub fn color(&self, x: i32, y: i32) -> [u8; 3] {
        let (x, y) = (x.clamp(0, self.width - 1), y.clamp(0, self.height - 1));
        let pixel = self.line(Area::new(x, y, 1, 1), 0);
        [pixel[2], pixel[1], pixel[0]]
    }

    /// A part of the picture, as pixels of its own.
    pub fn part(&self, area: Area) -> Option<Vec<u8>> {
        let area = area.cut(self.area()).filter(|cut| *cut == area)?;
        let mut pixels = Vec::with_capacity(area.width as usize * area.height as usize * PIXEL);
        for line in 0..area.height {
            pixels.extend_from_slice(self.line(area, line));
        }
        Some(pixels)
    }
}

/// A colour the way people write it, like `#2F66DE`.
pub fn hex([red, green, blue]: [u8; 3]) -> String {
    format!("#{red:02X}{green:02X}{blue:02X}")
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A picture in which every pixel tells where it is.
    pub fn numbered(width: i32, height: i32) -> Frozen {
        let pixels = (0..height)
            .flat_map(|y| {
                (0..width).flat_map(move |x| [x as u8, y as u8, (x / 256 * 16 + y / 256) as u8, 255])
            })
            .collect();
        Frozen::new(width, height, pixels).unwrap()
    }

    #[test]
    fn parts_are_cut_out_exactly() {
        let frozen = numbered(300, 40);
        let part = frozen.part(Area::new(290, 7, 3, 2)).unwrap();
        assert_eq!(part.len(), 3 * 2 * PIXEL);
        assert_eq!(part[..8], [34, 7, 16, 255, 35, 7, 16, 255]);
        assert_eq!(part[12..16], [34, 8, 16, 255]);
        assert!(frozen.part(Area::new(290, 7, 11, 2)).is_none(), "not all of it is there");
        assert_eq!(frozen.part(frozen.area()).unwrap(), pixels(frozen.image()));
    }

    #[test]
    fn colors_are_named() {
        let frozen = numbered(300, 40);
        assert_eq!(hex(frozen.color(260, 3)), "#100304");
        assert_eq!(frozen.color(-5, 99), frozen.color(0, 39));
    }

    #[test]
    fn a_picture_needs_all_its_pixels() {
        assert!(Frozen::new(10, 10, vec![0; 399]).is_none());
        assert!(Frozen::new(10, 10, vec![0; 400]).is_some());
    }
}
