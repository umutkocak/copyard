//! Text and numbers. They are pictures, made once by the same code for the screen and for the
//! final picture, so not even an edge pixel differs.

use std::{fmt::Write, sync::Arc};

use gpui::{RenderImage, SvgRenderer, SvgSize, SvgTextFont, size};

use super::{
    drawing::Mark,
    geometry::{Area, Spot},
    style::{INKS, Tool},
};

/// The first one the system has.
const FAMILY: &str = "Segoe UI, Helvetica Neue, Inter, Noto Sans, DejaVu Sans, sans-serif";
const WEIGHT: &str = "600";
/// The height of a line and the place of the letters in it, as a part of the text size.
const LINE: f32 = 1.3;
const BASELINE: f32 = 1.02;
/// What a tab looks like.
const TAB: &str = "    ";
/// The graphics card takes no picture that is wider or higher.
const LARGEST: i32 = 16_384;

/// A picture and the pixels of the screen it covers.
#[derive(Clone)]
pub struct Stamp {
    pub area: Area,
    pub image: Arc<RenderImage>,
}

/// The height of a line of text in pixels.
pub fn line_height(mark: &Mark, scale: f32) -> f32 {
    mark.size.text() * scale * LINE
}

/// How wide a piece of text is in pixels.
pub fn text_width(text: &str, mark: &Mark, scale: f32, renderer: &SvgRenderer) -> f32 {
    if text.is_empty() {
        return 0.;
    }
    let font =
        SvgTextFont { family: FAMILY, size: mark.size.text() * scale, weight: WEIGHT, style: "normal" };
    renderer.measure_text_width(&text.replace('\t', TAB), &font).unwrap_or_default()
}

/// The pixels a mark covers, with the fine edge around it.
pub fn area(mark: &Mark, scale: f32, renderer: &SvgRenderer) -> Area {
    let start = mark.start();
    match mark.tool {
        Tool::Number => {
            let radius = mark.size.dot() * scale / 2. + ring(mark, scale);
            covering(start.x - radius, start.y - radius, start.x + radius, start.y + radius)
        }
        _ => {
            let lines = mark.text.split('\n');
            let width = lines.map(|line| text_width(line, mark, scale, renderer)).fold(0., f32::max);
            let height = mark.text.split('\n').count() as f32 * line_height(mark, scale);
            // Slanted letters reach out of their own width a little.
            let edge = halo(mark, scale) + mark.size.text() * scale * 0.12;
            covering(start.x - edge, start.y - edge, start.x + width + edge, start.y + height + edge)
        }
    }
}

/// Whole pixels, so that the picture is never drawn between them.
fn covering(left: f32, top: f32, right: f32, bottom: f32) -> Area {
    let (left, top) = (left.floor() as i32, top.floor() as i32);
    Area::new(left, top, right.ceil() as i32 - left, bottom.ceil() as i32 - top)
}

/// How far the light edge reaches around letters.
fn halo(mark: &Mark, scale: f32) -> f32 {
    (mark.size.text() * 0.07).max(1.5) * scale
}

fn ring(mark: &Mark, scale: f32) -> f32 {
    (mark.size.dot() * 0.06).max(1.5) * scale
}

/// A mark as a piece of an SVG file that uses the pixels of the screen.
pub fn svg(mark: &Mark, number: usize, scale: f32) -> String {
    let ink = INKS[mark.ink.min(INKS.len() - 1)];
    if mark.tool == Tool::Number {
        return dot(mark.start(), number, mark, scale);
    }
    let size = mark.size.text() * scale;
    let mut svg = format!(
        concat!(
            r#"<g font-family="{}" font-size="{}" font-weight="{}" fill="{}" stroke="{}" "#,
            r#"stroke-width="{}" stroke-linejoin="round" paint-order="stroke">"#
        ),
        FAMILY,
        size,
        WEIGHT,
        ink.css(),
        ink.halo(),
        halo(mark, scale) * 2.
    );
    let start = mark.start();
    for (index, line) in mark.text.split('\n').enumerate() {
        let baseline = start.y + index as f32 * size * LINE + size * BASELINE;
        let written = write!(svg, r#"<text xml:space="preserve" x="{}" y="{baseline}">"#, start.x);
        debug_assert!(written.is_ok(), "text can always be written to");
        push_escaped(&mut svg, line);
        svg.push_str("</text>");
    }
    svg.push_str("</g>");
    svg
}

fn dot(center: Spot, number: usize, mark: &Mark, scale: f32) -> String {
    let ink = INKS[mark.ink.min(INKS.len() - 1)];
    let radius = mark.size.dot() * scale / 2.;
    let ring = ring(mark, scale);
    let digits = number.to_string();
    // Two digits need a smaller type to fit.
    let size = radius * [1.2, 1.05, 0.8][digits.len().clamp(1, 3) - 1];
    // Digits are 0.7 of the type size high.
    let baseline = center.y + size * 0.35;
    format!(
        concat!(
            r#"<circle cx="{}" cy="{}" r="{}" fill="{}"/>"#,
            r#"<circle cx="{}" cy="{}" r="{}" fill="{}"/>"#,
            r#"<text x="{}" y="{}" text-anchor="middle" font-family="{}" font-size="{}" "#,
            r#"font-weight="700" fill="{}">{}</text>"#
        ),
        center.x,
        center.y,
        radius + ring,
        ink.halo(),
        center.x,
        center.y,
        radius,
        ink.css(),
        center.x,
        baseline,
        FAMILY,
        size,
        ink.contrary(),
        digits
    )
}

/// Letters with a meaning in SVG files are written in another way, and those that are not
/// allowed at all are left out.
fn push_escaped(svg: &mut String, text: &str) {
    for letter in text.chars() {
        match letter {
            '&' => svg.push_str("&amp;"),
            '<' => svg.push_str("&lt;"),
            '>' => svg.push_str("&gt;"),
            '\t' => svg.push_str(TAB),
            letter if letter.is_control() || matches!(letter, '\u{fffe}' | '\u{ffff}') => {}
            letter => svg.push(letter),
        }
    }
}

/// Draws pieces of an SVG file that use the pixels of the screen into a picture of an area.
pub fn draw(pieces: &str, area: Area, renderer: &SvgRenderer) -> Option<Arc<RenderImage>> {
    let Area { x, y, width, height } = area;
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="{x} {y} {width} {height}">{pieces}</svg>"#
    );
    let parsed = renderer.parse_svg(svg.as_bytes()).ok()?;
    let exact = SvgSize::ExactSize(size(width.into(), height.into()));
    renderer.render_parsed(&parsed, exact).ok()
}

/// A mark as a picture for the screen.
pub fn stamp(mark: &Mark, number: usize, scale: f32, renderer: &SvgRenderer) -> Option<Stamp> {
    let whole = area(mark, scale, renderer);
    let area = Area { width: whole.width.min(LARGEST), height: whole.height.min(LARGEST), ..whole };
    let image = draw(&svg(mark, number, scale), area, renderer)?;
    Some(Stamp { area, image })
}
