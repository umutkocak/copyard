use image::{GrayImage, RgbaImage, imageops::FilterType};
use windows::{
    Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::{OcrEngine, OcrLine},
    Security::Cryptography::CryptographicBuffer,
    core::Result,
};

use super::pixels;
use crate::Error;

/// Words lower than this many pixels are small type, which the recogniser reads far better
/// when it is enlarged.
const SMALL_TYPE: f32 = 13.0;
/// The recogniser finds nothing in images lower than about this.
const LOWEST: u32 = 48;
/// An enlarged image has at most this many pixels, so it takes little time and memory. A
/// screenshot of 1920 by 1080 may double its sides.
const LARGEST_ENLARGED: u64 = 9_000_000;

pub fn is_available() -> bool {
    engine().is_ok()
}

pub fn recognize(png: &[u8]) -> crate::Result<String> {
    let engine = engine().map_err(|_| {
        Error::Unsupported(copyard_core::mark!("Windows has no language pack that reads text"))
    })?;
    let limit = OcrEngine::MaxImageDimension()?;
    let image = pixels::decode_png(png).map_err(|error| Error::System(error.to_string()))?;
    let image = shrink(gray(&image), limit);
    let first = read(&engine, &image)?;
    if first.word_height < SMALL_TYPE
        && let Some((width, height)) = enlarged_size(image.dimensions(), limit)
    {
        let larger = image::imageops::resize(&image, width, height, FilterType::CatmullRom);
        let second = read(&engine, &larger)?;
        if !second.text.is_empty() {
            return Ok(second.text);
        }
    }
    Ok(first.text)
}

/// The recogniser for the user's languages, or for any language Windows can read.
fn engine() -> Result<OcrEngine> {
    OcrEngine::TryCreateFromUserProfileLanguages().or_else(|_| {
        let languages = OcrEngine::AvailableRecognizerLanguages()?;
        OcrEngine::TryCreateFromLanguage(&languages.GetAt(0)?)
    })
}

struct Found {
    /// The lines from top to bottom.
    text: String,
    /// The usual height of a word in pixels, zero when there is none.
    word_height: f32,
}

fn read(engine: &OcrEngine, image: &GrayImage) -> Result<Found> {
    let result = engine.RecognizeAsync(&bitmap(image)?)?.join()?;
    let mut lines = Vec::new();
    let mut heights = Vec::new();
    for line in result.Lines()? {
        lines.push(line_text(&line)?);
        for word in line.Words()? {
            heights.push(word.BoundingRect()?.Height);
        }
    }
    heights.sort_by(f32::total_cmp);
    Ok(Found { text: lines.join("\n"), word_height: heights.get(heights.len() / 2).copied().unwrap_or(0.0) })
}

fn bitmap(image: &GrayImage) -> Result<SoftwareBitmap> {
    let buffer = CryptographicBuffer::CreateFromByteArray(image.as_raw())?;
    let (width, height) = (image.width() as i32, image.height() as i32);
    SoftwareBitmap::CreateCopyFromBuffer(&buffer, BitmapPixelFormat::Gray8, width, height)
}

/// Brings the image to a size the recogniser takes.
fn shrink(image: GrayImage, limit: u32) -> GrayImage {
    let (width, height) = image.dimensions();
    let longest = width.max(height);
    if longest <= limit {
        return image;
    }
    let scaled = |side: u32| (u64::from(side) * u64::from(limit) / u64::from(longest)).max(1) as u32;
    image::imageops::resize(&image, scaled(width), scaled(height), FilterType::Triangle)
}

/// Twice the size, or more for an image that is only a few pixels high. `None` when that
/// would be too large.
fn enlarged_size((width, height): (u32, u32), limit: u32) -> Option<(u32, u32)> {
    let factor = LOWEST.div_ceil(height.max(1)).max(2);
    let (width, height) = (width.checked_mul(factor)?, height.checked_mul(factor)?);
    let pixels = u64::from(width) * u64::from(height);
    (width.max(height) <= limit && pixels <= LARGEST_ENLARGED).then_some((width, height))
}

/// Brightness only, which is all the recogniser looks at. Clear parts become white behind
/// dark content and black behind light content, so text without a background can be read.
fn gray(image: &RgbaImage) -> GrayImage {
    let brightness = |[red, green, blue, _]: &[u8; 4]| {
        (u32::from(*red) * 299 + u32::from(*green) * 587 + u32::from(*blue) * 114) / 1000
    };
    let (pixels, _) = image.as_raw().as_chunks::<4>();
    let (sum, weight) = pixels.iter().fold((0u64, 0u64), |(sum, weight), pixel| {
        let alpha = u64::from(pixel[3]);
        (sum + u64::from(brightness(pixel)) * alpha, weight + alpha)
    });
    let background = if sum < weight * 128 { 255 } else { 0 };
    let mut gray = GrayImage::new(image.width(), image.height());
    for (target, pixel) in gray.iter_mut().zip(pixels) {
        let alpha = u32::from(pixel[3]);
        *target = ((brightness(pixel) * alpha + background * (255 - alpha)) / 255) as u8;
    }
    gray
}

