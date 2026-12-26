//! Device-independent bitmaps, the way Windows programs exchange images: a header, colour
//! masks or a palette, then rows of pixels that usually start at the bottom.

use image::{DynamicImage, ImageDecoder, ImageResult, Limits, RgbaImage, codecs::bmp::BmpDecoder};

use crate::windows::pixels::{self, Effort};

const INFO_HEADER: usize = 40;
const V5_HEADER: usize = 124;

const RGB: u32 = 0;
const BIT_FIELDS: u32 = 3;
const ALPHA_BIT_FIELDS: u32 = 6;

/// The parts of the header that say how to read the pixels.
#[derive(Debug, PartialEq, Eq)]
struct Header {
    length: usize,
    width: usize,
    height: usize,
    top_down: bool,
    bits: u16,
    compression: u32,
    palette: usize,
}

impl Header {
    fn read(dib: &[u8]) -> Option<Header> {
        let length = u32_at(dib, 0)? as usize;
        if !(INFO_HEADER..=V5_HEADER).contains(&length) || dib.len() < length {
            return None;
        }
        let (width, height) = (u32_at(dib, 4)? as i32, u32_at(dib, 8)? as i32);
        Some(Header {
            length,
            width: usize::try_from(width).ok().filter(|width| *width > 0)?,
            height: height.unsigned_abs() as usize,
            top_down: height < 0,
            bits: u16::from_le_bytes([dib[14], dib[15]]),
            compression: u32_at(dib, 16)?,
            palette: u32_at(dib, 32)? as usize,
        })
        .filter(|header| header.height > 0)
    }

    /// Red, green, blue and alpha. The masks sit in the longer headers or right behind the
    /// short one.
    fn masks(&self, dib: &[u8]) -> Option<[u32; 4]> {
        if self.compression == RGB {
            return Some([0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0]);
        }
        let mask = |index: usize| u32_at(dib, INFO_HEADER + 4 * index);
        let has_alpha = self.length >= 56 || self.compression == ALPHA_BIT_FIELDS;
        Some([mask(0)?, mask(1)?, mask(2)?, if has_alpha { mask(3)? } else { 0 }])
    }

    /// Bytes from one row to the next. Rows are padded to four bytes.
    fn stride(&self) -> usize {
        (self.width * usize::from(self.bits)).div_ceil(32) * 4
    }

    fn pixels<'a>(&self, dib: &'a [u8]) -> Option<&'a [u8]> {
        let mut start = self.length + self.palette.checked_mul(4)?;
        if self.length == INFO_HEADER {
            start += match self.compression {
                BIT_FIELDS => 12,
                ALPHA_BIT_FIELDS => 16,
                _ => 0,
            };
        }
        let size = self.stride().checked_mul(self.height)?;
        let rest = dib.get(start..)?;
        // Some programs repeat the masks behind a header that already has them.
        let repeated = self.length > INFO_HEADER
            && self.compression == BIT_FIELDS
            && rest.len() >= size + 12
            && rest[..12] == dib[INFO_HEADER..INFO_HEADER + 12];
        rest[if repeated { 12 } else { 0 }..].get(..size)
    }
}

fn u32_at(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset + 4)?;
    Some(u32::from_le_bytes(bytes.try_into().ok()?))
}

/// Width and height, without looking at the pixels.
pub fn size(dib: &[u8]) -> Option<(u32, u32)> {
    let header = Header::read(dib)?;
    Some((u32::try_from(header.width).ok()?, u32::try_from(header.height).ok()?))
}

/// Turns the bitmap into a PNG.
pub fn to_png(dib: Vec<u8>) -> ImageResult<Vec<u8>> {
    if let Some((header, pixels)) = read_true_color(&dib) {
        drop(dib);
        return pixels::encode_png(header.width as u32, header.height as u32, &pixels, Effort::Fast);
    }
    // Palettes, run-length coding and unusual masks are rare enough to leave to the decoder
    // for BMP files.
    let decoder = BmpDecoder::new_without_file_header(std::io::Cursor::new(&dib))?;
    Limits::default().reserve(decoder.total_bytes())?;
    let image = DynamicImage::from_decoder(decoder)?.into_rgb8();
    pixels::encode_png(image.width(), image.height(), &image, Effort::Fast)
}

