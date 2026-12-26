//! Images: their size, what makes two of them the same, and their small version.

use std::{borrow::Cow, io::Cursor};

use image::{
    DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageFormat, ImageReader, ImageResult,
    RgbaImage,
    codecs::png::{CompressionType, FilterType as PngFilter, PngEncoder},
    imageops::{self, FilterType},
};

/// Larger images are stored but never opened: unpacked, one of this size needs 256 MB.
pub(crate) const MAX_PIXELS: u64 = 1 << 26;

const THUMBNAIL_WIDTH: u32 = 640;
const THUMBNAIL_HEIGHT: u32 = 400;

pub(super) struct Picture {
    pub width: u32,
    pub height: u32,
    /// `None` when the image has more than [`MAX_PIXELS`].
    pixels: Option<RgbaImage>,
}

impl Picture {
    pub fn open(png: &[u8]) -> ImageResult<Picture> {
        let decoder = ImageReader::with_format(Cursor::new(png), ImageFormat::Png).into_decoder()?;
        let (width, height) = decoder.dimensions();
        let pixels = if u64::from(width) * u64::from(height) <= MAX_PIXELS {
            Some(DynamicImage::from_decoder(decoder)?.into_rgba8())
        } else {
            None
        };
        Ok(Picture { width, height, pixels })
    }

    /// Two images are the same when every pixel is. The bytes of the file say less: each
    /// program packs the same picture in its own way, and pasting an image somewhere and
    /// copying it again would make a second clip. An image that is never opened has to go
    /// by its file.
    pub fn hash(&self, png: &[u8]) -> blake3::Hash {
        let mut hasher = blake3::Hasher::new();
        match &self.pixels {
            Some(pixels) => {
                hasher.update(b"image\0");
                hasher.update(&self.width.to_le_bytes());
                hasher.update(&self.height.to_le_bytes());
                hasher.update(pixels.as_raw());
            }
            None => {
                hasher.update(b"png\0");
                hasher.update(png);
            }
        }
        hasher.finalize()
    }

    /// The image as a small PNG, or `None` when it was too large to open.
    pub fn thumbnail(&self) -> ImageResult<Option<Vec<u8>>> {
        let Some(pixels) = &self.pixels else {
            return Ok(None);
        };
        let (width, height) = fit(self.width, self.height);
        let small = if (width, height) == (self.width, self.height) {
            Cow::Borrowed(pixels)
        } else {
            Cow::Owned(imageops::resize(pixels, width, height, FilterType::Triangle))
        };
        encode(&small).map(Some)
    }

    /// Frees the unpacked image. Its size stays known.
    pub fn forget_pixels(&mut self) {
        self.pixels = None;
    }
}

/// The largest size inside the thumbnail box that keeps the shape. Never larger than the
/// image itself.
fn fit(width: u32, height: u32) -> (u32, u32) {
    if width <= THUMBNAIL_WIDTH && height <= THUMBNAIL_HEIGHT {
        return (width, height);
    }
    let across = f64::from(THUMBNAIL_WIDTH) / f64::from(width);
    let down = f64::from(THUMBNAIL_HEIGHT) / f64::from(height);
    let scale = across.min(down);
    let side = |length: u32| ((f64::from(length) * scale).round() as u32).max(1);
    (side(width), side(height))
}

fn encode(image: &RgbaImage) -> ImageResult<Vec<u8>> {
    let mut png = Vec::new();
    let encoder = PngEncoder::new_with_quality(&mut png, CompressionType::Default, PngFilter::Adaptive);
    let (width, height) = image.dimensions();
    if image.pixels().any(|pixel| pixel.0[3] != u8::MAX) {
        encoder.write_image(image.as_raw(), width, height, ExtendedColorType::Rgba8)?;
    } else {
        let opaque: Vec<u8> = image.pixels().flat_map(|pixel| [pixel.0[0], pixel.0[1], pixel.0[2]]).collect();
        encoder.write_image(&opaque, width, height, ExtendedColorType::Rgb8)?;
    }
    Ok(png)
}

#[cfg(test)]
pub(super) mod tests {
    use image::Rgba;

    use super::*;

    /// A picture with a different colour in every corner.
    pub fn png(width: u32, height: u32) -> Vec<u8> {
        let image = RgbaImage::from_fn(width, height, |x, y| {
            Rgba([(x * 255 / width) as u8, (y * 255 / height) as u8, 40, 255])
        });
        encode(&image).unwrap()
    }

    /// The header of a PNG that claims a size without having the pixels.
    fn header_only(width: u32, height: u32) -> Vec<u8> {
        let mut png = png(1, 1);
        png[16..20].copy_from_slice(&width.to_be_bytes());
        png[20..24].copy_from_slice(&height.to_be_bytes());
        let checksum = crc(&png[12..29]);
        png[29..33].copy_from_slice(&checksum.to_be_bytes());
        png
    }

    fn crc(data: &[u8]) -> u32 {
        !data.iter().fold(!0, |crc, byte| {
            (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
                (crc >> 1) ^ (0xEDB8_8320 & 0u32.wrapping_sub(crc & 1))
            })
        })
    }

    #[test]
    fn thumbnails_keep_the_shape_and_never_grow() {
        assert_eq!(fit(1920, 1080), (640, 360));
        assert_eq!(fit(1000, 2000), (200, 400));
        assert_eq!(fit(640, 400), (640, 400));
        assert_eq!(fit(16, 16), (16, 16));
        assert_eq!(fit(100_000, 1), (640, 1));
        assert_eq!(fit(1, 100_000), (1, 400));
    }

    #[test]
    fn the_thumbnail_is_a_png_of_the_right_size() {
        let picture = Picture::open(&png(1280, 1280)).unwrap();
        let small = Picture::open(&picture.thumbnail().unwrap().unwrap()).unwrap();
        assert_eq!((small.width, small.height), (400, 400));
    }

    #[test]
    fn the_same_pixels_are_the_same_image_however_they_are_packed() {
        let png = png(30, 20);
        let picture = Picture::open(&png).unwrap();
        let mut repacked = Vec::new();
        PngEncoder::new_with_quality(&mut repacked, CompressionType::Fast, PngFilter::NoFilter)
            .write_image(picture.pixels.as_ref().unwrap(), 30, 20, ExtendedColorType::Rgba8)
            .unwrap();

        assert_ne!(png, repacked);
        assert_eq!(picture.hash(&png), Picture::open(&repacked).unwrap().hash(&repacked));
    }

    #[test]
    fn the_shape_is_part_of_the_image() {
        let blank = |width, height| encode(&RgbaImage::new(width, height)).unwrap();
        let (wide, tall) = (blank(8, 2), blank(2, 8));
        let hash = |png: &[u8]| Picture::open(png).unwrap().hash(png);
        assert_ne!(hash(&wide), hash(&tall));
    }

    #[test]
    fn a_gigantic_image_is_measured_but_not_opened() {
        let png = header_only(60_000, 60_000);
        let picture = Picture::open(&png).unwrap();
        assert_eq!((picture.width, picture.height), (60_000, 60_000));
        assert!(picture.pixels.is_none());
        assert!(picture.thumbnail().unwrap().is_none());
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(Picture::open(b"not an image").is_err());
        assert!(Picture::open(&png(8, 8)[..40]).is_err());
    }
}
