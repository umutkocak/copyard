//! Where a card is on the screen, and how large. All numbers are pixels of the screen.

use copyard_platform::window::{Frame, Screen};

/// How much of the screen a new card may cover, seen in each direction.
const LARGEST_SHARE: f32 = 0.6;
/// Every new card lies this much lower and further right, in points.
const STEP: f32 = 28.;
/// After this many cards the first place is used again.
const STEPS: usize = 8;

/// One notch of the wheel.
const NOTCH: f32 = 1.1;
const ZOOMS: std::ops::RangeInclusive<f32> = 0.1..=8.;
/// The shorter side stays large enough to be found and grabbed, and the longer one small
/// enough for the graphics card.
const SMALLEST: f32 = 32.;
const LARGEST: f32 = 6_000.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    /// The top left corner.
    pub x: f32,
    pub y: f32,
    /// How large the card is without zoom.
    pub width: f32,
    pub height: f32,
    pub zoom: f32,
}

impl Place {
    /// Exactly where a picture was taken.
    pub fn over(frame: Frame) -> Place {
        let [x, y, width, height] = [frame.x, frame.y, frame.width, frame.height].map(|side| side as f32);
        Place { x, y, width, height, zoom: 1. }
    }

    /// In the middle of the screen, or a little next to it when there are other cards. What is
    /// too large for that becomes smaller.
    pub fn in_front(width: f32, height: f32, screen: &Screen, others: usize) -> Place {
        let area = screen.work_area;
        let fits = |side: f32, space: i32| space as f32 * LARGEST_SHARE / side.max(1.);
        let zoom = fits(width, area.width).min(fits(height, area.height)).min(1.);
        let aside = (others % STEPS) as f32 * STEP * screen.scale;
        let middle = |from: i32, space: i32, side: f32| {
            (from as f32 + (space as f32 - side * zoom) / 2. + aside).round()
        };
        Place {
            x: middle(area.x, area.width, width),
            y: middle(area.y, area.height, height),
            width,
            height,
            zoom,
        }
    }

    pub fn moved(self, x: f32, y: f32) -> Place {
        Place { x: self.x + x, y: self.y + y, ..self }
    }

    /// Larger or smaller by this many notches. What is at `around` stays there.
    pub fn zoomed(self, notches: f32, around: (i32, i32)) -> Place {
        let wanted = self.zoom * NOTCH.powf(notches);
        // The real size is easy to find again: the wheel never jumps over it.
        let passes = (self.zoom < 1. && wanted > 1.) || (self.zoom > 1. && wanted < 1.);
        self.with_zoom(if passes || (wanted - 1.).abs() < 0.02 { 1. } else { wanted }, around)
    }

    pub fn with_zoom(self, zoom: f32, around: (i32, i32)) -> Place {
        let (short, long) = (self.width.min(self.height), self.width.max(self.height));
        // A card that is smaller than that to begin with is never made larger here.
        let least = (SMALLEST / short).min(1.).max(*ZOOMS.start());
        let most = (LARGEST / long).min(*ZOOMS.end()).max(least);
        let zoom = zoom.clamp(least, most);
        let share = zoom / self.zoom;
        let stay = |around: i32, corner: f32| (around as f32 - (around as f32 - corner) * share).round();
        Place { x: stay(around.0, self.x), y: stay(around.1, self.y), zoom, ..self }
    }

    /// The window that shows it.
    pub fn frame(&self) -> Frame {
        let side = |side: f32| ((side * self.zoom).round() as i32).max(1);
        Frame {
            x: self.x.round() as i32,
            y: self.y.round() as i32,
            width: side(self.width),
            height: side(self.height),
        }
    }

    pub fn percent(&self) -> u32 {
        (self.zoom * 100.).round() as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Screen {
        let bounds = Frame { x: 1920, y: 0, width: 3840, height: 2160 };
        Screen {
            pointer: Some((2000, 100)),
            bounds,
            work_area: Frame { height: 2088, ..bounds },
            scale: 1.5,
            notch: None,
        }
    }

    #[test]
    fn a_screenshot_stays_where_it_was_taken() {
        let frame = Frame { x: -300, y: 40, width: 641, height: 333 };
        assert_eq!(Place::over(frame).frame(), frame);
        assert_eq!(Place::over(frame).percent(), 100);
    }

    #[test]
    fn a_card_comes_in_the_middle_and_fits() {
        let small = Place::in_front(400., 300., &screen(), 0);
        assert_eq!(small.frame(), Frame { x: 1920 + 1720, y: 894, width: 400, height: 300 });
        let large = Place::in_front(8000., 1000., &screen(), 0);
        assert_eq!((large.frame().width, large.percent()), (2304, 29));
        let third = Place::in_front(400., 300., &screen(), 2);
        assert_eq!((third.x - small.x, third.y - small.y), (84., 84.));
        assert_eq!(Place::in_front(400., 300., &screen(), STEPS), small);
    }

    #[test]
    fn the_point_below_the_pointer_stays() {
        let place = Place::over(Frame { x: 100, y: 100, width: 400, height: 200 });
        let larger = place.zoomed(3., (200, 150));
        let share = |place: Place| ((200. - place.x) / place.frame().width as f32 * 1_000.).round();
        assert!((share(place) - share(larger)).abs() <= 3., "{larger:?}");
        assert!(larger.frame().width > 520 && larger.x < 100.);
    }

    #[test]
    fn the_wheel_finds_the_real_size_again() {
        let place = Place::over(Frame { x: 0, y: 0, width: 400, height: 200 });
        let mut changed = place.with_zoom(0.73, (0, 0));
        for _ in 0..4 {
            changed = changed.zoomed(1., (0, 0));
        }
        assert_eq!(changed.frame(), place.frame());
        let mut changed = place.with_zoom(1.17, (10, 10));
        for _ in 0..2 {
            changed = changed.zoomed(-1., (10, 10));
        }
        assert_eq!(changed.percent(), 100);
    }

    #[test]
    fn a_card_never_gets_lost_or_too_large() {
        let place = Place::over(Frame { x: 0, y: 0, width: 3840, height: 2160 });
        assert_eq!(place.zoomed(-99., (0, 0)).percent(), 10);
        assert!(place.zoomed(99., (0, 0)).frame().width <= LARGEST as i32);
        let tiny = Place::over(Frame { x: 0, y: 0, width: 20, height: 12 });
        assert_eq!(tiny.zoomed(-99., (0, 0)).percent(), 100);
        assert_eq!(tiny.zoomed(99., (0, 0)).percent(), 800);
    }
}