/// Reads bitmaps with one byte per channel. The result has three channels, or four when the
/// bitmap has transparent parts.
fn read_true_color(dib: &[u8]) -> Option<(Header, Vec<u8>)> {
    let header = Header::read(dib)?;
    let size = usize::from(header.bits / 8);
    if !matches!(header.bits, 24 | 32) || !matches!(header.compression, RGB | BIT_FIELDS | ALPHA_BIT_FIELDS) {
        return None;
    }
    let masks = header.masks(dib)?;
    let place = |mask| byte_of(mask).filter(|byte| *byte < size);
    let [red, green, blue] = [place(masks[0])?, place(masks[1])?, place(masks[2])?];
    let source = header.pixels(dib)?;
    let alpha = match (header.bits, masks[3]) {
        (24, _) => None,
        (_, 0) => is_premultiplied(source).then_some(3),
        (_, mask) => byte_of(mask).filter(|alpha| has_transparency(source, *alpha)),
    };

    let channels = if alpha.is_some() { 4 } else { 3 };
    let mut pixels = vec![0; header.width * header.height * channels];
    let copy_row = |(target, source): (&mut [u8], &[u8])| match (size, alpha) {
        (4, Some(alpha)) => pick::<4, 4>(target, source, [red, green, blue, alpha]),
        (4, None) => pick::<4, 3>(target, source, [red, green, blue]),
        _ => pick::<3, 3>(target, source, [red, green, blue]),
    };
    let targets = pixels.chunks_exact_mut(header.width * channels);
    let sources = source.chunks_exact(header.stride());
    if header.top_down {
        targets.zip(sources).for_each(copy_row);
    } else {
        targets.zip(sources.rev()).for_each(copy_row);
    }
    if masks[3] == 0 && alpha.is_some() {
        pixels::straighten_alpha(&mut pixels);
    }
    Some((header, pixels))
}

/// Fills a row with pixels of `TO` bytes, each made of the given bytes of a pixel of `FROM`.
/// Padding at the end of the source is ignored.
fn pick<const FROM: usize, const TO: usize>(target: &mut [u8], source: &[u8], bytes: [usize; TO]) {
    let targets = target.as_chunks_mut::<TO>().0.iter_mut();
    for (target, source) in targets.zip(source.as_chunks::<FROM>().0) {
        *target = bytes.map(|byte| source[byte]);
    }
}

/// Which byte of a pixel a mask selects, when it selects a whole one.
fn byte_of(mask: u32) -> Option<usize> {
    (0..4).find(|byte| mask == 0xff << (8 * byte))
}

/// Alpha that is zero everywhere was never filled in: the program meant an opaque image.
fn has_transparency(pixels: &[u8], alpha: usize) -> bool {
    let values = || pixels.as_chunks::<4>().0.iter().map(|pixel| pixel[alpha]);
    values().any(|alpha| alpha != 0) && values().any(|alpha| alpha != 255)
}

/// Whether the byte a plain 32-bit bitmap leaves unused holds real transparency.
///
/// Windows itself only knows such bitmaps with colours already multiplied by alpha, so no
/// colour may be brighter than its alpha. Anything else is a leftover: text drawn by GDI,
/// for example, clears the alpha byte and would leave holes in a screenshot.
fn is_premultiplied(pixels: &[u8]) -> bool {
    has_transparency(pixels, 3)
        && pixels.as_chunks::<4>().0.iter().all(|[blue, green, red, alpha]| blue.max(green).max(red) <= alpha)
}

/// The size of what [`fill_v5`] writes.
pub fn v5_size(image: &RgbaImage) -> usize {
    V5_HEADER + image.as_raw().len()
}

