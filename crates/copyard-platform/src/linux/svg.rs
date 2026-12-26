//! Drawing SVG icons as pixels.

use image::RgbaImage;
use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg::{Options, Tree},
};

/// Draws an SVG so that its longer side has `size` pixels. Letters are left out, because that would
/// take all fonts of the system. A drawing with nothing else in it is as good as none.
pub fn draw(svg: &[u8], size: u32) -> Option<RgbaImage> {
    let tree = Tree::from_data(svg, &Options::default())
        .inspect_err(|error| log::debug!("an SVG icon could not be read: {error}"))
        .ok()?;
    let (width, height) = (tree.size().width(), tree.size().height());
    let scale = size as f32 / width.max(height);
    let pixels = |length: f32| ((length * scale).round() as u32).clamp(1, size.max(1));
    let mut canvas = Pixmap::new(pixels(width), pixels(height))?;
    resvg::render(&tree, Transform::from_scale(scale, scale), &mut canvas.as_mut());
    if canvas.pixels().iter().all(|pixel| pixel.alpha() == 0) {
        return None;
    }
    let bytes = canvas.pixels().iter().flat_map(|pixel| {
        let color = pixel.demultiply();
        [color.red(), color.green(), color.blue(), color.alpha()]
    });
    RgbaImage::from_raw(canvas.width(), canvas.height(), bytes.collect())
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    #[test]
    fn draws_in_the_wanted_size_and_colour() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10">
            <rect width="10" height="10" fill="#804020" fill-opacity="0.5"/></svg>"##;
        let picture = draw(svg, 40).unwrap();
        assert_eq!(picture.dimensions(), (40, 20));
        let Rgba([red, _, _, alpha]) = *picture.get_pixel(5, 5);
        assert!(red.abs_diff(0x80) < 3 && alpha.abs_diff(0x80) < 3, "{red} {alpha}");
        assert_eq!(picture.get_pixel(30, 5).0[3], 0);
    }

    /// Such is the icon of XTerm.
    #[test]
    fn letters_alone_are_no_icon() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48">
            <text x="2" y="46" font-size="60">X</text></svg>"#;
        assert!(draw(svg, 48).is_none());
    }

    #[test]
    fn broken_files_give_nothing() {
        assert!(draw(b"", 64).is_none());
        assert!(draw(b"<html></html>", 64).is_none());
    }
}
