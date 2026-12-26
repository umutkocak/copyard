//! Where the panel goes on the screen and how large its parts are. Sizes are in logical
//! pixels, places on the screen in physical ones.

use copyard_core::settings::PanelPosition;
use copyard_platform::window::{Frame, Screen};

/// Transparent room around the panes, for their shadows.
pub const MARGIN: f32 = 36.;
/// Between the panes.
pub const GAP: f32 = 10.;

/// The bar above the hybrid view, the folders left of the list and the details right of it.
pub const BAR: f32 = 42.;
pub const FOLDERS: f32 = 206.;
pub const DETAILS: f32 = 336.;

/// The limits for the list of the hybrid view.
pub const MIN_SIZE: (f32, f32) = (360., 420.);
pub const MAX_SIZE: (f32, f32) = (820., 1200.);

/// The line above the list that tells about a state.
pub const BANNER: f32 = 42.;

/// The compact menu at its largest, what opens beside it, and the space between them.
pub const MENU: (f32, f32) = (392., 560.);
pub const FLYOUT: f32 = 312.;
pub const FLYOUT_GAP: f32 = 8.;

/// The panel stays this far away from the edges of the screen.
const INSET: f32 = 8.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    Left,
    #[default]
    Right,
}

/// The parts of the hybrid view as they fit on the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hybrid {
    /// Width of the list.
    pub list: f32,
    /// Height of the panes, without the bar.
    pub height: f32,
    /// The folders need more room than small screens have.
    pub folders: bool,
    pub details: bool,
}

impl Hybrid {
    pub fn fit(size: (f32, f32), details: bool, area: (f32, f32)) -> Hybrid {
        let beside = |folders: bool| part(folders, FOLDERS + GAP) + part(details, DETAILS + GAP);
        let folders = beside(true) + MIN_SIZE.0 <= area.0;
        Hybrid {
            list: size.0.min(area.0 - beside(folders)).max(240.),
            height: size.1.min(area.1 - BAR - GAP),
            folders,
            details,
        }
    }

    pub fn size(&self) -> (f32, f32) {
        let width = part(self.folders, FOLDERS + GAP) + self.list + part(self.details, DETAILS + GAP);
        (width, BAR + GAP + self.height)
    }

    /// Where the list begins.
    pub fn list_corner(&self) -> (f32, f32) {
        (part(self.folders, FOLDERS + GAP), BAR + GAP)
    }
}

fn part(there: bool, width: f32) -> f32 {
    if there { width } else { 0. }
}

/// The top left corner of the visible part, and the screen around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    corner: (i32, i32),
    area: Frame,
    pub scale: f32,
    /// Off while the user drags the panel, so it can cross the edge of a screen.
    bounded: bool,
}

impl Place {
    /// `size` is what will be visible. `left` is how far the part the user looks at first is
    /// from the left edge.
    pub fn new(
        size: (f32, f32),
        left: f32,
        screen: &Screen,
        position: PanelPosition,
        last: Option<(f32, f32)>,
    ) -> Place {
        let (scale, area) = (screen.scale, usable(screen));
        let px = |logical: f32| (logical * scale).round() as i32;
        let corner = match (position, last, screen.pointer) {
            (PanelPosition::Remembered, Some((x, y)), _) => (x as i32, y as i32),
            // Just below the pointer, so nothing is hit by accident.
            (PanelPosition::Cursor, _, Some(pointer)) => (pointer.0 - px(left + 28.), pointer.1 + px(10.)),
            _ => (area.x + (area.width - px(size.0)) / 2, area.y + (area.height - px(size.1)) / 2),
        };
        Place { corner, area, scale, bounded: true }
    }

    /// Logical width and height the panel may use.
    pub fn room(&self) -> (f32, f32) {
        logical(self.area, self.scale)
    }

    /// The same place with its corner moved by logical pixels.
    pub fn shifted(&self, by: (f32, f32)) -> Place {
        let px = |logical: f32| (logical * self.scale).round() as i32;
        Place { corner: (self.corner.0 + px(by.0), self.corner.1 + px(by.1)), ..*self }
    }

