//! What Copyard offers to other programs for a clip.

use std::{borrow::Cow, fmt::Write, sync::Arc};

use copyard_core::{Format, Payload};

use super::unix::{
    html,
    offer::{COPIED_FILES, HTML, IMAGE, OWN, RTF, TEXT, URI_LIST},
};

/// One type, with its content.
pub type Offered = (Cow<'static, str>, Arc<[u8]>);

pub fn offer(payloads: &[Payload]) -> Vec<Offered> {
    let mut offer: Vec<Offered> = Vec::new();
    for payload in payloads {
        match &payload.format {
            Format::Text => offer_text(&payload.data, &mut offer),
            Format::Html => {
                let html = html::with_charset(&String::from_utf8_lossy(&payload.data));
                offer.push((HTML.into(), html.into()));
            }
            Format::Rtf => offer.extend(RTF.map(|name| (name.into(), payload.data.clone()))),
            Format::Png => offer.push((IMAGE[0].into(), payload.data.clone())),
            Format::Files => offer_files(&String::from_utf8_lossy(&payload.data), &mut offer),
            // Names without a slash come from other systems and mean nothing here.
            Format::Other(name) if name.contains('/') => {
                offer.push((name.clone().into(), payload.data.clone()));
            }
            Format::Other(_) => {}
        }
    }
    if !offer.is_empty() {
        offer.push((OWN.into(), Arc::default()));
    }
    // A clip with files and with text offers the text of both, and only one can be there.
    let mut seen: Vec<Cow<'static, str>> = Vec::new();
    offer.retain(|(name, _)| {
        let is_new = !seen.contains(name);
        seen.push(name.clone());
        is_new
    });
    offer
}

fn offer_text(text: &Arc<[u8]>, offer: &mut Vec<Offered>) {
    offer.extend(TEXT[..4].iter().map(|name| (Cow::from(*name), text.clone())));
    // Old X11 programs know nothing else, and this one is always Latin-1.
    let latin1 = std::str::from_utf8(text)
        .ok()
        .and_then(|text| text.chars().map(|char| u8::try_from(char).ok()).collect::<Option<Vec<u8>>>());
    offer.extend(latin1.map(|text| (TEXT[4].into(), text.into())));
}

fn offer_files(paths: &str, offer: &mut Vec<Offered>) {
    offer.push((COPIED_FILES[0].into(), copied_files(paths).into_bytes().into()));
    offer.push((URI_LIST.into(), uri_list(paths).into_bytes().into()));
    offer_text(&paths.as_bytes().into(), offer);
}

/// The content of `text/uri-list` for paths given one per line.
fn uri_list(paths: &str) -> String {
    paths.lines().map(|path| uri(path) + "\r\n").collect()
}

/// The content of `x-special/gnome-copied-files` for paths given one per line.
fn copied_files(paths: &str) -> String {
    paths.lines().fold("copy".to_owned(), |list, path| list + "\n" + &uri(path))
}

fn uri(path: &str) -> String {
    let mut uri = String::from("file://");
    for byte in path.bytes() {
        // What GLib leaves readable, so file managers see the address they would write.
        if byte.is_ascii_alphanumeric() || b"-_.~/!$&'()*+,:=@".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    uri
}

#[cfg(test)]
mod tests {
    use super::{
        super::unix::{offer as offered, uri::paths},
        *,
    };
    use crate::clipboard::WatchOptions;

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

    #[test]
    fn a_written_clip_reads_back() {
        let picture = image::DynamicImage::new_rgb8(4, 2);
        let mut png = std::io::Cursor::new(Vec::new());
        picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let clips = [
            vec![Payload::text("dış kapı"), Payload::new(Format::Html, "<b>dış</b>".as_bytes())],
            vec![Payload::text("a"), Payload::new(Format::Rtf, *b"{\\rtf1 a}")],
            vec![Payload::new(Format::Png, png.into_inner())],
            vec![Payload::new(Format::Files, "/tmp/ğ ü\n/tmp/b".as_bytes())],
        ];
        for clip in clips {
            let offer = offer(&clip);
            let names: Vec<String> = offer.iter().map(|(name, _)| name.to_string()).collect();
            assert!(offered::is_own(&names));
            let contents = offered::read(&names, &ALL, &mut |name, _| {
                offer.iter().find(|(offered, _)| offered == name).map(|(_, data)| data.to_vec())
            });
            assert_eq!(contents.payloads, clip);
        }
    }

    #[test]
    fn offers_latin1_only_when_the_text_fits() {
        let offers = |text: &str| offer(&[Payload::text(text)]).iter().any(|(name, _)| name == "STRING");
        assert!(offers("café"));
        assert!(!offers("ş"));
        let offer = offer(&[Payload::text("é")]);
        let (_, latin1) = offer.iter().find(|(name, _)| name == "STRING").unwrap();
        assert_eq!(&latin1[..], b"\xe9");
    }

    #[test]
    fn offers_each_type_once_and_nothing_for_an_empty_clip() {
        let clip = [Payload::new(Format::Files, *b"/tmp/a"), Payload::text("/tmp/a")];
        let types = offer(&clip);
        for (name, _) in &types {
            assert_eq!(types.iter().filter(|(other, _)| other == name).count(), 1, "{name}");
        }
        assert!(offer(&[]).is_empty());
    }

    #[test]
    fn other_formats_only_under_names_that_mean_something_here() {
        let other = |name: &str| offer(&[Payload::new(Format::Other(name.to_owned()), *b"y")]);
        assert_eq!(other("image/svg+xml")[0], ("image/svg+xml".into(), (*b"y").into()));
        assert!(other("Rich Text Format").is_empty());
    }

    #[test]
    fn written_file_lists_read_back() {
        let files = "/home/ada/Masaüstü/dış kapı (1).txt\n/tmp/a#b?c%d;e\n/tmp/🙂";
        for list in [uri_list(files), copied_files(files)] {
            assert_eq!(paths(&list).join("\n"), files);
            assert!(list.is_ascii());
        }
    }

    #[test]
    fn writes_file_lists_in_the_usual_form() {
        assert_eq!(uri_list("/a b\n/c"), "file:///a%20b\r\nfile:///c\r\n");
        assert_eq!(copied_files("/a b\n/c"), "copy\nfile:///a%20b\nfile:///c");
        assert_eq!(uri_list(""), "");
    }
}
