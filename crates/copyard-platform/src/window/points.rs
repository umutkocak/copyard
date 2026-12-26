//! Leads from the points macOS counts in to physical pixels, and back.
//!
//! Every screen of a Mac has its own number of pixels per point, and nothing says where a pixel
//! lies among those of all screens. So this module decides it: a screen begins where its corner
//! would be if all of them were as sharp as the sharpest one, and from there it counts its own
//! pixels. There may be a gap between two screens then, but they never overlap, and every place
//! can be led back.

use crate::window::Frame;

/// The window server counts no further than 16,000 points in any direction. A window that has to
/// be far away from all screens is still far enough here.
const FARTHEST: f64 = 15_000.0;

/// What holds a window while there is no screen at all, as on a Mac that runs without one.
const NOWHERE: Display = Display { area: Area { x: 0.0, y: 0.0, width: 0.0, height: 0.0 }, scale: 1.0 };

/// A part of the desktop in points, counted from the top left of the main screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Area {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Area {
    /// AppKit counts from the bottom left of the main screen, and upwards. This leads from there
    /// to an area from the top left, and back.
    pub fn flipped(self, main_height: f64) -> Area {
        Area { y: main_height - self.y - self.height, ..self }
    }

    fn center(&self) -> (f64, f64) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    /// How far a point is from here. It is zero only inside: what lies on the right or on the
    /// lower edge is the first point of the screen behind it.
    fn distance(&self, (x, y): (f64, f64)) -> f64 {
        let (right, bottom) = (self.x + self.width, self.y + self.height);
        if x >= self.x && y >= self.y && x < right && y < bottom {
            return 0.0;
        }
        let beside = (self.x - x).max(x - right).max(0.0);
        let above = (self.y - y).max(y - bottom).max(0.0);
        beside.hypot(above).max(f64::MIN_POSITIVE)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    pub area: Area,
    /// Pixels per point.
    pub scale: f64,
}

/// All screens at one moment.
pub struct Desktop {
    displays: Vec<Display>,
    /// The scale of the sharpest screen.
    spread: f64,
}

impl Desktop {
    pub fn new(displays: Vec<Display>) -> Desktop {
        let spread = displays.iter().map(|display| display.scale).fold(1.0, f64::max);
        Desktop { displays, spread }
    }

    pub fn displays(&self) -> &[Display] {
        &self.displays
    }

    /// Which screen holds a point. Beside all of them it is the nearest.
    pub fn index_at(&self, point: (f64, f64)) -> Option<usize> {
        nearest(self.displays.iter().map(|display| display.area), point)
    }

    /// The pixel a point lies in.
    pub fn pixel(&self, point: (f64, f64)) -> (i32, i32) {
        let display = self.display(self.index_at(point));
        let origin = self.in_pixels(&display);
        let x = origin.x + (point.0 - display.area.x) * display.scale;
        let y = origin.y + (point.1 - display.area.y) * display.scale;
        (x.floor() as i32, y.floor() as i32)
    }

    /// An area that reaches over two screens has the scale of the one that holds its centre.
    pub fn to_pixels(&self, area: Area) -> Frame {
        let display = self.display(self.index_at(area.center()));
        let origin = self.in_pixels(&display);
        let round = |pixels: f64| pixels.round() as i32;
        Frame {
            x: round(origin.x + (area.x - display.area.x) * display.scale),
            y: round(origin.y + (area.y - display.area.y) * display.scale),
            // Apart from the place, so that a window keeps its size while it moves.
            width: round(area.width * display.scale),
            height: round(area.height * display.scale),
        }
    }

    pub fn to_points(&self, frame: Frame) -> Area {
        let [x, y, width, height] = [frame.x, frame.y, frame.width, frame.height].map(f64::from);
        let area = Area { x, y, width, height };
        let areas = self.displays.iter().map(|display| self.in_pixels(display));
        let display = self.display(nearest(areas, area.center()));
        let origin = self.in_pixels(&display);
        let near = |points: f64| points.clamp(-FARTHEST, FARTHEST);
        Area {
            x: near(display.area.x + (area.x - origin.x) / display.scale),
            y: near(display.area.y + (area.y - origin.y) / display.scale),
            width: area.width / display.scale,
            height: area.height / display.scale,
        }
    }

    fn display(&self, index: Option<usize>) -> Display {
        index.and_then(|index| self.displays.get(index)).copied().unwrap_or(NOWHERE)
    }

    /// Where a screen lies among the pixels.
    fn in_pixels(&self, display: &Display) -> Area {
        let Area { x, y, width, height } = display.area;
        Area {
            x: x * self.spread,
            y: y * self.spread,
            width: width * display.scale,
            height: height * display.scale,
        }
    }
}