    /// The frame of something visible with this size, kept on the screen.
    pub fn visible(&self, size: (f32, f32)) -> Frame {
        let px = |logical: f32| (logical * self.scale).round() as i32;
        let frame = Frame { x: self.corner.0, y: self.corner.1, width: px(size.0), height: px(size.1) };
        if self.bounded { frame.inside(self.area) } else { frame }
    }

    /// The window around the hybrid view.
    pub fn hybrid(&self, hybrid: &Hybrid) -> Frame {
        self.with_margin(self.visible(hybrid.size()))
    }

    /// The window around a compact menu of this height, with room for a flyout, and the side
    /// for it. The room is always there, because growing a window to the left makes its
    /// content jump.
    pub fn compact(&self, height: f32) -> (Frame, Side) {
        let menu = self.visible((MENU.0, height));
        let beside = ((FLYOUT + FLYOUT_GAP) * self.scale).round() as i32;
        let side = if menu.right() + beside > self.area.right() && menu.x - beside >= self.area.x {
            Side::Left
        } else {
            Side::Right
        };
        let x = if side == Side::Left { menu.x - beside } else { menu.x };
        (self.with_margin(Frame { x, width: menu.width + beside, ..menu }), side)
    }

    fn with_margin(&self, frame: Frame) -> Frame {
        let margin = (MARGIN * self.scale).round() as i32;
        Frame {
            x: frame.x - margin,
            y: frame.y - margin,
            width: frame.width + 2 * margin,
            height: frame.height + 2 * margin,
        }
    }

    /// The same place with its corner where it really is, if the edge of the screen has pushed
    /// something of this size away. It stays there when the size changes.
    pub fn held(&self, size: (f32, f32)) -> Place {
        let frame = self.visible(size);
        Place { corner: (frame.x, frame.y), ..*self }
    }

    /// The place after dragging something with this size over a distance.
    pub fn moved(&self, size: (f32, f32), by: (i32, i32)) -> Place {
        let frame = self.visible(size);
        Place { corner: (frame.x + by.0, frame.y + by.1), bounded: false, ..*self }
    }

    /// Settles on the screen it was dragged to.
    pub fn dropped(&self, screen: &Screen) -> Place {
        Place { area: usable(screen), scale: screen.scale, bounded: true, ..*self }
    }

    pub fn corner(&self) -> (f32, f32) {
        (self.corner.0 as f32, self.corner.1 as f32)
    }
}

/// The size of the list after pulling its edge over a distance on the screen.
pub fn resized(size: (f32, f32), by: (i32, i32), scale: f32) -> (f32, f32) {
    let pulled = |size: f32, by: i32, min: f32, max: f32| (size + by as f32 / scale).round().clamp(min, max);
    (pulled(size.0, by.0, MIN_SIZE.0, MAX_SIZE.0), pulled(size.1, by.1, MIN_SIZE.1, MAX_SIZE.1))
}

/// Logical width and height the panel may use on this screen.
pub fn room(screen: &Screen) -> (f32, f32) {
    logical(usable(screen), screen.scale)
}

fn usable(screen: &Screen) -> Frame {
    let (area, by) = (screen.work_area, (INSET * screen.scale).round() as i32);
    Frame { x: area.x + by, y: area.y + by, width: area.width - 2 * by, height: area.height - 2 * by }
}

