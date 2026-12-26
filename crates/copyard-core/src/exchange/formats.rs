//! The clipboard formats of Windows as other programs keep them, and image files.

use std::io::Cursor;

use image::{
    DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageError, ImageFormat, ImageReader,
    ImageResult,
    codecs::{
        bmp::BmpDecoder,
        png::{CompressionType, FilterType, PngEncoder},
    },
    error::{LimitError, LimitErrorKind},
};

use super::Picture;
use crate::store::MAX_PIXELS;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Copyard keeps line endings as `\n`.
pub fn lines(text: &str) -> String {
    if text.contains('\r') { text.replace("\r\n", "\n").replace('\r', "\n") } else { text.to_owned() }
}

/// `CF_UNICODETEXT`, which ends at the first zero.
pub fn wide_text(data: &[u8]) -> String {
    let units: Vec<u16> = data
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0)
        .collect();
    lines(&String::from_utf16_lossy(&units))
}

/// `CF_TEXT` or a text file: UTF-8, UTF-16 with a mark at the start, or one byte for each
/// character. Which characters those are cannot be told, so Western European is assumed.
pub fn any_text(data: &[u8]) -> String {
    match data {
        [0xef, 0xbb, 0xbf, rest @ ..] => lines(&String::from_utf8_lossy(rest)),
        [0xff, 0xfe, rest @ ..] => wide_text(rest),
        [0xfe, 0xff, rest @ ..] => wide_text(
            &rest.as_chunks::<2>().0.iter().flat_map(|[high, low]| [*low, *high]).collect::<Vec<_>>(),
        ),
        data => match std::str::from_utf8(data) {
            Ok(text) => lines(text),
            Err(_) => lines(&data.iter().map(|byte| western(*byte)).collect::<String>()),
        },
    }
}

/// A byte of the code page 1252.
pub fn western(byte: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
        '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    match byte {
        0x80..=0x9f => HIGH[usize::from(byte - 0x80)],
        byte => char::from(byte),
    }
}

/// Without the zeros programs put behind the end.
pub fn trim_zeros(data: &[u8]) -> &[u8] {
    let end = data.iter().rposition(|byte| *byte != 0).map_or(0, |last| last + 1);
    &data[..end]
}

/// What was copied from a page, and its address when it is one on the web.
#[derive(Debug, PartialEq, Eq)]
pub struct Html {
    pub fragment: String,
    pub address: Option<String>,
}

/// `HTML Format`: a header with positions, then a page in which comments mark what was
/// copied. The positions are often wrong, so they only count without the comments.
pub fn html(data: &[u8]) -> Option<Html> {
    let data = trim_zeros(data);
    let header_end = data.iter().position(|byte| *byte == b'<').unwrap_or(0);
    let header = String::from_utf8_lossy(&data[..header_end]);
    let field = |name: &str| {
        header.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(':')).map(str::trim)
    };
    let position = |name: &str| {
        field(name)
            .and_then(|value| value.parse::<usize>().ok())
            .filter(|at| (header_end..=data.len()).contains(at))
    };
    let start = find(data, b"<!--StartFragment")
        .and_then(|mark| Some(mark + find(&data[mark..], b"-->")? + 3))
        .or_else(|| position("StartFragment"))
        .unwrap_or(header_end);
    let end = find(&data[start..], b"<!--EndFragment")
        .map(|length| start + length)
        .or_else(|| position("EndFragment").filter(|end| *end >= start))
        .unwrap_or(data.len());

    let fragment = String::from_utf8_lossy(&data[start..end]).trim().to_owned();
    let address = field("SourceURL").filter(|url| url.starts_with("http://") || url.starts_with("https://"));
    (!fragment.is_empty()).then(|| Html { fragment, address: address.map(str::to_owned) })
}

fn find(data: &[u8], what: &[u8]) -> Option<usize> {
    data.windows(what.len()).position(|part| part == what)
}

