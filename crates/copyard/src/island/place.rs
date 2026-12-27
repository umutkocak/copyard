//! Where the island is: its window at the top of the screen, the shape in that window, and the
//! places of what the shape holds.

use copyard_core::settings::IslandLook;
use copyard_platform::window::{Frame, Pane, Screen};
use gpui::{Bounds, Pixels, point, px, size};

use super::outline::REACH;
use crate::ui::cut::Piece;

/// The island is one row high, or two while it offers folders.
pub const ROW: f32 = 38.;
pub const MIN_WIDTH: f32 = 104.;
pub const MAX_WIDTH: f32 = 420.;
/// The highest it gets, without a camera housing.
pub const MAX_HEIGHT: f32 = 2. * ROW;

/// Below a housing there are only words, so the first row is lower there.
const ROW_BELOW: f32 = 28.;
/// The words stand a little higher than in the middle of that row, away from the round corners.
const WORDS_BELOW: f32 = 25.;
/// The second row, with the space around it.
const SECOND_ROW: f32 = 38.;

/// Room for the shadow around the largest island.
const MARGIN: f32 = 34.;
/// Between the top of the screen and an island that floats.
const GAP: f32 = 8.;
/// Corners get no rounder than this, however high the island is.
const MAX_RADIUS: f32 = 22.;
/// Those of a camera housing.
const HOUSING_RADIUS: f32 = 8.;
/// How far the small corners at the edge of the screen reach to the side.
const EAR: f32 = 12.;
/// What waits behind the edge of the screen while nothing is shown.
const TUCKED: (f32, f32) = (72., 18.);
/// How far an island without a housing goes beyond the edge. If it stopped right there, it would be a
/// thin black line for its last moments.
const BEYOND: f32 = 5.;
/// How far the island reaches beyond a camera housing on either side.
const WING: f32 = 42.;

/// The sizes of what stands at the ends of the first row.
const LEAD: f32 = 22.;
const POCKET: f32 = 24.;
/// The button that ends a stack.
const BUTTON: f32 = 28.;

/// The place for the island on one screen, in logical pixels of its window. The window is
/// always as large as the island can get, so moving never resizes it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    /// The camera housing of a MacBook. The island grows out of it.
    notch: Option<(f32, f32)>,
    /// Always the notch where there is a real one.
    look: IslandLook,
}

/// The island at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Shape {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    /// Of the lower corners.
    pub radius: f32,
    /// Of the upper ones. They are square where the island hangs from the edge.
    pub top_radius: f32,
    /// How far it reaches beyond its sides at the very top, where it bends into the edge.
    pub ear: f32,
}

/// Where the parts of the island are. They stand in one row, or around a camera housing: the
/// lead and the pocket beside it and the words below it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// The height of the housing. The words begin below it.
    pub head: f32,
    /// The lead, the pocket and the button stand in the middle of this height, from the top.
    pub band: f32,
    /// The height of the first line of words, and of the row it stands in.
    pub words: f32,
    pub row: f32,
    /// The height of both rows.
    pub open: f32,
    pub lead: End,
    pub pocket: End,
    pub button: End,
}

/// A square part at one end of the island.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct End {
    pub side: f32,
    /// How far it stays away from that end.
    pub inset: f32,
}

impl Shape {
    pub fn right(&self) -> f32 {
        self.left + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.top + self.height
    }

    pub fn bounds(&self) -> Bounds<Pixels> {
        let at = point(px(self.left), px(self.top));
        Bounds::new(at, size(px(self.width), px(self.height)))
    }

    /// The same as a pane with four round corners. Where the island hangs from the edge, the
    /// upper two lie above the window.
    fn rounded(&self) -> Shape {
        let above = self.radius - self.top_radius;
        Shape { top: self.top - above, height: self.height + above, ..*self }
    }

    /// Where the island takes the pointer, in physical pixels of its window. The ears are not a
    /// part of that: they lie on what belongs to other apps.
    pub fn pane(&self, scale: f32) -> Pane {
        let shape = self.rounded();
        Pane {
            x: shape.left * scale,
            y: shape.top * scale,
            width: shape.width * scale,
            height: shape.height * scale,
            radius: shape.radius * scale,
        }
    }