fn logical(frame: Frame, scale: f32) -> (f32, f32) {
    (frame.width as f32 / scale, frame.height as f32 / scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (f32, f32) = (444., 592.);
    const FULL: (f32, f32) = (1006., 644.);

    fn screen(pointer: (i32, i32), scale: f32) -> Screen {
        let bounds = Frame { x: 0, y: 0, width: 2560, height: 1440 };
        let work_area = Frame { height: 1392, ..bounds };
        Screen { pointer: Some(pointer), bounds, work_area, scale, notch: None }
    }

    fn at(pointer: (i32, i32), scale: f32) -> Place {
        Place::new(FULL, FOLDERS + GAP, &screen(pointer, scale), PanelPosition::Cursor, None)
    }

    #[test]
    fn the_whole_hybrid_view_fits_a_common_screen() {
        let hybrid = Hybrid::fit(SIZE, true, at((800, 200), 1.5).room());
        assert_eq!(hybrid, Hybrid { list: 444., height: 592., folders: true, details: true });
        assert_eq!(hybrid.size(), FULL);
    }

    #[test]
    fn small_screens_lose_width_first_and_then_the_folders() {
        let narrow = Hybrid::fit(SIZE, true, (940., 500.));
        assert_eq!((narrow.list, narrow.height, narrow.folders), (378., 448., true));
        let tiny = Hybrid::fit(SIZE, true, (837., 500.));
        assert_eq!((tiny.list, tiny.folders), (444., false));
        assert!(Hybrid::fit(SIZE, false, (837., 500.)).folders);
    }

    #[test]
    fn the_list_opens_below_the_pointer() {
        let place = at((800, 200), 1.);
        assert_eq!(place.visible(FULL), Frame { x: 800 - 216 - 28, y: 210, width: 1006, height: 644 });
    }

    #[test]
    fn without_a_known_pointer_the_panel_opens_in_the_middle() {
        let screen = Screen { pointer: None, ..screen((800, 200), 1.) };
        let place = Place::new(FULL, FOLDERS + GAP, &screen, PanelPosition::Cursor, None);
        assert_eq!(place.visible(FULL), Frame { x: 777, y: 374, width: 1006, height: 644 });
    }

    #[test]
    fn everything_visible_stays_on_the_screen() {
        for scale in [1., 1.25, 1.5, 2.] {
            for pointer in [(0, 0), (2559, 1439), (2559, 0), (0, 1439), (1280, 1300)] {
                let place = at(pointer, scale);
                let hybrid = Hybrid::fit(SIZE, true, place.room());
                let area = screen(pointer, scale).work_area;
                let shown = place.visible(hybrid.size());
                assert_eq!(shown.inside(area), shown, "{pointer:?} at {scale}");
                let (window, _) = place.compact(MENU.1);
                let margin = (MARGIN * scale) as i32;
                let shown = Frame {
                    x: window.x + margin,
                    y: window.y + margin,
                    width: window.width - 2 * margin,
                    height: window.height - 2 * margin,
                };
                assert_eq!(shown.inside(area), shown, "compact, {pointer:?} at {scale}");
            }
        }
    }

    #[test]
    fn closing_the_details_moves_the_panel_back() {
        let place = at((1900, 200), 1.);
        let with = Hybrid::fit(SIZE, true, place.room());
        let without = Hybrid::fit(SIZE, false, place.room());
        let wide = place.hybrid(&with);
        assert!(wide.x < place.hybrid(&without).x);
        assert_eq!(place.hybrid(&with), wide);
    }

    #[test]
    fn a_flyout_opens_where_there_is_room() {
        let (window, side) = at((300, 200), 1.).compact(MENU.1);
        assert_eq!((side, window.width), (Side::Right, 392 + 320 + 72));
        let (other, side) = at((2500, 200), 1.).compact(MENU.1);
        assert_eq!((side, other.width), (Side::Left, window.width));
    }

    #[test]
    fn dragging_may_cross_edges_until_the_mouse_is_released() {
        let place = at((800, 200), 1.);
        let dragged = place.moved(FULL, (-2000, 0));
        assert_eq!(dragged.visible(FULL).x, 556 - 2000);
        assert_eq!(dragged.dropped(&screen((10, 200), 1.)).visible(FULL).x, 8);
    }

    #[test]
    fn pulling_an_edge_leaves_the_corner_where_it_is() {
        let place = at((800, 1200), 1.);
        let (shown, lower) = (place.visible(FULL), (FULL.0, FULL.1 - 100.));
        assert!(place.visible(lower).y > shown.y);
        assert_eq!(place.held(FULL).visible(lower), Frame { height: 544, ..shown });
    }

    #[test]
    fn sizes_have_limits() {
        assert_eq!(resized(SIZE, (-5000, -5000), 1.5), MIN_SIZE);
        assert_eq!(resized(SIZE, (5000, 5000), 1.5), MAX_SIZE);
        assert_eq!(resized(SIZE, (15, 30), 1.5), (454., 612.));
    }
}