/// `CF_HDROP`: a header that says where the paths begin and how they are written, then the
/// paths, each with a zero behind it. Returned one per line.
pub fn dropped_files(data: &[u8]) -> Option<String> {
    let number = |at: usize| Some(u32::from_le_bytes(*data.get(at..at + 4)?.first_chunk()?));
    let paths = data.get(number(0)? as usize..)?;
    let paths = if number(16)? != 0 {
        let units: Vec<u16> = paths.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
        String::from_utf16_lossy(&units)
    } else {
        paths.iter().map(|byte| western(*byte)).collect()
    };
    let paths: Vec<&str> = paths.split('\0').take_while(|path| !path.is_empty()).collect();
    (!paths.is_empty()).then(|| paths.join("\n"))
}

pub fn is_png(data: &[u8]) -> bool {
    data.starts_with(PNG)
}

/// Any image as a PNG. One that is a PNG already stays as it is.
pub fn png(picture: Picture) -> ImageResult<Vec<u8>> {
    let image = match picture {
        Picture::File(data) if is_png(&data) => return Ok(data),
        Picture::File(data) => {
            let mut decoder = ImageReader::new(Cursor::new(data)).with_guessed_format()?.into_decoder()?;
            let turned = decoder.orientation()?;
            let mut image = decode(decoder)?;
            image.apply_orientation(turned);
            image
        }
        Picture::Bitmap(data) => decode(BmpDecoder::new_without_file_header(Cursor::new(data))?)?,
    };
    let mut png = Vec::new();
    let encoder = PngEncoder::new_with_quality(&mut png, CompressionType::Fast, FilterType::Adaptive);
    let (width, height) = (image.width(), image.height());
    if image.color().has_alpha() {
        encoder.write_image(image.into_rgba8().as_raw(), width, height, ExtendedColorType::Rgba8)?;
    } else {
        encoder.write_image(image.into_rgb8().as_raw(), width, height, ExtendedColorType::Rgb8)?;
    }
    Ok(png)
}

/// The decoder asks for as much memory as the size in the header needs, and a damaged image
/// can claim any size.
fn decode(decoder: impl ImageDecoder) -> ImageResult<DynamicImage> {
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(ImageError::Limits(LimitError::from_kind(LimitErrorKind::DimensionError)));
    }
    DynamicImage::from_decoder(decoder)
}

/// Whether the name of a file says that it is an image Copyard can read.
pub fn is_image_ending(ending: &str) -> bool {
    ImageFormat::from_extension(ending).is_some_and(|format| format.reading_enabled())
}

#[cfg(test)]
pub mod tests {
    use image::{Rgb, RgbImage};

    use super::*;

    /// What a program puts on the clipboard for `CF_DIB`.
    pub fn bitmap(width: u32, height: u32) -> Vec<u8> {
        let mut file = Vec::new();
        picture(width, height).write_to(&mut Cursor::new(&mut file), ImageFormat::Bmp).unwrap();
        file.split_off(14)
    }

    fn picture(width: u32, height: u32) -> RgbImage {
        RgbImage::from_fn(width, height, |x, y| Rgb([x as u8, y as u8, 200]))
    }

    pub fn hdrop(paths: &[&str]) -> Vec<u8> {
        let mut data = vec![0; 20];
        (data[0], data[16]) = (20, 1);
        for unit in paths.iter().flat_map(|path| path.encode_utf16().chain([0])).chain([0]) {
            data.extend(unit.to_le_bytes());
        }
        data
    }

    pub fn wide(text: &str) -> Vec<u8> {
        text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
    }

