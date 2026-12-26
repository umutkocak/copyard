//! What a program offers when something is copied, and which of it is worth asking for.
//!
//! The types have the names X11 and Wayland use. macOS gives its own types these names.

use copyard_core::{Format, Payload, page};

use super::{html, picture, text, uri};
use crate::clipboard::WatchOptions;

/// Password managers offer this next to a password, with the content `secret`.
pub const PRIVATE: &str = "x-kde-passwordManagerHint";
/// Offered with every clip Copyard writes. A clipboard service that takes the clip over
/// keeps it, so the watcher knows the clip even when it comes back from there.
pub const OWN: &str = "application/x-copyard-clip";

/// Best first.
pub const TEXT: [&str; 5] =
    ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain;charset=UTF-8", "text/plain", "STRING"];
pub const HTML: &str = "text/html";
pub const RTF: [&str; 3] = ["text/rtf", "application/rtf", "text/richtext"];
pub const IMAGE: [&str; 7] =
    ["image/png", "image/bmp", "image/x-bmp", "image/x-MS-bmp", "image/webp", "image/jpeg", "image/gif"];
pub const URI_LIST: &str = "text/uri-list";
/// Only file managers offer these.
pub const COPIED_FILES: [&str; 3] =
    ["x-special/gnome-copied-files", "x-special/mate-copied-files", "application/x-kde-cutselection"];
pub const SOURCE_URL: [&str; 2] = ["chromium/x-source-url", "text/x-moz-url-priv"];

/// Enough for thousands of paths.
const MAX_FILE_LIST: u64 = 4 << 20;
const MAX_URL: u64 = 16 << 10;
const MAX_HINT: u64 = 64;
/// What an uncompressed picture needs besides its pixels.
const PICTURE_HEADER: u64 = 64 << 10;

/// Fetches one offered type. The second argument is the most bytes that are any use; the
/// answer is `None` when there are more or the program does not deliver.
pub type Fetch<'a> = dyn FnMut(&str, u64) -> Option<Vec<u8>> + 'a;

pub fn is_own(offer: &[String]) -> bool {
    offer.iter().any(|name| name == OWN)
}

/// Whether the program marked the copy as a secret, or it was made on a page of a password
/// manager. No answer counts as yes.
pub fn is_private(offer: &[String], fetch: &mut Fetch) -> bool {
    let is_marked = offer.iter().any(|name| name == PRIVATE)
        && fetch(PRIVATE, MAX_HINT).is_none_or(|hint| text::decode(&hint).trim() == "secret");
    is_marked || source_url(offer, fetch).is_some_and(|address| page::is_vault(&address))
}

/// The address of the page in the browser, if it said so.
fn source_url(offer: &[String], fetch: &mut Fetch) -> Option<String> {
    let address = fetch(first_of(&SOURCE_URL, offer)?, MAX_URL)?;
    Some(text::decode(&address).trim().to_owned())
}

/// What was read from one copy.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Contents {
    pub payloads: Vec<Payload>,
    pub source_url: Option<String>,
}

/// Asks for the types the user wants, as few as possible.
pub fn read(offer: &[String], options: &WatchOptions, fetch: &mut Fetch) -> Contents {
    let payloads = read_payloads(offer, options, fetch);
    if payloads.is_empty() {
        return Contents::default();
    }
    let source_url = source_url(offer, fetch).filter(|address| page::keep(address).is_some());
    Contents { payloads, source_url }
}

fn read_payloads(offer: &[String], options: &WatchOptions, fetch: &mut Fetch) -> Vec<Payload> {
    if options.files {
        let files = read_files(offer, fetch);
        if !files.is_empty() {
            return vec![Payload::new(Format::Files, files.join("\n").into_bytes())];
        }
    } else if first_of(&COPIED_FILES, offer).is_some() {
        // The text next to copied files is only their paths.
        return Vec::new();
    }

    let text = if options.text { read_text(offer, options.max_text, fetch) } else { None };
    let is_picture = text.as_deref().is_none_or(text::is_address);
    if options.images && is_picture {
        // Some programs offer the picture of a table with text that was too large to read.
        // That is still a copy of text.
        let text_was_skipped = options.text && text.is_none() && first_of(&TEXT, offer).is_some();
        if !text_was_skipped && let Some(png) = read_picture(offer, options.max_pixels, fetch) {
            return vec![Payload::new(Format::Png, png)];
        }
    }

    let Some(text) = text else { return Vec::new() };
    let mut payloads = vec![(first_of(&TEXT, offer), Payload::text(&text))];
    if options.formatting {
        let mut add = |names: &[&'static str], convert: fn(Vec<u8>) -> Payload| {
            let name = first_of(names, offer);
            let data = name.and_then(|name| fetch(name, options.max_text)).filter(|data| !data.is_empty());
            payloads.extend(data.map(|data| (name, convert(data))));
        };
        add(&[HTML], |data| Payload::new(Format::Html, html::fragment(&data).into_bytes()));
        add(&RTF, |data| Payload::new(Format::Rtf, data));
    }
    payloads.sort_by_key(|(name, _)| offer.iter().position(|offered| Some(offered.as_str()) == *name));
    payloads.into_iter().map(|(_, payload)| payload).collect()
}

