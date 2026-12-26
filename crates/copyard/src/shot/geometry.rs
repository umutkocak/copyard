//! Where things are on a frozen screen. All numbers are pixels of that screen, counted from
//! its top left corner.

use copyard_platform::window::Frame;
use gpui::{CursorStyle, Point, point};

/// A place on the screen. Whole numbers are the corners of pixels.
pub type Spot = Point<f32>;

/// A part of the screen in whole pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Area {
        Area { x, y, width, height }
    }

    /// Everything of a screen.
    pub fn whole(screen: Frame) -> Area {
        Area::new(0, 0, screen.width, screen.height)
    }

    /// The part of a window that is on this screen.
    pub fn of_window(window: Frame, screen: Frame) -> Option<Area> {
        Area::new(window.x - screen.x, window.y - screen.y, window.width, window.height)
            .cut(Area::whole(screen))
    }

    /// The pixels from the one under the first spot to the one under the second, both included.
    pub fn between(from: Spot, to: Spot, within: Area) -> Area {
        let (left, right) = ordered(from.x.floor() as i32, to.x.floor() as i32);
        let (top, bottom) = ordered(from.y.floor() as i32, to.y.floor() as i32);
        let left = left.clamp(within.x, within.right() - 1);
        let top = top.clamp(within.y, within.bottom() - 1);
        let right = right.clamp(within.x, within.right() - 1);
        let bottom = bottom.clamp(within.y, within.bottom() - 1);
        Area::new(left, top, right - left + 1, bottom - top + 1)
    }

    pub fn right(self) -> i32 {
        self.x + self.width
    }

    pub fn bottom(self) -> i32 {
        self.y + self.height
    }

    pub fn contains(self, spot: Spot) -> bool {
        spot.x >= self.x as f32
            && spot.y >= self.y as f32
            && spot.x < self.right() as f32
            && spot.y < self.bottom() as f32
    }

    /// The part that is inside another area.
    pub fn cut(self, within: Area) -> Option<Area> {
        let (x, y) = (self.x.max(within.x), self.y.max(within.y));
        let (right, bottom) = (self.right().min(within.right()), self.bottom().min(within.bottom()));
        (right > x && bottom > y).then(|| Area::new(x, y, right - x, bottom - y))
    }

    /// The same area with more room on every side.
    pub fn grown(self, by: i32) -> Area {
        Area::new(self.x - by, self.y - by, self.width + 2 * by, self.height + 2 * by)
    }

    /// Moves without changing the size and stops at the edges.
    pub fn moved(self, x: i32, y: i32, within: Area) -> Area {
        let x = (self.x + x).min(within.right() - self.width).max(within.x);
        let y = (self.y + y).min(within.bottom() - self.height).max(within.y);
        Area { x, y, ..self }
    }

    /// Drags a handle by this much. An edge that is dragged past the opposite one turns the
    /// area over; there is always one pixel left.
    pub fn resized(self, handle: Handle, x: i32, y: i32, within: Area) -> Area {
        let (left, right) = stretched(self.x, self.right(), handle.x, x, within.x, within.right());
        let (top, bottom) = stretched(self.y, self.bottom(), handle.y, y, within.y, within.bottom());
        Area::new(left, top, right - left, bottom - top)
    }
}

fn ordered(a: i32, b: i32) -> (i32, i32) {
    if a <= b { (a, b) } else { (b, a) }
}

/// Moves one end of a line. `side` says which: -1 is the start, 1 the end, 0 none.
fn stretched(start: i32, end: i32, side: i32, by: i32, least: i32, most: i32) -> (i32, i32) {
    let (fixed, moved) = match side {
        -1 => (end, start),
        1 => (start, end),
        _ => return (start, end),
    };
    let mut moved = (moved + by).clamp(least, most);
    if moved == fixed {
        moved = if (side > 0 || fixed == least) && fixed < most { fixed + 1 } else { fixed - 1 };
    }
    ordered(fixed, moved)
}

/// One of the eight dots on the edge of the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Handle {
    /// -1 is the left edge, 1 the right one, 0 neither.
    pub x: i32,
    pub y: i32,
}

impl Handle {
    /// Corners first: where they meet an edge, the corner wins.
    pub const ALL: [Handle; 8] = [
        Handle { x: -1, y: -1 },
        Handle { x: 1, y: -1 },
        Handle { x: -1, y: 1 },
        Handle { x: 1, y: 1 },
        Handle { x: 0, y: -1 },
        Handle { x: 0, y: 1 },
        Handle { x: -1, y: 0 },
        Handle { x: 1, y: 0 },
    ];

