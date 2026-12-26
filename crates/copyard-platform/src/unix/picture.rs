//! Pictures from other programs, always as PNG.

use std::io::Cursor;

use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, ImageResult, RgbaImage,
    imageops::{self, FilterType},
};

/// Whether a picture of this size stays within `max_pixels` bytes, at four bytes a pixel.
pub fn fits((width, height): (u32, u32), max_pixels: u64) -> bool {
    (u64::from(width) * u64::from(height)).saturating_mul(4) <= max_pixels
}

/// The picture as PNG: unchanged when it already is one, converted when it is not. `None`
/// when it has more than `max_pixels` bytes of pixels or cannot be read.
pub fn to_png(bytes: Vec<u8>, max_pixels: u64) -> Option<Vec<u8>> {
    let format = image::guess_format(&bytes).ok()?;
    let size = ImageReader::with_format(Cursor::new(&bytes), format).into_dimensions().ok()?;
    if !fits(size, max_pixels) {
        return None;
    }
    if format == ImageFormat::Png {
        return Some(bytes);
    }
    decode(&bytes, format).and_then(|picture| encode(&picture)).ok()
}

pub fn encode(picture: &DynamicImage) -> ImageResult<Vec<u8>> {
    let mut png = Vec::new();
    picture.write_to(&mut Cursor::new(&mut png), ImageFormat::Png)?;
    Ok(png)
}

/// Fits a picture into a transparent square of `size` pixels. Small ones are not enlarged.
pub fn square_png(picture: RgbaImage, size: u32) -> Option<Vec<u8>> {
    let picture = DynamicImage::from(picture);
    let picture = if picture.width() > size || picture.height() > size {
        picture.resize(size, size, FilterType::CatmullRom)
    } else {
        picture
    };
    let side = picture.width().max(picture.height());
    let mut square = RgbaImage::new(side, side);
    let left = (side - picture.width()) / 2;
    let top = (side - picture.height()) / 2;
    imageops::overlay(&mut square, &picture.into_rgba8(), left.into(), top.into());
    encode(&square.into()).ok()
}

/// Decodes and turns photos the way the camera was held: PNG does not carry that note.
fn decode(bytes: &[u8], format: ImageFormat) -> ImageResult<DynamicImage> {
    let mut decoder = ImageReader::with_format(Cursor::new(bytes), format).into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut picture = DynamicImage::from_decoder(decoder)?;
    picture.apply_orientation(orientation);
    Ok(picture)
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    fn sample(format: ImageFormat) -> Vec<u8> {
        let picture = RgbaImage::from_fn(5, 3, |x, y| Rgba([x as u8 * 50, y as u8 * 80, 7, 255]));
        let mut bytes = Vec::new();
        DynamicImage::from(picture).into_rgb8().write_to(&mut Cursor::new(&mut bytes), format).unwrap();
        bytes
    }

    #[test]
    fn png_stays_untouched() {
        let png = sample(ImageFormat::Png);
        assert_eq!(to_png(png.clone(), 1000), Some(png));
    }

    #[test]
    fn other_formats_are_converted() {
        for format in [ImageFormat::Bmp, ImageFormat::Jpeg, ImageFormat::Gif, ImageFormat::WebP] {
            let png = to_png(sample(format), 1000).unwrap();
            let picture = image::load_from_memory_with_format(&png, ImageFormat::Png).unwrap();
            assert_eq!((picture.width(), picture.height()), (5, 3), "{format:?}");
        }
    }

    #[test]
    fn too_many_pixels_are_refused() {
        assert_eq!(to_png(sample(ImageFormat::Png), 5 * 3 * 4), Some(sample(ImageFormat::Png)));
        assert_eq!(to_png(sample(ImageFormat::Png), 5 * 3 * 4 - 1), None);
        assert!(!fits((u32::MAX, u32::MAX), u64::MAX - 1));
    }

    #[test]
    fn broken_data_is_refused() {
        assert_eq!(to_png(Vec::new(), 1000), None);
        assert_eq!(to_png(b"not a picture".to_vec(), 1000), None);
        let half = sample(ImageFormat::Bmp)[..40].to_vec();
        assert_eq!(to_png(half, 1000), None);
    }

    #[test]
    fn makes_squares() {
        let size = |width, height| {
            let png = square_png(RgbaImage::new(width, height), 64).unwrap();
            let picture = image::load_from_memory(&png).unwrap();
            (picture.width(), picture.height())
        };
        assert_eq!(size(128, 128), (64, 64));
        assert_eq!(size(256, 64), (64, 64));
        assert_eq!(size(16, 32), (32, 32));
    }
}