/// The first of `names` that is on offer.
fn first_of<'a>(names: &[&'a str], offer: &[String]) -> Option<&'a str> {
    names.iter().copied().find(|name| offer.iter().any(|offered| offered == name))
}

fn read_files(offer: &[String], fetch: &mut Fetch) -> Vec<String> {
    first_of(&[URI_LIST, COPIED_FILES[0], COPIED_FILES[1]], offer)
        .and_then(|name| fetch(name, MAX_FILE_LIST))
        .map(|list| uri::paths(&text::decode(&list)))
        .unwrap_or_default()
}

/// Empty text is no text: GNOME empties the clipboard when the screen locks.
fn read_text(offer: &[String], max_bytes: u64, fetch: &mut Fetch) -> Option<String> {
    let data = fetch(first_of(&TEXT, offer)?, max_bytes)?;
    Some(text::with_unix_lines(text::decode(&data))).filter(|text| !text.is_empty())
}

fn read_picture(offer: &[String], max_pixels: u64, fetch: &mut Fetch) -> Option<Vec<u8>> {
    let data = fetch(first_of(&IMAGE, offer)?, max_pixels.saturating_add(PICTURE_HEADER))?;
    picture::to_png(data, max_pixels)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use image::{DynamicImage, ImageFormat};

    use super::*;

    const ALL: WatchOptions = WatchOptions {
        paused: false,
        text: true,
        formatting: true,
        images: true,
        files: true,
        max_text: 1000,
        max_pixels: 1000,
        respect_private: true,
        ignored_apps: Vec::new(),
    };

    /// A program that has something on the clipboard, and what it was asked for.
    struct Source<'a> {
        types: Vec<(&'a str, Vec<u8>)>,
        asked: Vec<String>,
    }

    impl<'a> Source<'a> {
        fn new(types: &[(&'a str, &[u8])]) -> Source<'a> {
            let types = types.iter().map(|(name, data)| (*name, data.to_vec())).collect();
            Source { types, asked: Vec::new() }
        }

        fn offer(&self) -> Vec<String> {
            self.types.iter().map(|(name, _)| (*name).to_owned()).collect()
        }

        fn read(&mut self, options: &WatchOptions) -> Contents {
            let offer = self.offer();
            read(&offer, options, &mut |name, max| self.fetch(name, max))
        }

        fn fetch(&mut self, name: &str, max: u64) -> Option<Vec<u8>> {
            self.asked.push(name.to_owned());
            let (_, data) = self.types.iter().find(|(offered, _)| *offered == name)?;
            (data.len() as u64 <= max).then(|| data.clone())
        }

        fn is_private(&mut self) -> bool {
            let offer = self.offer();
            is_private(&offer, &mut |name, max| self.fetch(name, max))
        }
    }

    fn picture(format: ImageFormat) -> Vec<u8> {
        let mut bytes = Vec::new();
        DynamicImage::new_rgb8(4, 2).write_to(&mut Cursor::new(&mut bytes), format).unwrap();
        bytes
    }

    fn formats(contents: &Contents) -> Vec<&str> {
        contents.payloads.iter().map(|payload| payload.format.as_str()).collect()
    }

    #[test]
    fn reads_text_with_its_formatting_in_the_offered_order() {
        let mut source = Source::new(&[
            ("TARGETS", b""),
            ("text/html", "<meta charset='utf-8'><b>dış</b>".as_bytes()),
            ("UTF8_STRING", "dış\r\nkapı".as_bytes()),
            ("text/rtf", b"{\\rtf1}"),
            ("chromium/x-source-url", b"https://example.com/a"),
        ]);
        let contents = source.read(&ALL);
        assert_eq!(formats(&contents), ["text/html", "text/plain", "text/rtf"]);
        assert_eq!(contents.payloads[0].as_str(), Some("<b>dış</b>"));
        assert_eq!(contents.payloads[1].as_str(), Some("dış\nkapı"));
        assert_eq!(contents.source_url.as_deref(), Some("https://example.com/a"));
    }

    #[test]
    fn never_asks_for_what_is_off() {
        let types: [(&str, &[u8]); 4] =
            [("text/plain", b"a"), ("text/html", b"<b>a</b>"), ("text/rtf", b"{}"), ("image/png", b"")];
        let mut source = Source::new(&types);
        source.read(&WatchOptions { formatting: false, images: false, ..ALL });
        assert_eq!(source.asked, ["text/plain"]);

        let mut source = Source::new(&types);
        let contents = source.read(&WatchOptions { text: false, images: false, ..ALL });
        assert_eq!((contents, source.asked), (Contents::default(), vec![]));
    }

    #[test]
    fn office_text_does_not_become_a_picture() {
        let png = picture(ImageFormat::Png);
        let mut source = Source::new(&[("UTF8_STRING", b"cell\tcell"), ("image/png", &png)]);
        assert_eq!(formats(&source.read(&ALL)), ["text/plain"]);
        assert_eq!(source.asked, ["UTF8_STRING"]);

        let large = "x".repeat(1001);
        let mut source = Source::new(&[("UTF8_STRING", large.as_bytes()), ("image/png", &png)]);
        assert_eq!(source.read(&ALL), Contents::default());
    }

    #[test]
    fn a_copied_picture_wins_over_its_address() {
        let png = picture(ImageFormat::Png);
        let types: [(&str, &[u8]); 3] =
            [("text/plain", b"https://a.example/x.png"), ("text/html", b"<img>"), ("image/png", &png)];
        assert_eq!(formats(&Source::new(&types).read(&ALL)), ["image/png"]);
        assert_eq!(
            formats(&Source::new(&types).read(&WatchOptions { images: false, ..ALL })),
            ["text/plain", "text/html"]
        );
        assert_eq!(formats(&Source::new(&types).read(&WatchOptions { text: false, ..ALL })), ["image/png"]);
    }

    #[test]
    fn pictures_are_converted_and_limited() {
        let bmp = picture(ImageFormat::Bmp);
        let mut source = Source::new(&[("image/jpeg", b"never read"), ("image/bmp", &bmp)]);
        let contents = source.read(&ALL);
        assert_eq!(source.asked, ["image/bmp"]);
        assert!(contents.payloads[0].data.starts_with(b"\x89PNG"));

        let small = WatchOptions { max_pixels: 4 * 2 * 4 - 1, ..ALL };
        assert_eq!(Source::new(&[("image/bmp", &bmp)]).read(&small), Contents::default());
    }

    #[test]
    fn copied_files_are_only_files() {
        let types: [(&str, &[u8]); 3] = [
            ("text/plain", b"/tmp/a b"),
            ("x-special/gnome-copied-files", b"copy\nfile:///tmp/a%20b"),
            ("text/uri-list", b"file:///tmp/a%20b\r\nfile:///tmp/c\r\n"),
        ];
        let contents = Source::new(&types).read(&ALL);
        assert_eq!(contents.payloads, [Payload::new(Format::Files, *b"/tmp/a b\n/tmp/c")]);
        let mut source = Source::new(&types);
        assert_eq!(source.read(&WatchOptions { files: false, ..ALL }), Contents::default());
        assert_eq!(source.asked, [""; 0]);
    }

    #[test]
    fn a_list_of_links_is_text() {
        let types: [(&str, &[u8]); 2] =
            [("text/uri-list", b"https://example.com"), ("text/plain", b"https://example.com")];
        for options in [ALL, WatchOptions { files: false, ..ALL }] {
            assert_eq!(formats(&Source::new(&types).read(&options)), ["text/plain"]);
        }
    }

    #[test]
    fn an_empty_clipboard_is_nothing() {
        for types in
            [vec![], vec![("text/plain", &b""[..])], vec![("text/plain", b"\0")], vec![("TARGETS", b"")]]
        {
            assert_eq!(Source::new(&types).read(&ALL), Contents::default());
        }
    }

    #[test]
    fn respects_the_hint_of_password_managers() {
        let hint = |content: &[u8]| Source::new(&[("text/plain", b"pw"), (PRIVATE, content)]).is_private();
        assert!(hint(b"secret"));
        assert!(hint(b"secret\0"));
        assert!(!hint(b"public"));
        assert!(!Source::new(&[("text/plain", b"secret")]).is_private());
        let on_page =
            |address: &[u8]| Source::new(&[("text/plain", b"pw"), (SOURCE_URL[0], address)]).is_private();
        assert!(on_page(b"https://vault.bitwarden.com/#/vault"));
        assert!(!on_page(b"https://example.com"));

        let mut silent = Source::new(&[(PRIVATE, &[0; 65])]);
        assert!(silent.is_private());
    }
}
