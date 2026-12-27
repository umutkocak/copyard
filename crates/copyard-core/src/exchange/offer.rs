//! The formats of one clip in programs that keep them as macOS or Qt gave them, and what
//! Copyard would have made of that copy.

use super::{Picture, formats};
use crate::{Format, Payload, transform::Transform};

/// Of a format that is there more than once, the last one counts.
#[derive(Default)]
pub struct Offer {
    files: Vec<String>,
    /// Addresses of pages, which are only text.
    links: Vec<String>,
    text: Option<String>,
    html: Option<String>,
    rtf: Option<Vec<u8>>,
    image: Option<Vec<u8>>,
}

impl Offer {
    pub fn add_text(&mut self, data: &[u8]) {
        self.text = Some(plain(data));
    }

    pub fn add_html(&mut self, data: &[u8]) {
        let html = plain(data);
        // The marks are left over from Windows. Without them everything was copied.
        let html = if html.contains("<!--StartFragment") {
            formats::html(html.as_bytes()).map(|html| html.fragment)
        } else {
            Some(html)
        };
        self.html = html.filter(|html| !html.trim().is_empty());
    }

    pub fn add_rtf(&mut self, data: &[u8]) {
        // An older format of mail goes by the same name.
        if data.starts_with(b"{\\rtf") {
            self.rtf = Some(formats::trim_zeros(data).to_vec());
        }
    }

    /// The addresses of files or pages, one per line.
    pub fn add_addresses(&mut self, data: &[u8]) {
        for line in plain(data).lines().map(str::trim) {
            // Lines like this are comments.
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            match file_path(line) {
                Some(path) => self.files.push(path),
                None => self.links.push(line.to_owned()),
            }
        }
    }

    /// An image file. `kind` is how the names of such files end.
    pub fn add_image(&mut self, kind: &str, data: Vec<u8>) {
        // The same image is often there in several formats, and a PNG needs no work.
        let is_better = kind == "png" || !self.image.as_deref().is_some_and(formats::is_png);
        if is_better && formats::is_image_ending(kind) && !data.is_empty() {
            self.image = Some(data);
        }
    }

    pub fn text(&self) -> Option<&str> {
        self.text.as_deref()
    }

    pub fn has_files(&self) -> bool {
        !self.files.is_empty()
    }

    /// The files are not what was copied, only another way to get it.
    pub fn forget_files(&mut self) {
        self.files.clear();
    }

    pub fn has_content(&self) -> bool {
        self.text.is_some() || self.html.is_some() || self.rtf.is_some() || self.image.is_some()
    }

    /// The same choice as for a new copy: next to files there are only their names, office
    /// programs add a picture to a text, and browsers add the address to an image. `None` if
    /// there is nothing Copyard can keep.
    pub fn choose(self) -> Option<(Vec<Payload>, Option<Picture>)> {
        if !self.files.is_empty() {
            return Some((vec![Payload::new(Format::Files, self.files.join("\n").into_bytes())], None));
        }
        let text = self.text.or_else(|| (!self.links.is_empty()).then(|| self.links.join("\n")));
        if let Some(image) = self.image
            && text.as_deref().is_none_or(|text| text.trim().is_empty() || is_address(text))
        {
            return Some((Vec::new(), Some(Picture::File(image))));
        }
        let text = text.map(|text| Payload::text(&text));
        let html = self.html.map(|html| Payload::new(Format::Html, html.into_bytes()));
        let rtf = self.rtf.map(|rtf| Payload::new(Format::Rtf, rtf));
        let payloads: Vec<Payload> = [text, html, rtf].into_iter().flatten().collect();
        (!payloads.is_empty()).then_some((payloads, None))
    }
}

fn plain(data: &[u8]) -> String {
    let mut text = formats::any_text(data);
    text.truncate(text.trim_end_matches('\0').len());
    text
}

fn is_address(text: &str) -> bool {
    let text = text.trim();
    ["http://", "https://", "file://", "data:image/", "blob:"].iter().any(|start| text.starts_with(start))
        && !text.contains(char::is_whitespace)
}

