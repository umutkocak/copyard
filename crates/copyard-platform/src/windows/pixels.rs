//! Turning rows of pixels into PNG files and back.

use image::{
    ExtendedColorType, ImageEncoder, ImageFormat, ImageResult, RgbaImage,
    codecs::png::{CompressionType, FilterType, PngEncoder},
};

/// How long a PNG may take to make.
#[derive(Clone, Copy, Debug)]
pub enum Effort {
    /// For copied images: a 4K screenshot has to be done in a blink.
    Fast,
    /// For small images that are kept, such as app icons.
    Small,
}

/// Four channels are red, green, blue and alpha; three are red, green and blue.
pub fn encode_png(width: u32, height: u32, pixels: &[u8], effort: Effort) -> ImageResult<Vec<u8>> {
    let has_alpha = pixels.len() as u64 == u64::from(width) * u64::from(height) * 4;
    let color = if has_alpha { ExtendedColorType::Rgba8 } else { ExtendedColorType::Rgb8 };
    let compression = match effort {
        Effort::Fast => CompressionType::Fast,
        Effort::Small => CompressionType::Best,
    };
    let mut png = Vec::new();
    PngEncoder::new_with_quality(&mut png, compression, FilterType::Adaptive)
        .write_image(pixels, width, height, color)?;
    Ok(png)
}

pub fn decode_png(png: &[u8]) -> ImageResult<RgbaImage> {
    image::load_from_memory_with_format(png, ImageFormat::Png).map(|image| image.into_rgba8())
}

/// Width and height from the header of a PNG, without decoding it.
pub fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    let header = png.strip_prefix(b"\x89PNG\r\n\x1a\n")?;
    let (kind, size) = (header.get(4..8)?, header.get(8..16)?);
    let number = |bytes: &[u8]| bytes.try_into().map(u32::from_be_bytes).ok();
    let (width, height) = (number(&size[..4])?, number(&size[4..])?);
    (kind == b"IHDR" && width > 0 && height > 0).then_some((width, height))
}

/// The PNG file at the start of `data`, without what may lie behind it. `None` when the file
/// is not complete.
pub fn trim_png(data: &[u8]) -> Option<&[u8]> {
    let mut end = 8;
    loop {
        // A chunk is its length, a name of four letters, the data and a checksum.
        let length = data.get(end..end + 4)?.try_into().map(u32::from_be_bytes).ok()?;
        let is_last = data.get(end + 4..end + 8)? == b"IEND";
        end = end.checked_add(length as usize)?.checked_add(12)?;
        if is_last {
            return data.get(..end);
        }
    }
}

/// Turns blue-first pixels of four bytes into red-first ones, or the other way round.
pub fn swap_red_and_blue(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
}

/// Undoes the multiplication with alpha that Windows applies to icons and layered bitmaps.
/// Pixels without any alpha at all are opaque ones from a program that ignored it.
pub fn straighten_alpha(pixels: &mut [u8]) {
    let (pixels, _) = pixels.as_chunks_mut::<4>();
    if pixels.iter().all(|pixel| pixel[3] == 0) {
        pixels.iter_mut().for_each(|pixel| pixel[3] = 255);
        return;
    }
    for pixel in pixels {
        let alpha = u32::from(pixel[3]);
        if alpha == 0 || alpha == 255 {
            continue;
        }
        for channel in &mut pixel[..3] {
            *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png_round_trip_with_and_without_alpha() {
        let rgba = [255, 0, 0, 255, 0, 255, 0, 128];
        let png = encode_png(2, 1, &rgba, Effort::Fast).unwrap();
        assert_eq!(png_size(&png), Some((2, 1)));
        assert_eq!(decode_png(&png).unwrap().as_raw(), &rgba);

        let png = encode_png(1, 2, &[1, 2, 3, 4, 5, 6], Effort::Small).unwrap();
        assert_eq!(decode_png(&png).unwrap().as_raw(), &[1, 2, 3, 255, 4, 5, 6, 255]);
    }

    #[test]
    fn png_size_rejects_what_is_not_a_png() {
        let png = encode_png(1, 1, &[0, 0, 0], Effort::Fast).unwrap();
        for data in [&b""[..], b"GIF89a", &png[..8], &png[..20], &[0; 64]] {
            assert_eq!(png_size(data), None);
        }
    }

    #[test]
    fn png_ends_at_its_last_chunk() {
        let png = encode_png(1, 1, &[1, 2, 3], Effort::Fast).unwrap();
        let padded = [png.as_slice(), &[0; 9]].concat();
        assert_eq!(trim_png(&padded), Some(png.as_slice()));
        for cut in 0..png.len() {
            assert_eq!(trim_png(&png[..cut]), None, "{cut}");
        }
        assert_eq!(trim_png(&[0xff; 64]), None);
    }

    #[test]
    fn alpha_is_straightened() {
        let mut pixels = [64, 32, 0, 128, 10, 20, 30, 255, 0, 0, 0, 0];
        straighten_alpha(&mut pixels);
        assert_eq!(pixels, [128, 64, 0, 128, 10, 20, 30, 255, 0, 0, 0, 0]);
    }

    #[test]
    fn missing_alpha_means_opaque() {
        let mut pixels = [1, 2, 3, 0, 4, 5, 6, 0];
        straighten_alpha(&mut pixels);
        assert_eq!(pixels, [1, 2, 3, 255, 4, 5, 6, 255]);
    }
}
