//! The entry "Screenshot" among the apps clips come from, with an icon of its own.

use copyard_core::SourceApp;
use gpui::{SvgRenderer, SvgSize, size};
use image::{ImageFormat, RgbaImage};

use super::frozen::pixels;
use crate::model::worker::Worker;

const KEY: &str = "copyard.screenshot";
/// How large the icon is kept, in pixels.
const SIDE: i32 = 128;

/// A denim tile with a stitched seam and the corners of a selection on it.
const ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64">
<defs><linearGradient id="denim" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#4A83F2"/><stop offset="1" stop-color="#2450B8"/></linearGradient></defs>
<rect x="3" y="3" width="58" height="58" rx="15" fill="url(#denim)"/>
<rect x="8" y="8" width="48" height="48" rx="10.5" fill="none" stroke="#FFC04D" stroke-width="2" stroke-dasharray="4.4 3" stroke-linecap="round"/>
<path d="M19 27v-5a3 3 0 0 1 3-3h5M37 19h5a3 3 0 0 1 3 3v5M45 37v5a3 3 0 0 1-3 3h-5M27 45h-5a3 3 0 0 1-3-3v-5" fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round"/>
<circle cx="32" cy="32" r="5" fill="#fff"/></svg>"##;

pub fn source() -> SourceApp {
    SourceApp { key: KEY.into(), name: "Screenshot".into() }
}

/// Makes sure that the history knows the icon.
pub async fn keep(worker: &Worker, renderer: &SvgRenderer) {
    if matches!(worker.run(|store| store.has_app_icon(KEY)).await, Ok(Ok(true))) {
        return;
    }
    let Some(png) = icon(renderer) else { return log::error!("the icon for screenshots could not be drawn") };
    let kept = worker.run(move |store| store.set_app_icon(&source(), &png)).await;
    if !matches!(kept, Ok(Ok(_))) {
        log::warn!("the icon for screenshots could not be kept");
    }
}

pub fn icon(renderer: &SvgRenderer) -> Option<Vec<u8>> {
    let parsed = renderer.parse_svg(ICON.as_bytes()).ok()?;
    let drawn = renderer.render_parsed(&parsed, SvgSize::ExactSize(size(SIDE.into(), SIDE.into()))).ok()?;
    let mut pixels = pixels(&drawn).to_vec();
    pixels.as_chunks_mut::<4>().0.iter_mut().for_each(|pixel| pixel.swap(0, 2));
    let image = RgbaImage::from_raw(SIDE as u32, SIDE as u32, pixels)?;
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, ImageFormat::Png).ok()?;
    Some(png.into_inner())
}