    /// What is left of the window where it has to be cut to the shape.
    pub fn pieces(&self) -> Vec<Piece> {
        let mut pieces = vec![(self.rounded().bounds(), px(self.radius))];
        // The ears have no round corner that a piece could have, so they are laid out in steps.
        let radius = self.ear / REACH;
        for down in 0..radius.ceil() as u32 {
            let left = radius - down as f32 - 0.5;
            let beyond = radius - (radius * radius - left * left).max(0.).sqrt();
            let step = Shape {
                left: self.left - beyond,
                width: self.width + 2. * beyond,
                height: down as f32 + 1.,
                ..*self
            };
            pieces.push((step.bounds(), px(0.)));
        }
        pieces
    }
}

impl Place {
    /// On a MacBook of 14 inches, or with a housing of another size, for pictures.
    #[cfg(feature = "snapshots")]
    pub fn notched(housing: Option<(f32, f32)>) -> Place {
        Place { notch: Some(housing.unwrap_or((185., 32.))), look: IslandLook::Notch }
    }

    pub fn on(screen: &Screen, look: IslandLook) -> Place {
        let logical =
            |(width, height): (i32, i32)| (width as f32 / screen.scale, height as f32 / screen.scale);
        Place { notch: screen.notch.map(logical), look }.with_look(look)
    }

