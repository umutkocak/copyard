//! For desktops that cannot mix see-through windows with what lies behind them. There a window is
//! cut down to what is drawn on it, with a fine line around each pane in place of the shadow.

use std::{cell::RefCell, mem};

use copyard_platform::window::{Native, Pane, can_see_through};
use gpui::{Bounds, Pixels, Point, Size, Styled, Window, canvas, prelude::IntoElement, px, size};

/// How wide the line is that lies around a pane.
pub const EDGE: Pixels = px(1.);
/// What is measured lies inside of a border.
const BORDER: Pixels = px(1.);

/// A part of a window with round corners.
pub type Piece = (Bounds<Pixels>, Pixels);

thread_local! {
    /// What floats above the panes in the frame that is being made.
    static ABOVE: RefCell<Vec<Piece>> = const { RefCell::new(Vec::new()) };
}

/// Belongs into everything that can reach beyond the panes of its window: menus, labels, and what
/// is on its way from one pane to another.
pub fn reaches_out(radius: impl Into<Pixels>) -> impl IntoElement {
    let radius = radius.into();
    let measure = move |bounds: Bounds<Pixels>, _: &mut Window, _: &mut _| {
        ABOVE.with_borrow_mut(|above| above.push((bounds.dilate(BORDER), radius)));
    };
    canvas(measure, |_, (), _, _| {}).absolute().inset_0()
}

/// Cuts one window, if its desktop needs that.
#[derive(Default)]
pub struct Cut {
    is_known: bool,
    window: Option<Native>,
    /// Size of the window in logical pixels, and physical pixels for each of them.
    size: Size<Pixels>,
    scale: f32,
    last: Vec<Pane>,
}

impl Cut {
    /// Call when the window is opened. The desktop may have changed since the last time.
    pub fn ask_again(&mut self) {
        self.is_known = false;
    }

    /// Call at the start of every frame.
    pub fn begin(&mut self, window: &Window) {
        ABOVE.with_borrow_mut(Vec::clear);
        (self.size, self.scale) = (window.viewport_size(), window.scale_factor());
        if mem::replace(&mut self.is_known, true) {
            return;
        }
        self.last.clear();
        let whole = self.window.take();
        if !can_see_through() {
            self.window = Native::new(window, self.scale);
        } else if let Some(window) = whole {
            window.cut_out(None);
        }
    }

    pub fn is_needed(&self) -> bool {
        self.window.is_some()
    }

    /// Call when all places of a frame are known.
    pub fn commit(&mut self, panes: impl IntoIterator<Item = Piece>) {
        let Some(window) = self.window else { return };
        let mut pieces = ABOVE.take();
        pieces.extend(panes);
        if !pieces.iter().any(|piece| is_inside(piece, self.size)) {
            // Of a window that cannot be seen at all no more frames are drawn, so it would stay like
            // that. One pixel is enough.
            pieces.push((Bounds::new(Point::default(), size(px(1.), px(1.))), px(0.)));
        }
        let next: Vec<_> = pieces.iter().map(|piece| physical(piece, self.scale)).collect();
        if next != self.last {
            window.cut_out(Some(&next));
            self.last = next;
        }
    }
}

/// Whether something of a piece can be seen in a window of this size.
fn is_inside((bounds, _): &Piece, window: Size<Pixels>) -> bool {
    let seen = bounds.intersect(&Bounds::new(Point::default(), window)).size;
    seen.width >= px(1.) && seen.height >= px(1.)
}

/// The outer edge of a pane whose inside was measured.
pub fn with_edge(&(bounds, radius): &Piece) -> Piece {
    (bounds.dilate(BORDER + EDGE), radius + EDGE)
}

pub fn physical((bounds, radius): &Piece, scale: f32) -> Pane {
    Pane {
        x: f32::from(bounds.origin.x) * scale,
        y: f32::from(bounds.origin.y) * scale,
        width: f32::from(bounds.size.width) * scale,
        height: f32::from(bounds.size.height) * scale,
        radius: f32::from(*radius) * scale,
    }
}

#[cfg(test)]
mod tests {
    use gpui::point;

    use super::*;

    #[test]
    fn knows_when_nothing_is_left_of_a_window() {
        let is_inside = |top: f32, width: f32| {
            let bounds = Bounds::new(point(px(208.), px(top)), size(px(width), px(18.)));
            is_inside(&(bounds, px(9.)), size(px(488.), px(118.)))
        };
        assert!(!is_inside(-20., 72.), "above the edge");
        assert!(is_inside(-17., 72.));
        assert!(!is_inside(118., 72.), "below it");
        assert!(!is_inside(4., 0.));
    }

    #[test]
    fn the_line_lies_around_the_border() {
        let inside = Bounds::new(point(px(37.), px(37.)), size(px(98.), px(48.)));
        let edge = physical(&with_edge(&(inside, px(18.))), 2.);
        assert_eq!(edge, Pane { x: 70., y: 70., width: 204., height: 104., radius: 38. });
    }
}
