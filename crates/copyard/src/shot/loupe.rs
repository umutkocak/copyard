//! The magnifier: the pixels around the pointer, large enough to count them.

use std::sync::Arc;

use gpui::RenderImage;

use super::{
    frozen::{Frozen, PIXEL, picture},
    geometry::Spot,
};

/// How many pixels are shown side by side. Odd, so there is one in the middle.
pub const CELLS: i32 = 17;
/// How large one of them is drawn, in points.
const CELL: f32 = 7.;

/// How wide the square of an enlarged pixel is on the screen.
pub fn cell(scale: f32) -> i32 {
    (CELL * scale).round() as i32
}

/// Draws the pixels around a spot enlarged and without softening them.
pub fn enlarged(frozen: &Frozen, spot: Spot, scale: f32) -> Option<Arc<RenderImage>> {
    let cell = cell(scale);
    let side = CELLS * cell;
    let (left, top) = (spot.x.floor() as i32 - CELLS / 2, spot.y.floor() as i32 - CELLS / 2);
    let mut pixels = Vec::with_capacity((side * side) as usize * PIXEL);
    for row in 0..CELLS {
        let start = pixels.len();
        for column in 0..CELLS {
            let [red, green, blue] = frozen.color(left + column, top + row);
            (0..cell).for_each(|_| pixels.extend_from_slice(&[blue, green, red, 255]));
        }
        let line = start..pixels.len();
        (1..cell).for_each(|_| pixels.extend_from_within(line.clone()));
    }
    picture(side, side, pixels)
}

#[cfg(test)]
mod tests {
    use gpui::point;

    use super::*;
    use crate::shot::frozen::{self, tests::numbered};

    #[test]
    fn the_middle_is_the_pixel_under_the_pointer() {
        let frozen = numbered(100, 100);
        let image = enlarged(&frozen, point(40.7, 60.2), 1.5).unwrap();
        let (cell, side) = (cell(1.5), CELLS * cell(1.5));
        let color = |column: i32, row: i32| {
            let at = ((row * cell + cell / 2) * side + column * cell + cell / 2) as usize * PIXEL;
            frozen::pixels(&image)[at..at + 2].to_vec()
        };
        assert_eq!(color(CELLS / 2, CELLS / 2), [40, 60]);
        assert_eq!(color(0, 0), [40 - 8, 60 - 8]);
        assert_eq!(color(CELLS - 1, CELLS / 2), [48, 60]);
        assert!(enlarged(&frozen, point(0., 99.), 1.).is_some(), "corners work as well");
    }
}