    /// The same place with another look, as far as the screen allows it.
    pub fn with_look(self, look: IslandLook) -> Place {
        Place { look: if self.notch.is_some() { IslandLook::Notch } else { look }, ..self }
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

    /// Whether the island is one with the edge of the screen.
    pub fn hangs(&self) -> bool {
        self.look == IslandLook::Notch
    }

    /// Whether a camera housing covers the middle of the island at its top.
    pub fn has_housing(&self) -> bool {
        self.notch.is_some()
    }

    /// What the notch covers at the top of the island.
    pub fn head_room(&self) -> f32 {
        self.notch.map_or(0., |(_, height)| height)
    }

    fn rest_top(&self) -> f32 {
        if self.hangs() { 0. } else { GAP }
    }

    pub fn layout(&self) -> Layout {
        let end = |side, inset| End { side, inset };
        let Some((_, head)) = self.notch else {
            // The sides of a notch go straight up, so what stands next to them needs more air than
            // in the round ends of a pill.
            let (air, button) = if self.hangs() { (4., 3.) } else { (0., 0.) };
            return Layout {
                head: 0.,
                band: ROW,
                words: ROW,
                row: ROW,
                open: MAX_HEIGHT,
                lead: end(LEAD, 8. + air),
                // Its corners are round, so it needs a little more than a circle.
                pocket: end(POCKET, 11. + air),
                button: end(BUTTON, 5. + button),
            };
        };
        let in_wing = |side: f32| end(side, (WING - side) / 2.);
        Layout {
            head,
            band: head,
            words: WORDS_BELOW,
            row: ROW_BELOW,
            open: ROW_BELOW + SECOND_ROW,
            // With large text the housing is low, as it is counted in points.
            lead: in_wing((head - 7.).clamp(12., LEAD)),
            pocket: in_wing((head * 0.7).min(POCKET)),
            button: in_wing((head - 4.).min(BUTTON)),
        }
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
        let width = width.max(1.);
        let left = (self.window_size().0 - width) / 2.;
        if !self.hangs() {
            let height = between(TUCKED.1, height).max(1.);
            let radius = (height / 2.).min(width / 2.).min(MAX_RADIUS);
            let top = between(-TUCKED.1 - 2., self.rest_top());
            return Shape { left, top, width, height, radius, top_radius: radius, ear: 0. };
        }
        let head = self.head_room();
        let hidden = if self.has_housing() { head } else { -BEYOND };
        let height = between(hidden, height + head).max(0.);
        // It starts as the housing itself, or as nothing. The corners grow with what comes out.
        let (ear, radius) = match self.notch {
            Some(_) => (between(0., EAR), between(HOUSING_RADIUS, MAX_RADIUS)),
            None => (EAR, MAX_RADIUS),
        };
        let ear = ear.clamp(0., EAR).min(height / 3.);
        let radius = radius.min(MAX_RADIUS).min((height - ear) / REACH).min(width / 2. / REACH);
        Shape { left, top: 0., width, height, radius, top_radius: 0., ear }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Camera housings in points: large text, 14 inches, 16 inches, and more space.
    const HOUSINGS: [(f32, f32); 5] = [(125., 22.), (185., 32.), (204., 33.), (232., 40.), (450., 37.)];

    fn screen(scale: f32, notch: Option<(i32, i32)>) -> Screen {
        let bounds = Frame { x: 2560, y: -200, width: 2560, height: 1440 };
        Screen { pointer: Some((2600, 0)), bounds, work_area: Frame { height: 1392, ..bounds }, scale, notch }
    }

    fn floating() -> Place {
        Place::default().with_look(IslandLook::Floating)
    }

    fn with_housing(housing: (f32, f32)) -> Place {
        Place { notch: Some(housing), look: IslandLook::Notch }
    }

    /// Every place there is.
    fn places() -> Vec<Place> {
        [Place::default(), floating()].into_iter().chain(HOUSINGS.map(with_housing)).collect()
    }

    #[test]
    fn the_window_hangs_from_the_middle_of_the_top_edge() {
        for (scale, look) in [1., 1.25, 1.5, 2.]
            .map(|scale| (scale, IslandLook::Notch))
            .into_iter()
            .chain([(1., IslandLook::Floating), (1.5, IslandLook::Floating)])
        {
            let screen = screen(scale, None);
            let place = Place::on(&screen, look);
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
        for look in [IslandLook::Notch, IslandLook::Floating] {
            assert_eq!(Place::on(&screen, look).frame(&screen).y, top);
        }
    }

    #[test]
    fn a_pill_rests_eight_pixels_below_the_edge_and_hides_above_it() {
        let place = floating();
        let rest = place.shape(1., 300., ROW);
        assert_eq!((rest.top, rest.height, rest.radius, rest.top_radius), (8., 38., 19., 19.));
        assert_eq!((rest.ear, rest.pieces().len()), (0., 1));
        assert_eq!(rest.left + rest.width / 2., place.window_size().0 / 2.);
        assert!(place.shape(0., place.tucked_width(), ROW).bottom() < 0.);
        let open = place.shape(1., 300., MAX_HEIGHT);
        assert_eq!((open.height, open.radius), (76., 22.));
    }

    #[test]
    fn without_a_housing_it_grows_out_of_the_edge() {
        let place = Place::default();
        assert!(place.hangs() && !place.has_housing());
        let hidden = place.shape(0., place.tucked_width(), ROW);
        assert_eq!((hidden.top, hidden.height, hidden.ear, hidden.radius), (0., 0., 0., 0.));
        let rest = place.shape(1., 300., ROW);
        assert_eq!((rest.top, rest.height, rest.top_radius, rest.ear), (0., 38., 0., EAR));
        assert_eq!(place.shape(1., 300., MAX_HEIGHT).radius, 22.);
    }

    #[test]
    fn the_largest_island_its_ears_and_its_shadow_fit_the_window() {
        for place in places() {
            let (width, height) = place.window_size();
            // A spring goes a little too far.
            let largest = place.shape(1.03, place.width(MAX_WIDTH) * 1.02, MAX_HEIGHT);
            assert!(largest.left - largest.ear > 15. && largest.right() + largest.ear < width - 15.);
            assert!(largest.bottom() < height - 20.);
        }
    }

    #[test]
    fn it_grows_out_of_the_notch() {
        // A MacBook Pro of 14 inches: 185 × 32 points in the middle of 1512 × 982.
        let bounds = Frame { x: 0, y: 0, width: 3024, height: 1964 };
        let screen =
            Screen { pointer: Some((0, 0)), bounds, work_area: bounds, scale: 2., notch: Some((370, 64)) };
        // Whatever is chosen: a pill below a housing would look lost.
        let place = Place::on(&screen, IslandLook::Floating);
        assert!(place.hangs());
        let hidden = place.shape(0., place.tucked_width(), ROW);
        assert_eq!((hidden.top, hidden.width, hidden.height), (0., 185., 32.));
        assert_eq!((hidden.top_radius, hidden.ear, hidden.radius), (0., 0., HOUSING_RADIUS));
        let frame = place.frame(&screen);
        let left_on_screen = frame.x as f32 / 2. + hidden.left;
        assert_eq!((frame.y, left_on_screen), (0, (1512. - 185.) / 2.));
        // Shown, it still covers the notch and has a row of words below it.
        let layout = place.layout();
        let rest = place.shape(1., place.width(MIN_WIDTH), layout.row);
        assert_eq!((rest.top, rest.height), (0., 32. + 28.));
        assert_eq!((rest.width, rest.ear, rest.radius), (185. + 84., EAR, 22.));
        assert_eq!(layout.head, 32.);
    }

    #[test]
    fn the_outline_never_jumps() {
        for place in places() {
            let (from, to) = (place.tucked_width(), place.width(300.));
            let shapes: Vec<_> = (0..=200)
                .map(|step| {
                    let shown = step as f32 / 200.;
                    place.shape(shown, from + (to - from) * shown, place.layout().open)
                })
                .collect();
            for pair in shapes.windows(2) {
                let (before, after) = (pair[0], pair[1]);
                let by = |of: fn(&Shape) -> f32| (of(&after) - of(&before)).abs();
                assert!(
                    by(|shape| shape.ear) < 0.5 && by(|shape| shape.radius) < 0.5,
                    "{before:?} {after:?}"
                );
                assert!(by(Shape::bottom) < 1. && by(|shape| shape.left) < 1.);
            }
            for shape in &shapes {
                // The corners never run into each other.
                assert!(shape.ear + shape.radius * REACH <= shape.height + 0.01 || !place.hangs());
                assert!(shape.radius * 2. <= shape.width);
            }
        }
    }

    #[test]
    fn nothing_stands_behind_a_housing() {
        for housing in HOUSINGS {
            let place = with_housing(housing);
            let layout = place.layout();
            for width in [MIN_WIDTH, 300., MAX_WIDTH] {
                let shape = place.shape(1., place.width(width), layout.row);
                let covered = (place.window_size().0 - housing.0) / 2.;
                for end in [layout.lead, layout.pocket, layout.button] {
                    // Both ends are alike, as the housing is in the middle.
                    assert!(shape.left + end.inset + end.side <= covered - 4., "{housing:?}: {end:?}");
                    assert!(end.inset >= 4. && end.side <= layout.band - 4., "{housing:?}: {end:?}");
                }
            }
            assert_eq!((layout.head, layout.band), (housing.1, housing.1));
            assert!(layout.open <= MAX_HEIGHT);
        }
    }

    #[test]
    fn the_pointer_is_taken_in_physical_pixels() {
        let pane = floating().shape(1., 200., ROW).pane(1.5);
        assert_eq!((pane.y, pane.width, pane.height, pane.radius), (12., 300., 57., 28.5));
    }

    #[test]
    fn the_pointer_is_taken_up_to_the_edge_but_not_on_the_ears() {
        let shape = Place::default().shape(1., 200., ROW);
        let pane = shape.pane(1.);
        assert_eq!((pane.x, pane.width, pane.y + pane.height), (shape.left, 200., 38.));
        // The corners at the edge of the screen are square.
        assert!(pane.contains(shape.left + 0.5, 0.5) && pane.contains(shape.right() - 0.5, 0.5));
        assert!(!pane.contains(shape.left - 1., 0.5));
        assert!(!pane.contains(shape.left + 1., 37.));
    }

    #[test]
    fn a_window_that_is_cut_keeps_the_ears() {
        let shape = Place::default().shape(1., 200., ROW);
        let holds = |x: f32, y: f32| {
            let is_in = |(bounds, _): &Piece| bounds.contains(&point(px(x), px(y)));
            shape.pieces().iter().any(is_in)
        };
        assert!(holds(shape.left - 3., 0.5) && holds(shape.right() + 3., 0.5));
        assert!(!holds(shape.left - 3., 5.) && !holds(shape.left - shape.ear - 1., 0.5));
        assert!(holds(shape.left + 100., 37.) && !holds(shape.left + 100., 39.));
    }
}
