//! Decides what a capture is and which of its formats are kept.

use std::borrow::Cow;

use super::{Result, SkipReason, picture::Picture};
use crate::{Capture, Format, Kind, Payload, classify, secrets, settings::Capture as Settings};

pub(super) enum Reading<'a> {
    Content(Box<Content<'a>>),
    Skip(SkipReason),
}

/// The content of one clip, ready to be stored.
pub(super) struct Content<'a> {
    pub kind: Kind,
    /// Clips with the same hash are the same clip.
    pub hash: blake3::Hash,
    /// What was copied, or the paths of the files. Empty for an image.
    pub text: Cow<'a, str>,
    pub language: Option<&'static str>,
    pub sensitive: bool,
    pub picture: Option<Picture>,
    pub files: usize,
    pub payloads: Vec<Payload>,
}

/// The words a password or a key is found by.
const HIDDEN: &str = "password key secret token";

impl Content<'_> {
    /// What search compares. A password is not found by its own letters: whoever looks at the
    /// screen while someone types could guess them one by one from what stays in the list.
    pub fn findable(&self) -> &str {
        if self.sensitive { HIDDEN } else { &self.text }
    }
}

/// Files win over text and text wins over an image, because programs add the lesser ones
/// as a fallback: a spreadsheet also offers a picture of its cells.
pub(super) fn read<'a>(capture: &'a Capture, settings: &Settings) -> Result<Reading<'a>> {
    if let Some(paths) = text_of(capture, &Format::Files) {
        if !settings.files {
            return Ok(Reading::Skip(SkipReason::TypeOff));
        }
        let content = Content::files(paths, kept(capture, &Format::Files, settings));
        return Ok(Reading::Content(Box::new(content)));
    }
    if let Some(text) = text_of(capture, &Format::Text) {
        return Ok(read_text(text, capture, settings));
    }
    let image = capture.payload(&Format::Png).filter(|png| !png.data.is_empty());
    let Some(png) = image else {
        return Ok(Reading::Skip(SkipReason::Empty));
    };
    if !settings.images {
        return Ok(Reading::Skip(SkipReason::TypeOff));
    }
    if !fits(png.data.len(), settings.max_image) {
        return Ok(Reading::Skip(SkipReason::TooLarge));
    }
    let content = Content::image(&png.data, kept(capture, &Format::Png, settings))?;
    Ok(Reading::Content(Box::new(content)))
}

fn read_text<'a>(text: Cow<'a, str>, capture: &Capture, settings: &Settings) -> Reading<'a> {
    if !settings.text {
        return Reading::Skip(SkipReason::TypeOff);
    }
    if !fits(text.len(), settings.max_text) {
        return Reading::Skip(SkipReason::TooLarge);
    }
    let content = Content::text(text, kept(capture, &Format::Text, settings));
    if content.sensitive && settings.skip_secrets {
        return Reading::Skip(SkipReason::Secret);
    }
    Reading::Content(Box::new(content))
}

/// The text of a format, unless there is nothing to read in it.
fn text_of<'a>(capture: &'a Capture, format: &Format) -> Option<Cow<'a, str>> {
    let text = String::from_utf8_lossy(&capture.payload(format)?.data);
    (!text.trim().is_empty()).then_some(text)
}

/// The main format and the ones that may be stored next to it, each once.
fn kept(capture: &Capture, main: &Format, settings: &Settings) -> Vec<Payload> {
    let mut kept: Vec<Payload> = Vec::new();
    for payload in &capture.payloads {
        let new = kept.iter().all(|other| other.format != payload.format);
        if new && (payload.format == *main || is_wanted(payload, settings)) {
            kept.push(payload.clone());
        }
    }
    kept
}

fn is_wanted(payload: &Payload, settings: &Settings) -> bool {
    let size = payload.data.len();
    if size == 0 {
        return false;
    }
    match payload.format {
        Format::Text => settings.text && fits(size, settings.max_text) && !is_blank(payload),
        Format::Html | Format::Rtf => settings.formatting && fits(size, settings.max_text),
        Format::Png => settings.images && fits(size, settings.max_image),
        Format::Files => settings.files && !is_blank(payload),
        Format::Other(_) => fits(size, settings.max_text),
    }
}

fn is_blank(payload: &Payload) -> bool {
    payload.as_str().is_some_and(|text| text.trim().is_empty())
}

/// A limit of zero is no limit, like in the history settings.
fn fits(size: usize, limit: u64) -> bool {
    limit == 0 || size as u64 <= limit
}

impl<'a> Content<'a> {
    pub fn text(text: Cow<'a, str>, payloads: Vec<Payload>) -> Content<'a> {
        let found = classify::classify(&text);
        Content {
            kind: found.kind,
            hash: hash("text", [text.as_bytes()]),
            language: found.language,
            sensitive: secrets::detect(&text).is_some(),
            picture: None,
            files: 0,
            payloads,
            text,
        }
    }

    fn files(paths: Cow<'a, str>, payloads: Vec<Payload>) -> Content<'a> {
        Content {
            kind: Kind::Files,
            hash: hash("files", paths_in(&paths).map(str::as_bytes)),
            language: None,
            sensitive: false,
            picture: None,
            files: paths_in(&paths).count(),
            payloads,
            text: paths,
        }
    }

    fn image(png: &[u8], payloads: Vec<Payload>) -> Result<Content<'a>> {
        let picture = Picture::open(png)?;
        Ok(Content {
            kind: Kind::Image,
            hash: picture.hash(png),
            text: Cow::Borrowed(""),
            language: None,
            sensitive: false,
            picture: Some(picture),
            files: 0,
            payloads,
        })
    }

    /// The same content without the capture it was read from.
    pub fn into_owned(self) -> Content<'static> {
        Content {
            kind: self.kind,
            hash: self.hash,
            text: Cow::Owned(self.text.into_owned()),
            language: self.language,
            sensitive: self.sensitive,
            picture: self.picture,
            files: self.files,
            payloads: self.payloads,
        }
    }

    pub fn is_rich(&self) -> bool {
        self.payloads.iter().any(|payload| is_formatting(&payload.format))
    }

    pub fn size(&self) -> usize {
        self.payloads.iter().map(|payload| payload.data.len()).sum()
    }
}

pub(super) fn is_formatting(format: &Format) -> bool {
    matches!(format, Format::Html | Format::Rtf)
}

pub(super) fn paths_in(text: &str) -> impl Iterator<Item = &str> {
    text.lines().filter(|path| !path.trim().is_empty())
}

/// `what` keeps a text apart from a list of files that reads the same.
fn hash<'a>(what: &str, parts: impl IntoIterator<Item = &'a [u8]>) -> blake3::Hash {
    let mut hasher = blake3::Hasher::new();
    hasher.update(what.as_bytes());
    for part in parts {
        hasher.update(b"\0");
        hasher.update(part);
    }
    hasher.finalize()
}