    /// The middle of its dot.
    pub fn spot(self, area: Area) -> Spot {
        let along =
            |start: i32, length: i32, side: i32| start as f32 + length as f32 * (side + 1) as f32 / 2.;
        point(along(area.x, area.width, self.x), along(area.y, area.height, self.y))
    }

    /// The handle under the pointer. The whole edge can be dragged, not only the dot. `reach`
    /// is how far away from the edge that still works.
    pub fn at(area: Area, spot: Spot, reach: f32) -> Option<Handle> {
        // In a small area most of the reach lies outside, so that its middle can be dragged.
        let inner = |length: i32| reach.min(length as f32 / 5.);
        let near = |value: f32, start: i32, length: i32| {
            let (start, end, inner) = (start as f32, (start + length) as f32, inner(length));
            if value < start - reach || value > end + reach {
                return None;
            }
            let side = if value < start + inner {
                -1
            } else if value > end - inner {
                1
            } else {
                0
            };
            Some(side)
        };
        let x = near(spot.x, area.x, area.width)?;
        let y = near(spot.y, area.y, area.height)?;
        (x != 0 || y != 0).then_some(Handle { x, y })
    }

    pub fn cursor(self) -> CursorStyle {
        match (self.x, self.y) {
            (0, _) => CursorStyle::ResizeUpDown,
            (_, 0) => CursorStyle::ResizeLeftRight,
            (x, y) if x == y => CursorStyle::ResizeUpLeftDownRight,
            _ => CursorStyle::ResizeUpRightDownLeft,
        }
    }
}

/// Where the bar is, seen from the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Below,
    Above,
    Beside,
    Inside,
}

/// Finds a place for the bar: below the selection, above it or beside it, and at its lower
/// edge when it leaves no room around it. The bar ends where the selection ends, because that
/// is where the pointer is after most drags.
pub fn place_bar(selection: Area, width: i32, height: i32, gap: i32, screen: Area) -> (Area, Side) {
    let within = screen.grown(-gap);
    let along = |x: i32| x.min(within.right() - width).max(within.x);
    let x = along(selection.right() - width);
    let y = (selection.bottom() - height).min(within.bottom() - height).max(within.y);
    let places = [
        (Side::Below, x, selection.bottom() + gap),
        (Side::Above, x, selection.y - gap - height),
        (Side::Beside, selection.right() + gap, y),
        (Side::Beside, selection.x - gap - width, y),
    ];
    let fits = |place: Area| place.cut(within) == Some(place);
    places
        .into_iter()
        .map(|(side, x, y)| (Area::new(x, y, width, height), side))
        .find(|(place, _)| fits(*place))
        .unwrap_or_else(|| {
            let center = along(selection.x + (selection.width - width) / 2);
            let y = (selection.bottom() - gap - height).min(within.bottom() - height).max(within.y);
            (Area::new(center, y, width, height), Side::Inside)
        })
}

/// Where a label for an area goes: above its left corner, below it or beside it, wherever it
/// is on the screen and free of the bar. Inside when there is no such place.
pub fn place_label(area: Area, width: i32, height: i32, gap: i32, screen: Area, bar: Option<Area>) -> Area {
    let within = screen.grown(-gap);
    let along_x = |x: i32| x.min(within.right() - width).max(within.x);
    let along_y = |y: i32| y.min(within.bottom() - height).max(within.y);
    let (x, y) = (along_x(area.x), along_y(area.y));
    let around = [
        (x, area.y - gap - height),
        (x, area.bottom() + gap),
        (area.x - gap - width, y),
        (area.right() + gap, y),
    ];
    // A tiny area has no room beside the bar, only behind it.
    let behind = bar.into_iter().flat_map(|bar| [(x, bar.bottom() + gap), (x, bar.y - gap - height)]);
    let is_free =
        |place: &Area| place.cut(within) == Some(*place) && bar.is_none_or(|bar| place.cut(bar).is_none());
    around
        .into_iter()
        .chain(behind)
        .map(|(x, y)| Area::new(x, y, width, height))
        .find(is_free)
        .unwrap_or_else(|| Area::new(along_x(area.x + gap), along_y(area.y + gap), width, height))
}

/// Where something beside the pointer goes: to its lower right, and on the other side where
/// the screen ends.
pub fn place_beside(spot: Spot, width: i32, height: i32, gap: i32, screen: Area) -> Area {
    let along = |at: f32, length: i32, end: i32| {
        let at = at.floor() as i32;
        if at + gap + length <= end { at + gap } else { at - gap - length }
    };
    let x = along(spot.x, width, screen.right()).max(screen.x);
    let y = along(spot.y, height, screen.bottom()).max(screen.y);
    Area::new(x, y, width, height)
}

