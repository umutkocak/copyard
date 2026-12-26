//! What a card shows: a picture, a colour or a text.

use std::{ops::Range, sync::Arc};

use copyard_core::{ClipDetail, Kind, classify};
use gpui::{
    App, Hsla, RenderImage, SharedString, TextRun, WindowTextSystem, WrapBoundary, black, font, px, white,
};
use image::{Frame, RgbaImage, imageops};

use crate::{
    clip::{
        highlight::{self, Token},
        item,
    },
    ui::{FONT, MONO},
};

/// All measures of a text, in points and without zoom.
pub const TEXT: f32 = 13.;
pub const LINE: f32 = 20.;
pub const PADDING: f32 = 14.;
const MAX_WIDTH: f32 = 340.;
/// Longer texts are scrolled.
const MAX_HEIGHT: f32 = 440.;
const MAX_CHARS: usize = 20_000;
const COLOR: (f32, f32) = (168., 112.);

pub enum Content {
    Picture(Picture),
    Color { color: Hsla, ink: Hsla, name: SharedString },
    Text(Text),
}

pub struct Text {
    pub text: SharedString,
    pub code: Vec<(Range<usize>, Token)>,
    pub is_code: bool,
    /// How much of it does not fit on a card, in points. Known after [`Content::size`].
    pub hidden: f32,
}

impl Text {
    pub fn font(&self) -> &'static str {
        if self.is_code { MONO } else { FONT }
    }

    /// Writes a line break wherever the text does not fit, so that the lines are the same in
    /// every size, and tells how much room they need.
    fn break_lines(&mut self, cx: &App) -> (f32, f32) {
        let run = TextRun {
            len: self.text.len(),
            font: font(self.font()),
            color: black(),
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let wrap = MAX_WIDTH - 2. * PADDING;
        let system = WindowTextSystem::new(cx.text_system().clone());
        let Ok(lines) = system.shape_text(self.text.clone(), px(TEXT), &[run], Some(px(wrap)), None) else {
            return (wrap, LINE);
        };
        let widest = lines.iter().map(|line| f32::from(line.width())).fold(0., f32::max);
        let (mut breaks, mut start) = (Vec::new(), 0);
        for line in &lines {
            let glyph =
                |boundary: &WrapBoundary| line.runs()[boundary.run_ix].glyphs[boundary.glyph_ix].index;
            breaks.extend(line.wrap_boundaries().iter().map(|boundary| start + glyph(boundary)));
            start += line.len() + 1;
        }
        // Words that run from right to left come in the other order.
        breaks.sort_unstable();
        breaks.dedup();
        breaks.retain(|at| self.text.is_char_boundary(*at));
        let count = lines.len() + breaks.len();
        with_breaks(&mut self.text, &mut self.code, &breaks);
        (widest.min(wrap).ceil(), count as f32 * LINE)
    }
}

/// Adds line breaks before these places. What is coloured moves along.
fn with_breaks(text: &mut SharedString, code: &mut [(Range<usize>, Token)], breaks: &[usize]) {
    if breaks.is_empty() {
        return;
    }
    let mut broken = String::with_capacity(text.len() + breaks.len());
    let mut from = 0;
    for &to in breaks {
        broken.push_str(&text[from..to]);
        broken.push('\n');
        from = to;
    }
    broken.push_str(&text[from..]);
    *text = broken.into();
    for (range, _) in code {
        let start = range.start + breaks.partition_point(|at| *at <= range.start);
        let end = range.end + breaks.partition_point(|at| *at < range.end);
        *range = start..end;
    }
}

