//! Where the island is: its window at the top of the screen, and the shape in that window.

use copyard_platform::window::{Frame, Pane, Screen};

/// The island is one row high, or two while it offers folders.
pub const ROW: f32 = 38.;
pub const MIN_WIDTH: f32 = 104.;
pub const MAX_WIDTH: f32 = 420.;
/// The highest it gets.
pub const MAX_HEIGHT: f32 = 2. * ROW;

/// Room for the shadow around the largest island.
const MARGIN: f32 = 34.;
/// Between the top of the screen and the island.
const GAP: f32 = 8.;
/// Corners get no rounder than this, however high the island is.
const MAX_RADIUS: f32 = 22.;
/// What waits behind the edge of the screen while nothing is shown.
const TUCKED: (f32, f32) = (72., 18.);
/// How far the island reaches beyond a camera housing on either side.
const WING: f32 = 20.;

/// The place for the island on one screen, in logical pixels of its window. The window is
/// always as large as the island can get, so moving never resizes it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    /// The camera housing of a MacBook. The island grows out of it.
    notch: Option<(f32, f32)>,
}

/// The island at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    /// Of the lower corners. The upper ones are square where the island hangs from a notch.
    pub radius: f32,
    pub top_radius: f32,
}

impl Shape {
    pub fn right(&self) -> f32 {
        self.left + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.top + self.height
    }

    pub fn bounds(&self) -> gpui::Bounds<gpui::Pixels> {
        let at = gpui::point(gpui::px(self.left), gpui::px(self.top));
        gpui::Bounds::new(at, gpui::size(gpui::px(self.width), gpui::px(self.height)))
    }

    /// Where the island takes the pointer, in physical pixels of its window.
    pub fn pane(&self, scale: f32) -> Pane {
        Pane {
            x: self.left * scale,
            y: self.top * scale,
            width: self.width * scale,
            height: self.height * scale,
            radius: self.radius * scale,
        }
    }
}

impl Place {
    /// On a MacBook of 14 inches, for pictures.
    #[cfg(feature = "snapshots")]
    pub fn notched() -> Place {
        Place { notch: Some((185., 32.)) }
    }

    pub fn on(screen: &Screen) -> Place {
        let logical =
            |(width, height): (i32, i32)| (width as f32 / screen.scale, height as f32 / screen.scale);
        Place { notch: screen.notch.map(logical) }
    }

    pub fn window_size(&self) -> (f32, f32) {
        let width = self.width(MAX_WIDTH) + 2. * MARGIN;
        (width, self.rest_top() + self.head_room() + MAX_HEIGHT + MARGIN)
    }

    /// The window on the screen, in physical pixels.
    pub fn frame(&self, screen: &Screen) -> Frame {
        let (width, height) = self.window_size();
        let (width, height) = ((width * screen.scale).round() as i32, (height * screen.scale).round() as i32);
        // Below a task bar at the top. A menu bar on a Mac may be covered for a moment.
        let top = if cfg!(target_os = "macos") || self.notch.is_some() {
            screen.bounds.y
        } else {
            screen.work_area.y
        };
        Frame { x: screen.bounds.x + (screen.bounds.width - width) / 2, y: top, width, height }
    }

    /// What the notch covers at the top of the island.
    pub fn head_room(&self) -> f32 {
        self.notch.map_or(0., |(_, height)| height)
    }

    fn rest_top(&self) -> f32 {
        if self.notch.is_some() { 0. } else { GAP }
    }

    /// The width the island gets for content of this width.
    pub fn width(&self, content: f32) -> f32 {
        let least = self.notch.map_or(MIN_WIDTH, |(width, _)| width + 2. * WING);
        content.clamp(MIN_WIDTH, MAX_WIDTH).max(least)
    }

    /// The width it starts with and shrinks to.
    pub fn tucked_width(&self) -> f32 {
        self.notch.map_or(TUCKED.0, |(width, _)| width)
    }