/// Writes the image as a `CF_DIBV5` with straight alpha, rows from the bottom up because
/// some programs read them that way whatever the header says.
pub fn fill_v5(image: &RgbaImage, target: &mut [u8]) {
    let (width, height) = image.dimensions();
    let (header, pixels) = target.split_at_mut(V5_HEADER);
    header.fill(0);
    let mut put = |offset: usize, value: u32| {
        header[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
    };
    put(0, V5_HEADER as u32);
    put(4, width);
    put(8, height);
    put(12, 1 | 32 << 16); // One plane, 32 bits.
    put(16, BIT_FIELDS);
    put(20, image.as_raw().len() as u32);
    put(40, 0x00ff_0000);
    put(44, 0x0000_ff00);
    put(48, 0x0000_00ff);
    put(52, 0xff00_0000);
    put(56, 0x7352_4742); // "sRGB"
    put(108, 4); // LCS_GM_IMAGES

    let stride = width as usize * 4;
    let rows = image.as_raw().chunks_exact(stride).rev();
    for (target, source) in pixels.chunks_exact_mut(stride).zip(rows) {
        let targets = target.as_chunks_mut::<4>().0.iter_mut();
        for (target, source) in targets.zip(source.as_chunks::<4>().0) {
            *target = match *source {
                // Programs that ignore alpha show clear pixels in their colour. White is what
                // people expect there, not the black most PNG files have.
                [_, _, _, 0] => [255, 255, 255, 0],
                [red, green, blue, alpha] => [blue, green, red, alpha],
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A bitmap with a header of `length` bytes.
    fn dib(length: usize, width: i32, height: i32, bits: u16, compression: u32, rest: &[u8]) -> Vec<u8> {
        let mut dib = vec![0; length];
        dib[..4].copy_from_slice(&(length as u32).to_le_bytes());
        dib[4..8].copy_from_slice(&width.to_le_bytes());
        dib[8..12].copy_from_slice(&height.to_le_bytes());
        dib[12] = 1;
        dib[14..16].copy_from_slice(&bits.to_le_bytes());
        dib[16..20].copy_from_slice(&compression.to_le_bytes());
        dib.extend_from_slice(rest);
        dib
    }

    fn with_masks(mut dib: Vec<u8>, masks: [u32; 4]) -> Vec<u8> {
        for (index, mask) in masks.iter().enumerate() {
            dib[40 + 4 * index..44 + 4 * index].copy_from_slice(&mask.to_le_bytes());
        }
        dib
    }

    /// The pixels as red, green, blue, alpha, from the top left.
    fn decoded(dib: Vec<u8>) -> Vec<u8> {
        pixels::decode_png(&to_png(dib).unwrap()).unwrap().into_raw()
    }

    const BGRA: [u32; 4] = [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000];

    #[test]
    fn rows_of_24_bits_are_padded_and_start_at_the_bottom() {
        let rows = [1, 2, 3, 0, 4, 5, 6, 0]; // Two rows of one pixel and one byte of padding.
        assert_eq!(decoded(dib(40, 1, 2, 24, 0, &rows)), [6, 5, 4, 255, 3, 2, 1, 255]);
        assert_eq!(decoded(dib(40, 1, -2, 24, 0, &rows)), [3, 2, 1, 255, 6, 5, 4, 255]);
    }

    #[test]
    fn empty_alpha_is_opaque() {
        let rows = [1, 2, 3, 0, 4, 5, 6, 0];
        let expected = [3, 2, 1, 255, 6, 5, 4, 255];
        assert_eq!(decoded(dib(40, 2, 1, 32, 0, &rows)), expected);
        assert_eq!(decoded(with_masks(dib(124, 2, 1, 32, 3, &rows), BGRA)), expected);
        // An all-black image too.
        assert_eq!(decoded(dib(40, 1, 1, 32, 0, &[0; 4])), [0, 0, 0, 255]);
    }

    #[test]
    fn declared_alpha_is_kept() {
        let rows = [10, 20, 200, 128, 1, 2, 3, 255];
        let expected = [200, 20, 10, 128, 3, 2, 1, 255];
        assert_eq!(decoded(with_masks(dib(124, 2, 1, 32, 3, &rows), BGRA)), expected);
        assert_eq!(decoded(with_masks(dib(108, 2, 1, 32, 3, &rows), BGRA)), expected);
    }

    #[test]
    fn the_unused_byte_counts_only_when_it_makes_sense() {
        // Premultiplied: a half-transparent red.
        assert_eq!(decoded(dib(40, 1, 1, 32, 0, &[0, 0, 128, 128])), [255, 0, 0, 128]);
        // Opaque white next to GDI text, which has no alpha.
        let rows = [255, 255, 255, 255, 40, 40, 40, 0];
        assert_eq!(decoded(dib(40, 2, 1, 32, 0, &rows)), [255, 255, 255, 255, 40, 40, 40, 255]);
    }

    #[test]
    fn bit_fields_say_where_the_channels_are() {
        // Masks behind the short header: red first.
        let mut rest = Vec::new();
        for mask in [0x0000_00ffu32, 0x0000_ff00, 0x00ff_0000] {
            rest.extend_from_slice(&mask.to_le_bytes());
        }
        rest.extend_from_slice(&[1, 2, 3, 0]);
        assert_eq!(decoded(dib(40, 1, 1, 32, 3, &rest)), [1, 2, 3, 255]);
    }

    #[test]
    fn repeated_masks_are_skipped() {
        let mut rest: Vec<u8> = BGRA[..3].iter().flat_map(|mask| mask.to_le_bytes()).collect();
        rest.extend_from_slice(&[1, 2, 3, 255]);
        assert_eq!(decoded(with_masks(dib(124, 1, 1, 32, 3, &rest), BGRA)), [3, 2, 1, 255]);
    }

    #[test]
    fn old_formats_still_work() {
        // 16 bits, five per channel: pure green.
        assert_eq!(decoded(dib(40, 1, 1, 16, 0, &[0xe0, 0x03, 0, 0])), [0, 255, 0, 255]);
        // One bit per pixel with a palette of black and white; the first pixel is white.
        let rest = [0, 0, 0, 0, 255, 255, 255, 0, 0x80, 0, 0, 0];
        assert_eq!(decoded(dib(40, 2, 1, 1, 0, &rest)), [255, 255, 255, 255, 0, 0, 0, 255]);
    }

    #[test]
    fn broken_bitmaps_are_errors() {
        let good = dib(40, 2, 2, 32, 0, &[7; 16]);
        for cut in 0..good.len() {
            assert!(to_png(good[..cut].to_vec()).is_err(), "{cut}");
        }
        for (width, height) in
            [(0, 1), (1, 0), (-1, 1), (i32::MAX, i32::MAX), (i32::MIN, i32::MIN), (70_000, 70_000)]
        {
            assert!(to_png(dib(40, width, height, 32, 0, &[7; 16])).is_err(), "{width} x {height}");
        }
    }

    #[test]
    fn masks_beyond_the_pixel_are_errors() {
        let mut rest = Vec::new();
        for mask in [0xff00_0000u32, 0x0000_ff00, 0x0000_00ff] {
            rest.extend_from_slice(&mask.to_le_bytes());
        }
        rest.extend_from_slice(&[1, 2, 3, 0]);
        assert!(to_png(dib(40, 1, 1, 24, 3, &rest)).is_err());
    }

    #[test]
    fn a_wrong_palette_size_does_not_matter_for_true_color() {
        let mut dib = dib(40, 1, 1, 32, 0, &[7; 4]);
        dib[32..36].fill(0xff);
        assert_eq!(decoded(dib), [7, 7, 7, 255]);
    }

    #[test]
    fn size_comes_from_the_header() {
        assert_eq!(size(&dib(40, 3840, -2160, 32, 0, &[])), Some((3840, 2160)));
        assert_eq!(size(&dib(124, 5, 6, 24, 0, &[])), Some((5, 6)));
        assert_eq!(size(&[40, 0, 0, 0]), None);
        assert_eq!(size(&[]), None);
    }

    #[test]
    fn what_is_written_reads_back() {
        let pixels = vec![1, 2, 3, 255, 200, 100, 50, 128, 9, 9, 9, 0, 0, 0, 0, 255];
        let image = RgbaImage::from_raw(2, 2, pixels).unwrap();
        let mut data = vec![0xaa; v5_size(&image)];
        fill_v5(&image, &mut data);
        assert_eq!(size(&data), Some((2, 2)));
        // The clear pixel comes back white.
        let expected = [1, 2, 3, 255, 200, 100, 50, 128, 255, 255, 255, 0, 0, 0, 0, 255];
        assert_eq!(decoded(data), expected);
    }
}
