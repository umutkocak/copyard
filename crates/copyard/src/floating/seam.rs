//! The seam that sews a card to the screen: amber stitches along its edge. It runs around
//! once when the card comes, and is there again while the pointer is on the card.

use std::time::{Duration, Instant};

use gpui::{Bounds, Hsla, IntoElement, Pixels, Styled, black, canvas, fill, point, px, size};

/// All lengths in points.
const INSET: f32 = 5.;
const STITCH: f32 = 7.;
const THICK: f32 = 2.;
/// From one stitch to the next.
const STEP: f32 = 12.;
/// Cards with a shorter side have no room for a seam.
const LEAST_SIDE: f32 = 46.;

/// How long the stitches need to run around, and how long the seam stays after that.
const RUN: Duration = Duration::from_millis(380);
const STAYS: Duration = Duration::from_millis(520);
const APPEAR: Duration = Duration::from_millis(110);
const FADE: Duration = Duration::from_millis(260);

/// How bright the seam is, and how it got there.
#[derive(Clone, Copy, Debug)]
pub struct Seam {
    /// When the stitches began to run.
    start: Instant,
    change: Instant,
    from: f32,
    to: f32,
}

impl Seam {
    pub fn new(now: Instant) -> Seam {
        Seam { start: now, change: now + RUN + STAYS, from: 1., to: 0. }
    }

    pub fn set_lit(&mut self, lit: bool, now: Instant) {
        let to = f32::from(u8::from(lit));
        if self.to != to {
            *self = Seam { from: self.light(now), to, change: now, ..*self };
        }
    }

    fn light(&self, now: Instant) -> f32 {
        let time = if self.to > self.from { APPEAR } else { FADE };
        let part = now.saturating_duration_since(self.change).as_secs_f32() / time.as_secs_f32();
        self.from + (self.to - self.from) * part.min(1.)
    }

    /// How far the stitches are, and how bright they are.
    pub fn pose(&self, now: Instant, calm: bool) -> (f32, f32) {
        if calm {
            return (1., self.to);
        }
        let run = now.saturating_duration_since(self.start).as_secs_f32() / RUN.as_secs_f32();
        (1. - (1. - run.min(1.)).powi(2), self.light(now))
    }

    pub fn moves(&self, now: Instant) -> bool {
        now < self.start + RUN || self.light(now) != self.to
    }
}

/// Where every stitch lies, in the order they are sewn, from the top left corner clockwise.
fn stitches(width: f32, height: f32) -> Vec<(f32, f32, f32, f32)> {
    let (across, down) = (width - 2. * INSET, height - 2. * INSET);
    if width.min(height) < LEAST_SIDE {
        return Vec::new();
    }
    // The corners stay free, and what is left over is shared by both ends of a side.
    let along = |side: f32| {
        let count = ((side - STEP) / STEP).floor().max(1.);
        let first = (side - (count * STEP - (STEP - STITCH))) / 2.;
        (0..count as usize).map(move |index| INSET + first + index as f32 * STEP)
    };
    let (right, bottom) = (width - INSET - THICK, height - INSET - THICK);
    let top = along(across).map(|x| (x, INSET, STITCH, THICK));
    let right = along(down).map(|y| (right, y, THICK, STITCH));
    let below = along(across).rev().map(|x| (x, bottom, STITCH, THICK));
    let left = along(down).rev().map(|y| (INSET, y, THICK, STITCH));
    top.chain(right).chain(below).chain(left).collect()
}

/// Draws the first `run` of the stitches over a card.
pub fn seam((run, light): (f32, f32), thread: Hsla) -> impl IntoElement + Styled {
    canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window, _| {
            if light <= 0. {
                return;
            }
            let stitches = stitches(bounds.size.width.into(), bounds.size.height.into());
            let sewn = (stitches.len() as f32 * run).round() as usize;
            for (x, y, width, height) in stitches.into_iter().take(sewn) {
                let piece = |grow: f32| {
                    Bounds::new(
                        bounds.origin + point(px(x - grow), px(y - grow)),
                        size(px(width + 2. * grow), px(height + 2. * grow)),
                    )
                };
                // The thread has to be seen on every picture.
                let shade = fill(piece(0.75), black().opacity(0.34 * light)).corner_radii(px(1.75));
                window.paint_quad(shade);
                window.paint_quad(fill(piece(0.), thread.opacity(light)).corner_radii(px(1.)));
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stitches_stay_inside_and_apart() {
        for (width, height) in [(LEAST_SIDE, LEAST_SIDE), (100., 61.), (641.3, 333.3), (1200., 48.)] {
            let stitches = stitches(width, height);
            assert!(stitches.len() >= 8, "{width} x {height}");
            for (index, (x, y, w, h)) in stitches.iter().enumerate() {
                assert!(*x >= INSET - 0.01 && x + w <= width - INSET + 0.01, "{x} in {width}");
                assert!(*y >= INSET - 0.01 && y + h <= height - INSET + 0.01, "{y} in {height}");
                for (x2, y2, w2, h2) in &stitches[index + 1..] {
                    let touches = x < &(x2 + w2) && x2 < &(x + w) && y < &(y2 + h2) && y2 < &(y + h);
                    assert!(!touches, "{width} x {height}: {x},{y} and {x2},{y2}");
                }
            }
        }
        assert!(stitches(300., 20.).is_empty());
    }

    #[test]
    fn the_seam_runs_stays_and_fades() {
        let start = Instant::now();
        let after = |milliseconds: u64| start + Duration::from_millis(milliseconds);
        let mut seam = Seam::new(start);
        assert_eq!(seam.pose(start, false), (0., 1.));
        assert!(seam.pose(after(200), false).0 > 0.5 && seam.moves(after(200)));
        assert_eq!(seam.pose(after(800), false), (1., 1.));
        assert_eq!(seam.pose(after(2_000), false), (1., 0.));
        assert!(!seam.moves(after(2_000)));
        seam.set_lit(true, after(2_000));
        assert!(seam.moves(after(2_050)));
        assert_eq!(seam.pose(after(2_200), false), (1., 1.));
        seam.set_lit(false, after(2_200));
        assert_eq!(seam.pose(after(2_200), true), (1., 0.), "without movement it is gone at once");
    }
}