/// The path behind an address such as `file:///home/jane/a%20b` or `file:///C:/a`. `None`
/// for pages and for files on another computer.
fn file_path(address: &str) -> Option<String> {
    let path = address.strip_prefix("file://")?;
    let path = path.strip_prefix("localhost").unwrap_or(path);
    let path = Transform::UrlDecode.apply(path).ok()?;
    if !path.starts_with('/') || path.contains(['\n', '\r', '\0']) {
        return None;
    }
    let is_on_a_drive = matches!(path.as_bytes(), [_, drive, b':', b'/', ..] if drive.is_ascii_alphabetic());
    Some(if is_on_a_drive { path[1..].replace('/', "\\") } else { path })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn formats_of(offer: Offer) -> Vec<Format> {
        let (payloads, picture) = offer.choose().unwrap();
        payloads.into_iter().map(|payload| payload.format).chain(picture.map(|_| Format::Png)).collect()
    }

    #[test]
    fn addresses_become_paths() {
        assert_eq!(file_path("file:///home/jane/a%20b%C5%9F").unwrap(), "/home/jane/a bş");
        assert_eq!(file_path("file://localhost/tmp/a").unwrap(), "/tmp/a");
        assert_eq!(file_path("file:///C:/Users/a.txt").unwrap(), "C:\\Users\\a.txt");
        for other in
            ["https://example.com/a", "file://server/share/a", "file:///a%0Ab", "file:///a%ff", "file://"]
        {
            assert_eq!(file_path(other), None, "{other}");
        }
    }

    #[test]
    fn the_same_is_kept_as_of_a_new_copy() {
        let add = |change: &dyn Fn(&mut Offer)| {
            let mut offer = Offer::default();
            offer.add_image("bmp", b"BM".to_vec());
            offer.add_html(b"<b>a</b>");
            change(&mut offer);
            offer
        };
        assert_eq!(formats_of(add(&|_| {})), [Format::Png]);
        assert_eq!(formats_of(add(&|offer| offer.add_text(b"https://example.com/a.png\0"))), [Format::Png]);
        assert_eq!(formats_of(add(&|offer| offer.add_text(b"a"))), [Format::Text, Format::Html]);
        assert_eq!(
            formats_of(add(&|offer| offer.add_addresses(b"# from\r\nfile:///a\r\n"))),
            [Format::Files]
        );

        let mut links = Offer::default();
        links.add_addresses(b"https://example.com/a\r\nhttps://example.com/b\r\n");
        let (payloads, _) = links.choose().unwrap();
        assert_eq!(payloads, [Payload::text("https://example.com/a\nhttps://example.com/b")]);
        assert!(Offer::default().choose().is_none());
    }

    #[test]
    fn what_programs_put_around_the_content_goes() {
        let mut offer = Offer::default();
        offer.add_html(b"<html><body>\r\n<!--StartFragment--><i>a</i><!--EndFragment-->\r\n</body></html>");
        assert_eq!(offer.html.as_deref(), Some("<i>a</i>"));
        offer.add_html(b"before <i>a</i>");
        assert_eq!(offer.html.as_deref(), Some("before <i>a</i>"));
        offer.add_text(&[0xff, 0xfe, b'a', 0, b'b', 0]);
        assert_eq!(offer.text(), Some("ab"));
        offer.add_rtf(b"<bold>a</bold>");
        assert_eq!(offer.rtf, None);
        offer.add_rtf(b"{\\rtf1 a}\0");
        assert_eq!(offer.rtf.as_deref(), Some(&b"{\\rtf1 a}"[..]));
    }

    #[test]
    fn a_png_wins_over_other_images() {
        let png = [&b"\x89PNG\r\n\x1a\n"[..], b"rest"].concat();
        let mut offer = Offer::default();
        for (kind, data) in [("bmp", &b"BM"[..]), ("png", &png), ("jpeg", b"\xff\xd8"), ("svg+xml", b"<svg>")]
        {
            offer.add_image(kind, data.to_vec());
        }
        assert_eq!(offer.image, Some(png));
    }
}
