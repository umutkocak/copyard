//! Clips on their way out of the panel, into whatever program the user drops them on.

use copyard_core::{ClipDetail, ClipId, ClipRow, Kind, classify};
use copyard_platform::drag::{self, Colors, Goods, Label};
use gpui::{App, Entity, Hsla, RenderImage, Rgba, rgb};

use super::{
    content::{self, ContentError},
    file::{self, File},
    item, words,
};
use crate::{
    model::{Model, pictures::Picture},
    request::Form,
    theme::{ActiveTheme, contrast},
};

/// As many letters as fit on what hangs at the pointer, and a few more.
const LETTERS: usize = 160;

/// What programs get when these clips are dropped on them.
pub fn goods(clips: &[ClipId], model: &Model) -> Result<Goods, ContentError> {
    let details: Vec<ClipDetail> = clips.iter().filter_map(|clip| model.detail(*clip)).collect();
    let is_any = |kind: Kind| details.iter().any(|detail| detail.row.kind == kind);
    let payloads = match content::payloads(clips, Form::Original, model) {
        // Together they have no text, but each is a file.
        Err(ContentError::NoText) if is_any(Kind::Image) => Vec::new(),
        payloads => payloads?,
    };
    let link = match details.as_slice() {
        [detail] if detail.row.kind == Kind::Link => Some(file::address(&detail.text)),
        _ => None,
    };
    // Copied files are files already. And nobody should find a password on the desktop.
    let files = if is_any(Kind::Files) {
        Vec::new()
    } else {
        let plain = details.iter().filter(|detail| !detail.row.sensitive);
        apart(plain.filter_map(|detail| File::of(detail.row.id, model)).collect())
    };
    let folder = model.worker().drag_folder();
    Ok(Goods { payloads, link, files, files_for_all: is_any(Kind::Image), folder })
}

/// Gives files with the same name different ones.
fn apart(files: Vec<File>) -> Vec<drag::File> {
    let mut taken: Vec<String> = Vec::with_capacity(files.len());
    let named = files.into_iter().map(|File { name, data }| {
        let (stem, ending) = name.rsplit_once('.').unwrap_or((&name, ""));
        let names = (2..).map(|number| format!("{stem} ({number}).{ending}"));
        let is_free = |name: &String| !taken.iter().any(|taken| taken.eq_ignore_ascii_case(name));
        let name = std::iter::once(name.clone()).chain(names).find(is_free).unwrap_or(name.clone());
        taken.push(name.clone());
        drag::File { name, content: data }
    });
    named.collect()
}

/// What hangs at the pointer meanwhile. Nothing when the clip is gone.
pub fn label(clips: &[ClipId], scale: f32, model: &Entity<Model>, cx: &mut App) -> Option<Label> {
    let first = *clips.first()?;
    let row = model.read(cx).detail(first)?.row;
    let picture = match row.kind {
        Kind::Image => model.update(cx, |model, cx| model.preview(first, cx)),
        _ => Picture::Missing,
    };
    let picture = match picture {
        Picture::Ready(image) => multiplied(&image),
        _ => None,
    };
    let theme = cx.theme();
    let color = (row.kind == Kind::Color).then(|| classify::parse_color(&row.preview)).flatten();
    let colors = match color {
        // The patch is the colour that is dragged.
        Some(color) => dyed(item::color(color)),
        None => {
            Colors { ground: bytes(theme.accent), ink: bytes(theme.on_accent), seam: SEAM, on_seam: ON_SEAM }
        }
    };
    Some(Label { text: text(&row), picture, count: clips.len(), colors, scale })
}

/// The amber of the stitches in the logo, and the letters on it.
const SEAM: [u8; 3] = [0xFF, 0xC0, 0x4D];
const ON_SEAM: [u8; 3] = [0x3A, 0x22, 0x00];

fn dyed(ground: Hsla) -> Colors {
    let (light, dark): (Hsla, Hsla) = (rgb(0xFFFFFF).into(), rgb(0x1A1D22).into());
    let ink = if contrast(ground, light) >= contrast(ground, dark) { light } else { dark };
    Colors { ground: bytes(ground), ink: bytes(ink), seam: bytes(ink), on_seam: bytes(ground) }
}

fn bytes(color: Hsla) -> [u8; 3] {
    let Rgba { r, g, b, .. } = color.into();
    [r, g, b].map(|part| (part * 255.).round() as u8)
}

fn text(row: &ClipRow) -> String {
    let words = words::words(row);
    if words.head.is_empty() {
        return words::facts(row).join(" · ");
    }
    let between = if row.lines > 1 || row.kind == Kind::Files { "\n" } else { " " };
    let text = if words.body.is_empty() { words.head } else { [words.head, words.body].join(between) };
    text.chars().take(LETTERS).collect()
}