fn nearest(areas: impl Iterator<Item = Area>, point: (f64, f64)) -> Option<usize> {
    let distances = areas.map(|area| area.distance(point)).enumerate();
    distances.min_by(|(_, one), (_, other)| one.total_cmp(other)).map(|(index, _)| index)
}

/// Width and height of the camera housing in pixels. `left` and `right` say how wide the menu bar
/// is beside it, and `height` how far it reaches down. All of them are zero without a housing.
pub fn notch(display: Display, left: f64, right: f64, height: f64) -> Option<(i32, i32)> {
    let width = display.area.width - left - right;
    let is_there = [left, right, width, height].into_iter().all(|length| length > 0.0);
    is_there.then(|| ((width * display.scale).round() as i32, (height * display.scale).round() as i32))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORMAL: Display = display(0.0, 0.0, 1920.0, 1080.0, 1.0);
    const RETINA: Display = display(0.0, 0.0, 1512.0, 982.0, 2.0);

    const fn display(x: f64, y: f64, width: f64, height: f64, scale: f64) -> Display {
        Display { area: Area { x, y, width, height }, scale }
    }

    /// The second screen to the right of the first, to the left, below and above, each time a
    /// little out of line as on most desks.
    fn arrangements(main: Display, other: Display) -> [Desktop; 4] {
        let (Area { width, height, .. }, size) = (main.area, other.area);
        [(width, 100.0), (-size.width, -40.0), (-200.0, height), (300.0, -size.height)]
            .map(|(x, y)| Desktop::new(vec![main, Display { area: Area { x, y, ..size }, ..other }]))
    }

    fn mixed() -> impl Iterator<Item = Desktop> {
        arrangements(NORMAL, RETINA).into_iter().chain(arrangements(RETINA, NORMAL))
    }

    fn overlap(one: Frame, other: Frame) -> bool {
        one.x < other.right() && other.x < one.right() && one.y < other.bottom() && other.y < one.bottom()
    }

    #[test]
    fn one_screen_is_only_scaled() {
        let area = Area { x: 100.0, y: 50.5, width: 300.0, height: 200.0 };
        let frame = Frame { x: 200, y: 101, width: 600, height: 400 };
        let desktop = Desktop::new(vec![RETINA]);
        assert_eq!(desktop.to_pixels(area), frame);
        assert_eq!(desktop.to_points(frame), area);
        assert_eq!(desktop.pixel((10.6, 981.9)), (21, 1963));

        let desktop = Desktop::new(vec![NORMAL]);
        let area = Area { x: 100.0, y: 50.0, width: 300.0, height: 200.0 };
        let frame = Frame { x: 100, y: 50, width: 300, height: 200 };
        assert_eq!((desktop.to_pixels(area), desktop.to_points(frame)), (frame, area));
    }

    #[test]
    fn screens_keep_their_size_and_never_overlap() {
        for desktop in mixed().chain(arrangements(RETINA, RETINA)).chain(arrangements(NORMAL, NORMAL)) {
            let frames = desktop.displays.iter().map(|display| (display, desktop.to_pixels(display.area)));
            let frames: Vec<_> = frames.collect();
            for (display, frame) in &frames {
                let pixels = |points: f64| (points * display.scale) as i32;
                let Area { width, height, .. } = display.area;
                assert_eq!((frame.width, frame.height), (pixels(width), pixels(height)));
            }
            assert_eq!((frames[0].1.x, frames[0].1.y), (0, 0), "the main screen");
            assert!(!overlap(frames[0].1, frames[1].1), "{frames:?}");
        }
    }

    #[test]
    fn a_screen_begins_where_the_sharpest_one_would() {
        let [right, left, below, above] = arrangements(NORMAL, RETINA);
        let frame = |desktop: &Desktop| desktop.to_pixels(desktop.displays[1].area);
        assert_eq!(frame(&right), Frame { x: 3840, y: 200, width: 3024, height: 1964 });
        assert_eq!(frame(&left), Frame { x: -3024, y: -80, width: 3024, height: 1964 });
        assert_eq!(frame(&below), Frame { x: -400, y: 2160, width: 3024, height: 1964 });
        assert_eq!(frame(&above), Frame { x: 600, y: -1964, width: 3024, height: 1964 });
    }

    #[test]
    fn a_window_above_or_left_of_the_main_screen_has_negative_places() {
        let [_, left, _, above] = arrangements(RETINA, NORMAL);
        let area = Area { x: -1000.0, y: 60.0, width: 400.0, height: 300.0 };
        assert_eq!(left.to_pixels(area), Frame { x: -2920, y: 20, width: 400, height: 300 });
        let area = Area { x: 310.0, y: -1000.0, width: 400.0, height: 300.0 };
        assert_eq!(above.to_pixels(area), Frame { x: 610, y: -2080, width: 400, height: 300 });
    }

    #[test]
    fn every_place_can_be_led_back() {
        for desktop in mixed() {
            for display in &desktop.displays {
                let screen = desktop.to_pixels(display.area);
                assert_eq!(desktop.to_points(screen), display.area);
                // From one corner to the other, and a little over every edge.
                for step in 0..=20 {
                    let frame = Frame {
                        x: screen.x - 90 + (screen.width - 220) * step / 20,
                        y: screen.y - 60 + (screen.height - 81) * step / 20,
                        width: 401,
                        height: 201,
                    };
                    assert_eq!(desktop.to_pixels(desktop.to_points(frame)), frame);
                }
            }
        }
    }

    #[test]
    fn a_frame_across_two_screens_belongs_to_the_one_with_its_centre() {
        let desktop = Desktop::new(vec![NORMAL, display(1920.0, 0.0, 1512.0, 982.0, 2.0)]);
        let area = |x: f64| Area { x, y: 100.0, width: 300.0, height: 200.0 };
        let on_normal = Frame { x: 1769, y: 100, width: 300, height: 200 };
        assert_eq!(desktop.to_pixels(area(1769.0)), on_normal);
        let on_retina = Frame { x: 3540, y: 200, width: 600, height: 400 };
        assert_eq!(desktop.to_pixels(area(1770.0)), on_retina);
        assert_eq!(desktop.to_points(on_normal), area(1769.0));
        assert_eq!(desktop.to_points(on_retina), area(1770.0));
    }

    #[test]
    fn what_lies_between_the_screens_belongs_to_the_nearest() {
        let desktop = Desktop::new(vec![NORMAL, display(1920.0, 0.0, 1512.0, 982.0, 2.0)]);
        // The pixels from 1920 to 3839 are on no screen.
        let frame = |x: i32| Frame { x, y: 0, width: 100, height: 100 };
        assert_eq!(desktop.to_points(frame(2000)), Area { x: 2000.0, y: 0.0, width: 100.0, height: 100.0 });
        assert_eq!(desktop.to_points(frame(3700)), Area { x: 1850.0, y: 0.0, width: 50.0, height: 50.0 });
        // The last point of one screen and the first one of the next.
        assert_eq!(desktop.pixel((1919.9, 0.0)), (1919, 0));
        assert_eq!(desktop.pixel((1920.0, 0.0)), (3840, 0));
    }

    #[test]
    fn a_window_can_be_put_away_no_further_than_the_system_counts() {
        for desktop in mixed() {
            let frame = Frame { x: -30_000, y: 40, width: 1200, height: 800 };
            let area = desktop.to_points(frame);
            assert!(area.x >= -15_000.0 && area.x + area.width < -5_000.0, "{area:?}");
            assert_eq!(desktop.to_points(Frame { x: i32::MAX, ..frame }).x, 15_000.0);
        }
    }

    #[test]
    fn areas_turn_over_and_back() {
        // A window in the upper left corner, below a menu bar of 24 points.
        let area = Area { x: 0.0, y: 24.0, width: 300.0, height: 200.0 };
        let in_appkit = Area { y: 1080.0 - 24.0 - 200.0, ..area };
        assert_eq!(area.flipped(1080.0), in_appkit);
        assert_eq!(in_appkit.flipped(1080.0), area);
        // A screen above the main one begins at its height there.
        let above = Area { x: 0.0, y: -900.0, width: 1440.0, height: 900.0 };
        assert_eq!(above.flipped(1080.0).y, 1080.0);
    }

    #[test]
    fn without_a_screen_a_point_is_a_pixel() {
        let desktop = Desktop::new(Vec::new());
        let frame = Frame { x: 5, y: -6, width: 70, height: 80 };
        assert_eq!(desktop.to_pixels(desktop.to_points(frame)), frame);
        assert_eq!((desktop.index_at((1.0, 2.0)), desktop.pixel((1.0, 2.0))), (None, (1, 2)));
    }

    #[test]
    fn the_camera_housing_is_what_the_menu_bar_leaves_free() {
        assert_eq!(notch(RETINA, 663.0, 664.0, 32.0), Some((370, 64)));
        assert_eq!(notch(RETINA, 0.0, 0.0, 0.0), None);
        assert_eq!(notch(NORMAL, 0.0, 0.0, 24.0), None);
    }
}