/// The end of a line that is held to steps of 45 degrees.
pub fn straightened(from: Spot, to: Spot) -> Spot {
    let (x, y) = (to.x - from.x, to.y - from.y);
    let length = x.hypot(y);
    let step = std::f32::consts::FRAC_PI_4;
    let angle = (y.atan2(x) / step).round() * step;
    // The end stays below the pointer instead of running ahead of it.
    let length = length * (y.atan2(x) - angle).cos();
    point(from.x + length * angle.cos(), from.y + length * angle.sin())
}

/// The corner opposite of `from` for a shape as wide as high.
pub fn squared(from: Spot, to: Spot) -> Spot {
    let (x, y) = (to.x - from.x, to.y - from.y);
    let side = x.abs().max(y.abs());
    point(from.x + side.copysign(x), from.y + side.copysign(y))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area { x: 0, y: 0, width: 2560, height: 1440 };

    fn spot(x: f32, y: f32) -> Spot {
        point(x, y)
    }

    fn frame(x: i32, y: i32, width: i32, height: i32) -> Frame {
        Frame { x, y, width, height }
    }

    #[test]
    fn a_drag_takes_the_pixels_at_both_ends() {
        assert_eq!(Area::between(spot(10., 20.), spot(12., 20.), SCREEN), Area::new(10, 20, 3, 1));
        assert_eq!(
            Area::between(spot(12., 40.), spot(10., 20.), SCREEN),
            Area::new(10, 20, 3, 21),
            "the direction does not matter"
        );
        assert_eq!(
            Area::between(spot(0., 0.), spot(2559., 1439.), SCREEN),
            SCREEN,
            "the last pixel can be reached"
        );
        assert_eq!(
            Area::between(spot(2500., 1400.), spot(4000., -300.), SCREEN),
            Area::new(2500, 0, 60, 1401),
            "the pointer may leave the screen"
        );
    }

    #[test]
    fn windows_are_seen_from_their_own_screen() {
        let left = frame(-3840, -400, 3840, 2160);
        let main = frame(0, 0, 2560, 1440);
        let window = frame(-200, 100, 500, 300);
        assert_eq!(Area::of_window(window, left), Some(Area::new(3640, 500, 200, 300)));
        assert_eq!(Area::of_window(window, main), Some(Area::new(0, 100, 300, 300)));
        let above = frame(0, -1080, 1920, 1080);
        assert_eq!(Area::of_window(window, above), None);
        assert_eq!(
            Area::of_window(frame(-8, -8, 2576, 1456), main),
            Some(SCREEN),
            "a window that is wider than the screen ends with it"
        );
    }

    #[test]
    fn moving_stops_at_the_edges_and_keeps_the_size() {
        let area = Area::new(100, 100, 400, 300);
        assert_eq!(area.moved(10, -10, SCREEN), Area::new(110, 90, 400, 300));
        assert_eq!(area.moved(-500, 0, SCREEN), Area::new(0, 100, 400, 300));
        assert_eq!(area.moved(9000, 9000, SCREEN), Area::new(2160, 1140, 400, 300));
        assert_eq!(SCREEN.moved(5, 5, SCREEN), SCREEN);
    }

    #[test]
    fn resizing_moves_one_corner_or_edge() {
        let area = Area::new(100, 100, 400, 300);
        let (corner, edge) = (Handle { x: -1, y: -1 }, Handle { x: 1, y: 0 });
        assert_eq!(area.resized(corner, 10, 20, SCREEN), Area::new(110, 120, 390, 280));
        assert_eq!(area.resized(edge, 10, 999, SCREEN), Area::new(100, 100, 410, 300));
        assert_eq!(area.resized(edge, 9999, 0, SCREEN), Area::new(100, 100, 2460, 300));
        assert_eq!(area.resized(corner, -9999, -9999, SCREEN), Area::new(0, 0, 500, 400));
    }

    #[test]
    fn an_edge_can_pass_the_other_one() {
        let area = Area::new(100, 100, 50, 50);
        let right = Handle { x: 1, y: 0 };
        assert_eq!(area.resized(right, -80, 0, SCREEN), Area::new(70, 100, 30, 50));
        assert_eq!(area.resized(right, -50, 0, SCREEN).width, 1, "never empty");
        let at_edge = Area::new(0, 0, 50, 50);
        assert_eq!(at_edge.resized(right, -50, 0, SCREEN), Area::new(0, 0, 1, 50));
        let far = Area::new(2550, 0, 10, 10);
        assert_eq!(far.resized(Handle { x: -1, y: 0 }, 10, 0, SCREEN), Area::new(2559, 0, 1, 10));
    }

    #[test]
    fn handles_are_found_near_the_edge() {
        let area = Area::new(100, 100, 400, 300);
        let at = |x: f32, y: f32| Handle::at(area, spot(x, y), 8.);
        assert_eq!(at(96., 95.), Some(Handle { x: -1, y: -1 }));
        assert_eq!(at(503., 250.), Some(Handle { x: 1, y: 0 }));
        assert_eq!(at(300., 402.), Some(Handle { x: 0, y: 1 }));
        assert_eq!(at(300., 250.), None, "the middle moves the area");
        assert_eq!(at(300., 420.), None);
        let tiny = Area::new(10, 10, 6, 6);
        assert_eq!(Handle::at(tiny, spot(13., 13.), 8.), None, "even a tiny area can be moved");
        for handle in Handle::ALL {
            assert_eq!(Handle::at(area, handle.spot(area), 8.), Some(handle));
        }
    }

    #[test]
    fn the_bar_finds_room() {
        let place = |area| place_bar(area, 800, 100, 16, SCREEN);
        let (bar, side) = place(Area::new(600, 300, 900, 500));
        assert_eq!((bar, side), (Area::new(700, 816, 800, 100), Side::Below));
        let (bar, side) = place(Area::new(600, 900, 900, 500));
        assert_eq!((bar, side), (Area::new(700, 784, 800, 100), Side::Above));
        let (bar, side) = place(Area::new(0, 0, 600, 1440));
        assert_eq!((bar, side), (Area::new(616, 1324, 800, 100), Side::Beside));
        let (bar, side) = place(Area::new(1960, 0, 600, 1440));
        assert_eq!((bar, side), (Area::new(1144, 1324, 800, 100), Side::Beside));
        let (bar, side) = place(SCREEN);
        assert_eq!((bar, side), (Area::new(880, 1324, 800, 100), Side::Inside));
    }

    /// Whatever is chosen, the bar can be used: it is on the screen and next to the selection
    /// unless there is no room at all.
    #[test]
    fn the_bar_is_always_on_the_screen() {
        for screen in [SCREEN, Area::new(0, 0, 1080, 1920), Area::new(0, 0, 3840, 2160)] {
            for x in (0..screen.width).step_by(97) {
                for y in (0..screen.height).step_by(89) {
                    for (width, height) in [(1, 1), (300, 40), (900, 700), (screen.width, screen.height)] {
                        let Some(area) = Area::new(x, y, width, height).cut(screen) else { continue };
                        let (bar, side) = place_bar(area, 840, 132, 18, screen);
                        assert_eq!(bar.cut(screen), Some(bar), "{area:?}");
                        assert_eq!(
                            bar.cut(area).is_some(),
                            side == Side::Inside,
                            "{area:?} {bar:?} {side:?}"
                        );
                        let label = place_label(area, 120, 36, 9, screen, Some(bar));
                        assert_eq!(label.cut(screen), Some(label), "{area:?}");
                        assert!(side == Side::Inside || label.cut(bar).is_none(), "{area:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn labels_stay_on_the_screen() {
        assert_eq!(
            place_label(Area::new(500, 500, 100, 100), 120, 36, 9, SCREEN, None),
            Area::new(500, 455, 120, 36)
        );
        assert_eq!(place_label(SCREEN, 120, 36, 9, SCREEN, None), Area::new(9, 9, 120, 36));
        let beside = |x, y| place_beside(spot(x, y), 200, 260, 24, SCREEN);
        assert_eq!(beside(100., 100.), Area::new(124, 124, 200, 260));
        assert_eq!(beside(2559., 1439.), Area::new(2335, 1155, 200, 260));
    }

    #[test]
    fn shift_holds_lines_and_shapes() {
        let from = spot(100., 100.);
        let end = straightened(from, spot(200., 110.));
        assert!((end.y - 100.).abs() < 0.01 && end.x > 199. && end.x <= 201., "{end:?}");
        let end = straightened(from, spot(190., 210.));
        assert!((end.x - end.y).abs() < 0.01, "{end:?}");
        assert_eq!(squared(from, spot(150., 80.)), spot(150., 50.));
        assert_eq!(squared(from, spot(90., 80.)), spot(80., 80.));
    }
}
