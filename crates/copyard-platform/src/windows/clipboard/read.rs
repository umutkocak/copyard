//! Turning what is on the clipboard into a capture.

use std::{
    cell::Cell,
    time::{Duration, Instant},
};

use copyard_core::{Capture, Format, Millis, Payload, SourceApp, page};
use windows::{
    Win32::{
        System::{
            DataExchange::RegisterClipboardFormatW,
            Ole::{CF_DIB, CF_DIBV5, CF_HDROP, CF_UNICODETEXT},
        },
        UI::Shell::{DragQueryFileW, HDROP},
    },
    core::HSTRING,
};

use super::{Names, PATIENCE, access::Clipboard, cf_html, dib, write::Owner};
use crate::{clipboard::WatchOptions, windows::pixels};

/// Once reading a copy took this long, its remaining formats are left out. Nobody else can
/// use the clipboard while Copyard waits for the source.
const BUDGET: Duration = Duration::from_millis(1500);

/// What a source can ask of clipboard managers and of Windows. The last two hold a number, and
/// zero says no.
const WISHES: [&str; 4] = [
    "ExcludeClipboardContentFromMonitorProcessing",
    "Clipboard Viewer Ignore",
    "CanIncludeInClipboardHistory",
    "CanUploadToCloudClipboard",
];

pub fn plain_text() -> crate::Result<Option<Vec<Payload>>> {
    let owner = Owner::create()?;
    let clipboard = Clipboard::open(owner.0, PATIENCE)?;
    let text = clipboard.read(CF_UNICODETEXT.0.into(), |data| decode_text(data, u64::MAX));
    let Some(Some(Ok(text))) = text else {
        return Ok(None);
    };
    let offered = clipboard.formats();
    let wish = |name: &str| {
        let format = unsafe { RegisterClipboardFormatW(&HSTRING::from(name)) };
        offered.contains(&format).then(|| {
            // The clipboard takes nothing that is empty.
            let data = clipboard.read(format, <[u8]>::to_vec).filter(|data| !data.is_empty());
            Payload::new(Format::Other(name.to_owned()), data.unwrap_or_else(|| vec![0; 4]))
        })
    };
    let wishes = WISHES.into_iter().filter_map(wish);
    Ok(Some(std::iter::once(Payload::text(&text)).chain(wishes).collect()))
}

/// Everything read from the clipboard. A number tells the place of the format in the order
/// the source offered them, which is best first.
#[derive(Default)]
pub struct Contents {
    payloads: Vec<(usize, Payload)>,
    image: Option<(usize, RawImage)>,
    source_url: Option<String>,
    /// Something was left out because it is above the limits.
    pub is_too_large: bool,
}

/// An image as the source gave it. It is encoded after the clipboard was closed.
enum RawImage {
    Png(Vec<u8>),
    Bitmap(Vec<u8>),
}

/// An address that ends with a zero.
pub fn address(data: &[u8]) -> String {
    let end = data.iter().position(|byte| *byte == 0).unwrap_or(data.len());
    String::from_utf8_lossy(&data[..end]).into_owned()
}

/// Reads the formats that are switched on, those that are cheap for the source first.
/// `page` is the address of the page in the browser, if it said so.
pub fn read(
    clipboard: &Clipboard,
    options: &WatchOptions,
    names: &Names,
    offered: &[u32],
    page: Option<String>,
) -> Contents {
    let reader = Reader {
        clipboard,
        options,
        names,
        offered,
        started: Instant::now(),
        is_too_large: Cell::new(false),
    };
    let mut contents = Contents::default();

    let text = options.text.then(|| reader.text()).flatten();
    // Next to a text, Excel and others offer a picture of that text. It is slow to make, and
    // nobody wants it in their history.
    let has_picture_of_text = match &text {
        Some((_, Ok(text))) => is_more_than_an_address(text),
        Some((_, Err(TooLong))) => true,
        None => false,
    };
    if let Some((place, Ok(text))) = text {
        contents.payloads.push((place, Payload::text(&text)));
    }
    if options.files {
        contents.payloads.extend(reader.files());
    }
    if options.text && options.formatting {
        if let Some((place, html)) = reader.html() {
            contents.payloads.push((place, Payload::new(Format::Html, html.fragment.into_bytes())));
            contents.source_url = html.source_url;
        }
        contents.payloads.extend(reader.rtf());
    }
    if options.images && !has_picture_of_text {
        contents.image = reader.image();
    }
    // HTML only knows the frame it was in, which may be a part of the page.
    if let Some(page) = page.filter(|page| page::keep(page).is_some()) {
        contents.source_url = Some(page);
    }
    contents.is_too_large = reader.is_too_large.get();
    contents
}