/// The words of a line. Windows puts spaces between the characters of Chinese and Japanese,
/// which are written without them.
fn line_text(line: &OcrLine) -> Result<String> {
    let mut text = String::new();
    for word in line.Words()? {
        let word = word.Text()?.to_string_lossy();
        let joins = text.chars().next_back().is_some_and(is_written_without_spaces)
            && word.chars().next().is_some_and(is_written_without_spaces);
        if !text.is_empty() && !joins {
            text.push(' ');
        }
        text.push_str(&word);
    }
    Ok(text)
}

/// Chinese characters, Japanese kana and the punctuation used with them.
fn is_written_without_spaces(letter: char) -> bool {
    matches!(letter, '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}')
}

#[cfg(test)]
mod tests {
    use windows::{
        Win32::Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CLEARTYPE_QUALITY, CreateCompatibleDC, CreateDIBSection,
            CreateFontW, DIB_RGB_COLORS, DeleteDC, SelectObject, TextOutW,
        },
        core::{Owned, w},
    };

    use super::*;

    #[test]
    fn images_are_brought_to_a_size_windows_takes() {
        let size = |width, height| shrink(GrayImage::new(width, height), 1000).dimensions();
        assert_eq!(size(400, 300), (400, 300));
        assert_eq!(size(4000, 1000), (1000, 250));
        assert_eq!(size(5000, 1), (1000, 1));
    }

    #[test]
    fn images_are_enlarged_only_when_they_stay_small() {
        assert_eq!(enlarged_size((1920, 1080), 10_000), Some((3840, 2160)));
        assert_eq!(enlarged_size((2560, 1440), 10_000), None);
        assert_eq!(enlarged_size((300, 16), 10_000), Some((900, 48)));
        assert_eq!(enlarged_size((600, 200), 1000), None);
        assert_eq!(enlarged_size((300, 1), 10_000), None);
        assert_eq!(enlarged_size((u32::MAX, 1), 10_000), None);
    }

    #[test]
    fn clear_parts_contrast_with_the_content() {
        let ink = |ink: u8| {
            let pixels = vec![ink, ink, ink, 255, 0, 0, 0, 0];
            gray(&RgbaImage::from_raw(2, 1, pixels).unwrap()).into_raw()
        };
        assert_eq!(ink(10), [10, 255]);
        assert_eq!(ink(250), [250, 0]);
        let white = RgbaImage::from_raw(1, 1, vec![255; 4]).unwrap();
        assert_eq!(gray(&white).into_raw(), [255]);
    }

    #[test]
    fn an_empty_image_has_no_text() {
        let white = [255; 200 * 100 * 3];
        let png = pixels::encode_png(200, 100, &white, pixels::Effort::Fast).unwrap();
        if is_available() {
            assert_eq!(recognize(&png).unwrap(), "");
        }
        assert!(recognize(b"no image").is_err());
    }

    /// Black text on white as a PNG with room for one line.
    fn picture(text: &str, font_height: i32) -> Vec<u8> {
        let (width, height) = (font_height * text.len() as i32, font_height * 3 / 2);
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let text: Vec<u16> = text.encode_utf16().collect();
        let size = (width * height * 4) as usize;
        let mut bits = std::ptr::null_mut();
        unsafe {
            let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).unwrap();
            let bitmap = Owned::new(bitmap);
            std::slice::from_raw_parts_mut(bits.cast::<u8>(), size).fill(255);
            let quality = CLEARTYPE_QUALITY;
            let name = w!("Segoe UI");
            let font = CreateFontW(
                -font_height,
                0,
                0,
                0,
                400,
                0,
                0,
                0,
                Default::default(),
                Default::default(),
                Default::default(),
                quality,
                0,
                name,
            );
            let font = Owned::new(font);
            let canvas = CreateCompatibleDC(None);
            SelectObject(canvas, (*bitmap).into());
            SelectObject(canvas, (*font).into());
            assert!(TextOutW(canvas, font_height / 2, font_height / 8, &text).as_bool());
            let _ = DeleteDC(canvas);
            // GDI clears the alpha of what it draws.
            let mut pixels = std::slice::from_raw_parts(bits.cast::<u8>(), size).to_vec();
            pixels.iter_mut().skip(3).step_by(4).for_each(|alpha| *alpha = 255);
            pixels::encode_png(width as u32, height as u32, &pixels, pixels::Effort::Fast).unwrap()
        }
    }

    #[test]
    fn reads_small_and_large_type() {
        if !is_available() {
            return;
        }
        let words = ["Copyard", "keeps", "2026", "clips"];
        for font_height in [11, 14, 24, 60] {
            let text = recognize(&picture(&words.join(" "), font_height)).unwrap();
            let is_read = |word: &&&str| text.split(' ').any(|read| read == **word);
            // How well it reads depends on the languages and the font settings.
            let count = words.iter().filter(is_read).count();
            assert!(count >= 3, "{font_height} pixels: {text}");
        }
    }
}
