//! The marker. Like real ink it colours the paper and leaves the letters as they are: light
//! pictures get darker below it, dark ones lighter.

use std::sync::Arc;

use gpui::SvgRenderer;

use super::{
    drawing::Mark,
    flatten::lay,
    frozen::{Frozen, PIXEL, picture, pixels},
    geometry::Area,
    outline,
    stamp::{self, Stamp},
    style::INKS,
};

/// How strong the ink is, in hundredths.
const STRENGTH: i32 = 55;

/// The pixels below a marker with its ink on them. `below` holds what changes the picture
/// before the ink comes: what is blurred stays blurred, and ink on ink gets stronger.
pub fn inked(
    frozen: &Frozen,
    below: &[Stamp],
    mark: &Mark,
    selection: Area,
    scale: f32,
    renderer: &SvgRenderer,
) -> Option<Stamp> {
    let area = covered(mark, scale).cut(selection)?;
    let mut paper = frozen.part(area)?;
    below.iter().for_each(|patch| lay(&mut paper, area, &patch.image, patch.area));
    let shape: String = outline::outlines(mark, scale).iter().map(|outline| outline.svg("#000000")).collect();
    let shape = stamp::draw(&shape, area, renderer)?;
    let shape = pixels(&shape);
    let ink = INKS[mark.ink.min(INKS.len() - 1)].color();
    let ink = [ink.b, ink.g, ink.r].map(|part| (part * 255.) as i32);
    let darkens = is_light(&paper, shape);
    for (pixel, shape) in paper.as_chunks_mut::<PIXEL>().0.iter_mut().zip(shape.as_chunks::<PIXEL>().0) {
        for part in 0..3 {
            pixel[part] = soak(i32::from(pixel[part]), ink[part], darkens) as u8;
        }
        pixel[3] = shape[3];
    }
    Some(Stamp { area, image: picture(area.width, area.height, paper)? })
}

/// The pixels a marker reaches.
pub fn covered(mark: &Mark, scale: f32) -> Area {
    let (least, most) = mark.extent();
    let reach = mark.size.marker() * scale / 2. + 1.;
    let (left, top) = ((least.x - reach).floor() as i32, (least.y - reach).floor() as i32);
    let (right, bottom) = ((most.x + reach).ceil() as i32, (most.y + reach).ceil() as i32);
    Area::new(left, top, right - left, bottom - top)
}

/// One part of a colour below the ink.
fn soak(paper: i32, ink: i32, darkens: bool) -> i32 {
    if darkens {
        // Mixed with white first, because ink of a marker is thin.
        paper * (255 * (100 - STRENGTH) + ink * STRENGTH) / (255 * 100)
    } else {
        255 - (255 - paper) * (255 * 100 - ink * STRENGTH) / (255 * 100)
    }
}

/// Whether most of what is below the shape is light.
fn is_light(paper: &[u8], shape: &[u8]) -> bool {
    let (mut sum, mut count) = (0u64, 0u64);
    let pixels = paper.as_chunks::<PIXEL>().0.iter().zip(shape.as_chunks::<PIXEL>().0);
    for (pixel, _) in pixels.filter(|(_, shape)| shape[3] > 127) {
        sum += u64::from(pixel[0]) + 2 * u64::from(pixel[1]) + u64::from(pixel[2]);
        count += 4;
    }
    sum >= count * 110
}

/// The patches that lie below an area.
pub fn below(area: Area, patches: &[Stamp]) -> Vec<Stamp> {
    patches.iter().filter(|patch| patch.area.cut(area).is_some()).cloned().collect()
}

/// What tells two markers apart, so that the ink is only mixed when something changed.
#[derive(Clone, PartialEq)]
pub struct Key {
    mark: Arc<Mark>,
    selection: Area,
    below: Vec<gpui::ImageId>,
}

impl Key {
    pub fn new(mark: &Arc<Mark>, selection: Area, below: &[Stamp]) -> Key {
        Key { mark: mark.clone(), selection, below: below.iter().map(|patch| patch.image.id).collect() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_stay_readable_below_the_ink() {
        let (black, white, ink) = (10, 250, 163);
        assert!(soak(black, ink, true) <= black, "dark letters on light paper stay dark");
        assert!((150..230).contains(&soak(white, ink, true)), "the paper gets the colour");
        assert!(soak(white, ink, false) >= white, "light letters on dark paper stay light");
        assert!((50..150).contains(&soak(black, ink, false)));
    }
}