/// The text is above the limit.
#[derive(Debug, PartialEq, Eq)]
struct TooLong;

/// Whether a text says something itself. Firefox copies the address of an image next to the
/// image; there the image is what the user wants.
fn is_more_than_an_address(text: &str) -> bool {
    let text = text.trim();
    let is_address = ["http://", "https://", "data:", "file:"].iter().any(|scheme| text.starts_with(scheme))
        && !text.contains(char::is_whitespace);
    !text.is_empty() && !is_address
}

struct Reader<'a> {
    clipboard: &'a Clipboard,
    options: &'a WatchOptions,
    names: &'a Names,
    offered: &'a [u32],
    started: Instant,
    /// Something was above the limits.
    is_too_large: Cell<bool>,
}

impl Reader<'_> {
    fn place(&self, format: u32) -> Option<usize> {
        self.offered.iter().position(|offered| *offered == format)
    }

    fn is_in_time(&self) -> bool {
        let in_time = self.started.elapsed() < BUDGET;
        if !in_time {
            log::warn!("the source of a copy is slow, some of its formats are left out");
        }
        in_time
    }

    /// Whether `size` stays within `limit`. Remembers it when something does not.
    fn fits(&self, size: u64, limit: u64) -> bool {
        let fits = size <= limit;
        if !fits {
            self.is_too_large.set(true);
        }
        fits
    }

    fn text(&self) -> Option<(usize, Result<String, TooLong>)> {
        let format = CF_UNICODETEXT.0.into();
        let place = self.place(format)?;
        let text = self.clipboard.read(format, |data| decode_text(data, self.options.max_text))??;
        if text.is_err() {
            self.is_too_large.set(true);
        }
        Some((place, text))
    }

    fn files(&self) -> Option<(usize, Payload)> {
        let format = CF_HDROP.0.into();
        let place = self.place(format)?;
        let drop = HDROP(self.clipboard.handle(format)?.0);
        let count = unsafe { DragQueryFileW(drop, u32::MAX, None) };
        let paths: Vec<String> = (0..count).filter_map(|index| file_path(drop, index)).collect();
        let paths = paths.join("\n");
        let fits = !paths.is_empty() && self.fits(paths.len() as u64, self.options.max_text);
        fits.then(|| (place, Payload::new(Format::Files, paths.into_bytes())))
    }

    fn html(&self) -> Option<(usize, cf_html::Parsed)> {
        let place = self.place(self.names.html)?;
        let html =
            self.clipboard.read(self.names.html, |data| self.fitting(data).and_then(cf_html::parse))??;
        Some((place, html))
    }

    fn rtf(&self) -> Option<(usize, Payload)> {
        let place = self.place(self.names.rtf).filter(|_| self.is_in_time())?;
        let rtf = self.clipboard.read(self.names.rtf, |data| {
            let end = data.iter().rposition(|byte| *byte != 0)? + 1;
            self.fitting(&data[..end]).map(<[u8]>::to_vec)
        })??;
        Some((place, Payload::new(Format::Rtf, rtf)))
    }

    fn fitting<'a>(&self, data: &'a [u8]) -> Option<&'a [u8]> {
        self.fits(data.len() as u64, self.options.max_text).then_some(data)
    }

    fn image(&self) -> Option<(usize, RawImage)> {
        for format in [self.names.png, CF_DIBV5.0.into(), CF_DIB.0.into()] {
            let Some(place) = self.place(format).filter(|_| self.is_in_time()) else {
                continue;
            };
            let is_png = format == self.names.png;
            let image = self.clipboard.read(format, |data| {
                let size = if is_png { pixels::png_size(data) } else { dib::size(data) }?;
                // An image that is too large is so in every format.
                if !self.allows(size) {
                    return Some(None);
                }
                let data = if is_png { pixels::trim_png(data)? } else { data };
                Some(Some(data.to_vec()))
            });
            match image.flatten() {
                Some(Some(data)) if is_png => return Some((place, RawImage::Png(data))),
                Some(Some(data)) => return Some((place, RawImage::Bitmap(data))),
                Some(None) => return None,
                None => {}
            }
        }
        None
    }

    fn allows(&self, (width, height): (u32, u32)) -> bool {
        let bytes = (u64::from(width) * u64::from(height)).saturating_mul(4);
        self.fits(bytes, self.options.max_pixels)
    }
}