impl Content {
    /// `None` for what is no text. Pictures are read by the caller.
    pub fn of_text(clip: &ClipDetail) -> Option<Content> {
        let text = clip.text.trim_end();
        if text.trim().is_empty() || matches!(clip.row.kind, Kind::Image | Kind::Files) {
            return None;
        }
        if let Some(color) = classify::parse_color(text).filter(|_| clip.row.kind == Kind::Color) {
            let color = item::color(color);
            let ink = if color.l > 0.62 || color.a < 0.5 { black() } else { white() };
            return Some(Content::Color { color, ink, name: text.trim().to_owned().into() });
        }
        let end = text.char_indices().nth(MAX_CHARS).map(|(index, _)| index);
        let text =
            SharedString::from(end.map_or_else(|| text.to_owned(), |end| format!("{}…", &text[..end])));
        let is_code = clip.row.kind == Kind::Code;
        let code = match is_code {
            true => highlight::highlight(&text, clip.row.language.as_deref()),
            false => Vec::new(),
        };
        Some(Content::Text(Text { text, code, is_code, hidden: 0. }))
    }

    /// How large the card is without zoom, in points. For a picture that is its size in pixels.
    /// A text is broken into lines for it.
    pub fn size(&mut self, cx: &App) -> (f32, f32) {
        match self {
            Content::Picture(picture) => (picture.width as f32, picture.height as f32),
            Content::Color { .. } => COLOR,
            Content::Text(text) => {
                let (width, height) = text.break_lines(cx);
                let height = height + 2. * PADDING;
                text.hidden = (height - MAX_HEIGHT).max(0.);
                ((width + 2. * PADDING).max(72.), height.min(MAX_HEIGHT))
            }
        }
    }
}

/// A picture with its real size in pixels.
pub struct Picture {
    pub image: Arc<RenderImage>,
    pub width: u32,
    pub height: u32,
    /// The same picture in the size it is shown in, when that is much smaller. The graphics
    /// card alone would leave pixels out.
    pub small: Option<Arc<RenderImage>>,
}

impl Picture {
    pub fn new(image: Arc<RenderImage>) -> Picture {
        let size = image.size(0);
        Picture { image, width: size.width.0 as u32, height: size.height.0 as u32, small: None }
    }

    /// What to draw in a frame of this width.
    pub fn in_width(&self, width: u32) -> Arc<RenderImage> {
        let fits = |image: &&Arc<RenderImage>| image.size(0).width.0.unsigned_abs() == width;
        self.small.as_ref().filter(fits).unwrap_or(&self.image).clone()
    }
}

/// Scales a picture down with every pixel counted. Slow enough to be done in the background.
pub fn scaled(image: &RenderImage, width: u32, height: u32) -> Option<Arc<RenderImage>> {
    let size = image.size(0);
    let pixels = image.as_bytes(0)?.to_vec();
    let whole = RgbaImage::from_raw(size.width.0 as u32, size.height.0 as u32, pixels)?;
    let small = imageops::resize(&whole, width.max(1), height.max(1), imageops::FilterType::CatmullRom);
    Some(Arc::new(RenderImage::new(vec![Frame::new(small)])))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(width: u32, height: u32) -> Picture {
        let pixels = RgbaImage::from_pixel(width, height, image::Rgba([10, 20, 30, 255]));
        Picture::new(Arc::new(RenderImage::new(vec![Frame::new(pixels)])))
    }

    #[test]
    fn a_small_version_is_used_only_in_its_own_size() {
        let mut picture = picture(40, 20);
        assert_eq!((picture.width, picture.height), (40, 20));
        picture.small = scaled(&picture.image, 10, 5);
        let width = |shown: u32| picture.in_width(shown).size(0).width.0;
        assert_eq!((width(10), width(11), width(40)), (10, 40, 40));
        let small = picture.small.as_ref().unwrap();
        assert_eq!(small.as_bytes(0).unwrap()[..4], [10, 20, 30, 255]);
    }

    #[test]
    fn colours_stay_on_their_words_when_lines_break() {
        let mut text = SharedString::from("let name = open(path)");
        let token = |word: &str| {
            let start = text.find(word).unwrap();
            (start..start + word.len(), Token::Keyword)
        };
        let words = ["let", "name = open", "path"];
        let mut code = words.map(token);
        with_breaks(&mut text, &mut code, &[4, 11, 16]);
        assert_eq!(text, "let \nname = \nopen(\npath)");
        let colored = code.map(|(range, _)| text[range].to_owned());
        assert_eq!(colored, ["let", "name = \nopen", "path"]);
    }
}
