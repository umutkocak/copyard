//! The frosted glass of the bar. The system cannot blur what is behind a part of our own
//! window, but the picture there stands still, so blurring it once is enough.

use super::{
    blur::Averages,
    frozen::{Frozen, picture},
    geometry::Area,
    stamp::Stamp,
};

/// How far the blur reaches around the pane, in points.
const REACH: f32 = 60.;
/// How large the squares are that become one colour, in points.
const BLOCK: f32 = 9.;
const ROUNDS: usize = 9;
/// Glass looks dull without stronger colours behind it, in hundredths.
const VIVID: i32 = 140;

/// What shines through a pane at this place. Behind dark glass it is darker and behind light
/// glass lighter than it is, so that what is written on the pane stays readable.
pub fn behind(frozen: &Frozen, pane: Area, scale: f32, dark: bool) -> Option<Stamp> {
    let pane = pane.cut(frozen.area())?;
    let around = pane.grown((REACH * scale) as i32).cut(frozen.area())?;
    let mut colors = Averages::of(frozen, around, ((BLOCK * scale) as i32).max(4));
    for _ in 0..ROUNDS {
        colors.mix();
    }
    let (tint, strength) = if dark { ([0x1A, 0x0E, 0x0A], 45) } else { ([0xFF; 3], 40) };
    colors.change(|color| {
        let gray = color.iter().sum::<i32>() / 3;
        let vivid = color.map(|part| gray + (part - gray) * VIVID / 100);
        [0, 1, 2].map(|part| (vivid[part] * (100 - strength) + tint[part] * strength) / 100)
    });
    let image = picture(pane.width, pane.height, colors.enlarge(pane))?;
    Some(Stamp { area: pane, image })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shot::frozen::{PIXEL, pixels, tests::numbered};

    #[test]
    fn glass_covers_the_pane() {
        let frozen = numbered(400, 300);
        let glass = behind(&frozen, Area::new(300, 200, 90, 40), 1.5, true).unwrap();
        assert_eq!(glass.area, Area::new(300, 200, 90, 40));
        assert_eq!(pixels(&glass.image).len(), 90 * 40 * PIXEL);
        let cut = behind(&frozen, Area::new(380, 290, 90, 40), 1.5, true).unwrap();
        assert_eq!(cut.area, Area::new(380, 290, 20, 10), "nothing is outside of the screen");
    }

    #[test]
    fn dark_glass_is_darker_and_light_glass_lighter() {
        let frozen = Frozen::new(100, 100, vec![128; 100 * 100 * PIXEL]).unwrap();
        let first = |dark| pixels(&behind(&frozen, Area::new(20, 20, 50, 20), 1., dark).unwrap().image)[0];
        assert!(first(true) < 100 && first(false) > 160);
    }
}
