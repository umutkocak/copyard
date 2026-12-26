//! Images in a size that an assistant can look at.

use std::io::Cursor;

use image::{DynamicImage, ImageFormat, codecs::jpeg::JpegEncoder, imageops::FilterType};
use serde_json::{Value, json};

/// Assistants scale larger images down themselves.
const MAX_SIDE: u32 = 1_568;
/// Bytes of the file. Text in an image stays sharp in a PNG, but a photo gets too large.
const MAX_PNG: usize = 1 << 20;

/// The image as content of an answer. `None` when it cannot be read.
pub fn content(png: Vec<u8>) -> Option<Value> {
    let (kind, bytes) = fitting(png)?;
    Some(json!({ "type": "image", "data": base64(&bytes), "mimeType": kind }))
}

fn fitting(png: Vec<u8>) -> Option<(&'static str, Vec<u8>)> {
    let (width, height) =
        image::ImageReader::with_format(Cursor::new(&png), ImageFormat::Png).into_dimensions().ok()?;
    let is_small = width.max(height) <= MAX_SIDE;
    if is_small && png.len() <= MAX_PNG {
        return Some(("image/png", png));
    }
    let mut picture = image::load_from_memory_with_format(&png, ImageFormat::Png).ok()?;
    if !is_small {
        picture = picture.resize(MAX_SIDE, MAX_SIDE, FilterType::Triangle);
        let mut smaller = Vec::new();
        picture.write_to(&mut Cursor::new(&mut smaller), ImageFormat::Png).ok()?;
        if smaller.len() <= MAX_PNG {
            return Some(("image/png", smaller));
        }
    }
    let mut photo = Vec::new();
    on_white(&picture).write_with_encoder(JpegEncoder::new_with_quality(&mut photo, 85)).ok()?;
    Some(("image/jpeg", photo))
}

/// JPEG has no transparency, and what was behind it would turn black.
fn on_white(picture: &DynamicImage) -> DynamicImage {
    let mut picture = picture.to_rgba8();
    for pixel in picture.pixels_mut() {
        let [red, green, blue, alpha] = pixel.0.map(u32::from);
        let mix = |color: u32| ((color * alpha + 255 * (255 - alpha)) / 255) as u8;
        pixel.0 = [mix(red), mix(green), mix(blue), 255];
    }
    DynamicImage::ImageRgba8(picture).to_rgb8().into()
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let bits = three.iter().chain([&0, &0]).take(3).fold(0, |bits, byte| bits << 8 | usize::from(*byte));
        for place in 0..4 {
            let letter = char::from(LETTERS[bits >> (18 - 6 * place) & 63]);
            text.push(if place <= three.len() { letter } else { '=' });
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use image::{Rgba, RgbaImage};

    use super::*;

    fn png(picture: &RgbaImage) -> Vec<u8> {
        let mut png = Vec::new();
        picture.write_to(&mut Cursor::new(&mut png), ImageFormat::Png).unwrap();
        png
    }

    #[test]
    fn base64_is_padded() {
        for (bytes, text) in
            [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foobar", "Zm9vYmFy"), ("ÿ>", "w78+")]
        {
            assert_eq!(base64(bytes.as_bytes()), text);
        }
    }

    #[test]
    fn small_images_stay_as_they_are_and_large_ones_shrink() {
        let small = png(&RgbaImage::from_pixel(20, 10, Rgba([1, 2, 3, 255])));
        assert_eq!(fitting(small.clone()), Some(("image/png", small)));

        let wide = png(&RgbaImage::from_pixel(4_000, 100, Rgba([1, 2, 3, 255])));
        let (kind, wide) = fitting(wide).unwrap();
        let size = image::load_from_memory(&wide).unwrap();
        assert_eq!((kind, size.width(), size.height()), ("image/png", MAX_SIDE, 39));

        // Noise cannot be packed.
        let mut state = 1_u32;
        let noise = RgbaImage::from_fn(900, 900, |_, _| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            Rgba([(state >> 24) as u8, (state >> 16) as u8, (state >> 8) as u8, 255])
        });
        assert_eq!(fitting(png(&noise)).unwrap().0, "image/jpeg");
        assert_eq!(fitting(b"no image".to_vec()), None);
    }

    #[test]
    fn nothing_turns_black() {
        let glass = DynamicImage::ImageRgba8(RgbaImage::from_pixel(1, 1, Rgba([0, 0, 0, 0])));
        assert_eq!(on_white(&glass).to_rgb8().get_pixel(0, 0).0, [255; 3]);
    }
}