    #[test]
    fn texts_are_read_however_they_are_written() {
        assert_eq!(wide_text(&wide("çay\r\nsimit 🥯")), "çay\nsimit 🥯");
        assert_eq!(wide_text(&[b'a', 0, 0, 0, b'b', 0, 1]), "a");
        assert_eq!(any_text("şeker".as_bytes()), "şeker");
        assert_eq!(any_text("\u{feff}şeker".as_bytes()), "şeker");
        assert_eq!(any_text(&[0xff, 0xfe, b'a', 0, 0x5f, 1]), "aş");
        assert_eq!(any_text(&[0xfe, 0xff, 0, b'a', 1, 0x5f]), "aş");
        assert_eq!(any_text(b"caf\xe9 \x80 5"), "café € 5");
        assert_eq!(trim_zeros(b"{\\rtf1}\0\0"), b"{\\rtf1}");
    }

    #[test]
    fn html_is_taken_out_of_its_page() {
        let page = "Version:0.9\r\nStartFragment:9999\r\nSourceURL:https://example.com/a\r\n\
                    <html><body><!--StartFragment--><b>çay</b><!--EndFragment--></body></html>\0";
        let expected = Html { fragment: "<b>çay</b>".into(), address: Some("https://example.com/a".into()) };
        assert_eq!(html(page.as_bytes()), Some(expected));

        let header = "Version:0.9\r\nStartFragment:00000065\r\nEndFragment:00000073\r\n";
        let page = format!("{header}<html><b>x</b></html>");
        assert_eq!(header.len(), 59);
        assert_eq!(html(page.as_bytes()).unwrap().fragment, "<b>x</b>");
        assert_eq!(
            html(b"<i>no header</i>").unwrap(),
            Html { fragment: "<i>no header</i>".into(), address: None }
        );
        assert_eq!(html(b"Version:0.9\r\nSourceURL:file:///c:/x\r\n<p>a</p>").unwrap().address, None);
        assert_eq!(html(b""), None);
        assert_eq!(html(b"<!--StartFragment--><!--EndFragment-->"), None);
        assert_eq!(
            html(b"<!--StartFragment"),
            Some(Html { fragment: "<!--StartFragment".into(), address: None })
        );
    }

    #[test]
    fn dropped_files_become_lines() {
        assert_eq!(dropped_files(&hdrop(&["C:\\a.txt", "D:\\ş"])).unwrap(), "C:\\a.txt\nD:\\ş");
        let mut narrow = vec![0; 20];
        narrow[0] = 20;
        narrow.extend(b"C:\\a\0D:\\b\0\0");
        assert_eq!(dropped_files(&narrow).unwrap(), "C:\\a\nD:\\b");
        assert_eq!(dropped_files(&hdrop(&[])), None);
        assert_eq!(dropped_files(&[255; 20]), None);
        assert_eq!(dropped_files(&[1, 2]), None);
    }

    #[test]
    fn every_image_becomes_a_png() {
        let expected = picture(5, 3);
        let mut webp = Vec::new();
        expected.write_to(&mut Cursor::new(&mut webp), ImageFormat::WebP).unwrap();
        for picture in [Picture::Bitmap(bitmap(5, 3)), Picture::File(webp)] {
            let png = png(picture).unwrap();
            assert!(is_png(&png));
            assert_eq!(image::load_from_memory(&png).unwrap().into_rgb8(), expected);
        }
        assert!(png(Picture::Bitmap(vec![40, 0, 0, 0, 1])).is_err());
        assert!(png(Picture::File(b"no".to_vec())).is_err());
        assert!(is_image_ending("JPG") && !is_image_ending("txt"));
    }

    #[test]
    fn an_image_that_claims_a_huge_size_is_refused() {
        let mut data = bitmap(5, 3);
        // Width and height come behind the length of the header.
        data[4..8].copy_from_slice(&65_535_i32.to_le_bytes());
        data[8..12].copy_from_slice(&65_535_i32.to_le_bytes());
        let mut file = b"BM\0\0\0\0\0\0\0\0\x36\0\0\0".to_vec();
        file.extend(&data);
        for picture in [Picture::Bitmap(data), Picture::File(file)] {
            assert!(matches!(png(picture), Err(ImageError::Limits(_))));
        }
    }
}