    /// The shape for content of this size. `shown` goes from 0, behind the edge of the
    /// screen, to 1 at its place, and may go a little past it.
    pub fn shape(&self, shown: f32, width: f32, height: f32) -> Shape {
        let between = |from: f32, to: f32| from + (to - from) * shown;
        let (tucked_top, tucked_height) = match self.notch {
            Some((_, height)) => (0., height),
            None => (-TUCKED.1 - 2., TUCKED.1),
        };
        let height = between(tucked_height, height + self.head_room()).max(1.);
        let width = width.max(1.);
        let radius = (height / 2.).min(width / 2.).min(MAX_RADIUS);
        Shape {
            left: (self.window_size().0 - width) / 2.,
            top: between(tucked_top, self.rest_top()),
            width,
            height,
            radius: if self.notch.is_some() { radius.min(between(8., MAX_RADIUS)) } else { radius },
            top_radius: if self.notch.is_some() { 0. } else { radius },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(scale: f32, notch: Option<(i32, i32)>) -> Screen {
        let bounds = Frame { x: 2560, y: -200, width: 2560, height: 1440 };
        Screen { pointer: Some((2600, 0)), bounds, work_area: Frame { height: 1392, ..bounds }, scale, notch }
    }

    #[test]
    fn the_window_hangs_from_the_middle_of_the_top_edge() {
        for scale in [1., 1.25, 1.5, 2.] {
            let screen = screen(scale, None);
            let place = Place::on(&screen);
            let frame = place.frame(&screen);
            assert_eq!(frame.y, -200);
            let middle = frame.x as f32 + frame.width as f32 / 2.;
            assert!((middle - 3840.).abs() <= 0.5, "{middle}");
            assert_eq!(frame.width, ((420. + 68.) * scale).round() as i32);
        }
    }

    #[test]
    fn a_task_bar_at_the_top_stays_free() {
        let mut screen = screen(1., None);
        screen.work_area.y += 48;
        let top = if cfg!(target_os = "macos") { -200 } else { -152 };
        assert_eq!(Place::on(&screen).frame(&screen).y, top);
    }

    #[test]
    fn it_rests_eight_pixels_below_the_edge_and_hides_above_it() {
        let place = Place::default();
        let rest = place.shape(1., 300., ROW);
        assert_eq!((rest.top, rest.height, rest.radius, rest.top_radius), (8., 38., 19., 19.));
        assert_eq!(rest.left + rest.width / 2., place.window_size().0 / 2.);
        assert!(place.shape(0., place.tucked_width(), ROW).bottom() < 0.);
        let open = place.shape(1., 300., MAX_HEIGHT);
        assert_eq!((open.height, open.radius), (76., 22.));
    }

    #[test]
    fn the_largest_island_and_its_shadow_fit_the_window() {
        for notch in [None, Some((370, 64)), Some((900, 74))] {
            let place = Place::on(&screen(2., notch));
            let (width, height) = place.window_size();
            // A spring goes a little too far.
            let largest = place.shape(1.03, place.width(MAX_WIDTH) * 1.02, MAX_HEIGHT);
            assert!(largest.left > 20. && largest.right() < width - 20.);
            assert!(largest.bottom() < height - 20.);
        }
    }

    #[test]
    fn it_grows_out_of_the_notch() {
        // A MacBook Pro of 14 inches: 185 × 32 points in the middle of 1512 × 982.
        let bounds = Frame { x: 0, y: 0, width: 3024, height: 1964 };
        let screen =
            Screen { pointer: Some((0, 0)), bounds, work_area: bounds, scale: 2., notch: Some((370, 64)) };
        let place = Place::on(&screen);
        let hidden = place.shape(0., place.tucked_width(), ROW);
        assert_eq!((hidden.top, hidden.width, hidden.height), (0., 185., 32.));
        assert_eq!(hidden.top_radius, 0.);
        let frame = place.frame(&screen);
        let left_on_screen = frame.x as f32 / 2. + hidden.left;
        assert_eq!((frame.y, left_on_screen), (0, (1512. - 185.) / 2.));
        // Shown, it still covers the notch and has a whole row below it.
        let rest = place.shape(1., place.width(MIN_WIDTH), ROW);
        assert_eq!((rest.top, rest.height), (0., 32. + 38.));
        assert_eq!(rest.width, 185. + 40.);
        assert_eq!(place.head_room(), 32.);
        assert_eq!(rest.top_radius, 0.);
    }

    #[test]
    fn the_pointer_is_taken_in_physical_pixels() {
        let pane = Place::default().shape(1., 200., ROW).pane(1.5);
        assert_eq!((pane.y, pane.width, pane.height, pane.radius), (12., 300., 57., 28.5));
    }
}