/// UTF-16 up to the terminating zero, with `\n` line endings. `None` when there is nothing.
/// The limit is in bytes of UTF-8.
fn decode_text(data: &[u8], limit: u64) -> Option<Result<String, TooLong>> {
    let units: Vec<u16> = data
        .as_chunks()
        .0
        .iter()
        .map(|unit| u16::from_le_bytes(*unit))
        .take_while(|unit| *unit != 0)
        // Every unit takes at least one byte of UTF-8, unless it belongs to a line ending that
        // gets shorter. So this many are enough to know that the text is too long.
        .take(usize::try_from(limit).unwrap_or(usize::MAX).saturating_mul(2).saturating_add(1))
        .collect();
    let mut text = String::from_utf16_lossy(&units);
    if text.contains('\r') {
        text = text.replace("\r\n", "\n").replace('\r', "\n");
    }
    if text.is_empty() {
        return None;
    }
    let fits = text.len() as u64 <= limit;
    Some(if fits { Ok(text) } else { Err(TooLong) })
}

fn file_path(drop: HDROP, index: u32) -> Option<String> {
    unsafe {
        let length = DragQueryFileW(drop, index, None);
        let mut path = vec![0u16; length as usize + 1];
        let copied = DragQueryFileW(drop, index, Some(&mut path)) as usize;
        (copied > 0).then(|| String::from_utf16_lossy(&path[..copied]))
    }
}

impl Contents {
    /// `None` when there was nothing worth keeping.
    pub fn into_capture(self, source: Option<SourceApp>, at: Millis) -> Option<Capture> {
        let mut payloads = self.payloads;
        if let Some((place, image)) = self.image {
            match image.into_png() {
                Ok(png) => payloads.push((place, Payload::new(Format::Png, png))),
                Err(error) => log::warn!("could not read a copied image: {error}"),
            }
        }
        if payloads.is_empty() {
            return None;
        }
        payloads.sort_by_key(|(place, _)| *place);
        let payloads = payloads.into_iter().map(|(_, payload)| payload).collect();
        Some(Capture { payloads, source, source_url: self.source_url, at })
    }
}

impl RawImage {
    fn into_png(self) -> image::ImageResult<Vec<u8>> {
        match self {
            RawImage::Png(png) => Ok(png),
            RawImage::Bitmap(bitmap) => dib::to_png(bitmap),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_ends_with_a_zero() {
        assert_eq!(address(b"https://a.de/\0\xff\0"), "https://a.de/");
        assert_eq!(address(b"https://a.de"), "https://a.de");
        assert_eq!(address(b""), "");
    }

    fn utf16(text: &str) -> Vec<u8> {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    }

    fn fits(text: &str) -> Option<Result<String, TooLong>> {
        Some(Ok(text.to_owned()))
    }

    #[test]
    fn text_ends_at_the_zero_and_has_plain_line_endings() {
        let decoded = |text: &str| decode_text(&utf16(text), 1000);
        assert_eq!(decoded("İstanbul\r\nığüşöç 🙂\0rest"), fits("İstanbul\nığüşöç 🙂"));
        assert_eq!(decoded("a\rb\n\r\nc"), fits("a\nb\n\nc"));
        assert_eq!(decoded("\0hidden"), None);
        assert_eq!(decode_text(&[], 10), None);
        assert_eq!(decode_text(&[65], 10), None);
    }

    #[test]
    fn long_text_is_left_out() {
        let decoded = |text: &str, limit| decode_text(&utf16(text), limit);
        assert_eq!(decoded("12345", 5), fits("12345"));
        assert_eq!(decoded("123456", 5), Some(Err(TooLong)));
        // Three letters, six bytes.
        assert_eq!(decoded("ışğ", 5), Some(Err(TooLong)));
        assert_eq!(decoded("x", u64::MAX), fits("x"));
    }

    #[test]
    fn long_text_is_never_cut_off() {
        let decoded = |text: &str| decode_text(&utf16(text), 6);
        assert_eq!(decoded("1\r\n2\r\n34"), fits("1\n2\n34"));
        assert_eq!(decoded("\r\n\r\n\r\n\r\n\r\n\r\n"), fits("\n\n\n\n\n\n"));
        for text in ["1\r\n2\r\n345", "1\r\n2\r\n3456789", "\r\n\r\n\r\n\r\n\r\n\r\n\r\n"] {
            assert_eq!(decoded(text), Some(Err(TooLong)), "{text:?}");
        }
    }

    #[test]
    fn half_a_character_is_replaced() {
        assert_eq!(decode_text(&[0x3d, 0xd8, 0x41, 0x00], 10), fits("\u{fffd}A"));
    }

    #[test]
    fn an_address_leaves_room_for_its_image() {
        for text in ["", " \n", "https://example.org/cat.png", " data:image/png;base64,AA "] {
            assert!(!is_more_than_an_address(text), "{text}");
        }
        for text in ["1\t2", "see https://example.org", "https://example.org and more"] {
            assert!(is_more_than_an_address(text), "{text}");
        }
    }
}