/// The pixels of a picture, multiplied with their alpha.
fn multiplied(image: &RenderImage) -> Option<drag::Picture> {
    let size = image.size(0);
    let mut pixels = image.as_bytes(0)?.to_vec();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        for part in &mut pixel[..3] {
            *part = (u32::from(*part) * alpha / 255) as u8;
        }
    }
    let (width, height) = (size.width.0 as u32, size.height.0 as u32);
    Some(drag::Picture { width, height, pixels })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_with_the_same_name_get_a_number() {
        let file = |name: &str| File { name: name.into(), data: Vec::new().into() };
        let files = apart(vec![file("a.png"), file("A.png"), file("a.png"), file("a.txt")]);
        let names: Vec<_> = files.iter().map(|file| file.name.as_str()).collect();
        assert_eq!(names, ["a.png", "A (2).png", "a (3).png", "a.txt"]);
    }

    #[test]
    fn a_colour_can_be_read_on_itself() {
        for (color, ink) in [(0xFFFFFF, [0x1A, 0x1D, 0x22]), (0x0F7B5C, [0xFF; 3])] {
            let colors = dyed(rgb(color).into());
            assert_eq!(colors.ink, ink);
            assert_eq!(u32::from_be_bytes([0, colors.ground[0], colors.ground[1], colors.ground[2]]), color);
        }
    }
}

#[cfg(all(test, feature = "snapshots"))]
mod goods_tests {
    use copyard_core::{Capture, Format, Payload, settings::Settings, time};
    use gpui::TestAppContext;

    use super::*;
    use crate::testing;

    /// What a program gets when everything that is in these captures is dropped on it at once.
    fn goods_of(captures: Vec<Capture>, cx: &mut TestAppContext) -> Goods {
        let mut clips = Vec::new();
        let fill = |store: &mut _| {
            clips.extend(captures.into_iter().map(|capture| testing::copy(capture, store)));
        };
        let model = testing::model(Settings::default(), fill, cx);
        model.read_with(cx, |model, _| goods(&clips, model)).unwrap()
    }

    fn text(text: &str) -> Capture {
        Capture::text(text, time::now())
    }

    /// A picture with a single pixel.
    fn picture(color: [u8; 3]) -> Capture {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(1, 1, image::Rgb(color))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        Capture { payloads: vec![Payload::new(Format::Png, png.into_inner())], ..text("") }
    }

    fn names(goods: &Goods) -> Vec<&str> {
        goods.files.iter().map(|file| file.name.as_str()).collect()
    }

    #[gpui::test]
    fn a_text_is_a_text_and_a_file(cx: &mut TestAppContext) {
        let goods = goods_of(vec![text("Buy milk\nand bread")], cx);
        assert_eq!(goods.payloads, [Payload::text("Buy milk\nand bread")]);
        assert_eq!(names(&goods), ["Buy milk.txt"]);
        assert_eq!(&*goods.files[0].content, b"Buy milk\nand bread");
        assert_eq!((goods.link, goods.files_for_all), (None, false));
    }

    #[gpui::test]
    fn a_link_is_a_link_too(cx: &mut TestAppContext) {
        let goods = goods_of(vec![text("example.com/a")], cx);
        assert_eq!(goods.link.as_deref(), Some("https://example.com/a"));
        assert_eq!(goods.files.len(), 1);
    }

    #[gpui::test]
    fn pictures_are_files_for_every_program(cx: &mut TestAppContext) {
        let one = goods_of(vec![picture([1, 2, 3])], cx);
        assert_eq!((one.payloads.len(), one.files.len(), one.files_for_all), (1, 1, true));
        // They were copied in the same second.
        let two = goods_of(vec![picture([1, 2, 3]), picture([3, 2, 1])], cx);
        assert!(two.payloads.is_empty() && two.files_for_all, "{two:?}");
        assert!(two.files.len() == 2 && two.files[0].name != two.files[1].name, "{:?}", names(&two));
    }

    #[gpui::test]
    fn a_password_never_becomes_a_file(cx: &mut TestAppContext) {
        let secret = concat!("ghp_", "16C7e42F292c6912E7710c838347Ae178B4a");
        let goods = goods_of(vec![text(secret), text("Buy milk")], cx);
        assert_eq!(names(&goods), ["Buy milk.txt"]);
        assert!(!goods.payloads.is_empty());
    }

    #[gpui::test]
    fn copied_files_stay_the_files_they_are(cx: &mut TestAppContext) {
        let files = Payload::new(Format::Files, b"C:\\Photos\\a.jpg".to_vec());
        let goods = goods_of(vec![Capture { payloads: vec![files.clone()], ..text("") }], cx);
        assert!(goods.payloads.contains(&files) && goods.files.is_empty(), "{goods:?}");
    }
}
