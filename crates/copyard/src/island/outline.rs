//! The outline of an island that hangs from the edge of the screen: straight sides, large round
//! corners below, and small ones at the top that bend outwards into the edge.

use gpui::{Bounds, Hsla, IntoElement, PathBuilder, Pixels, Styled, Window, canvas, point, px};

/// How far a corner reaches along both of its edges, for each pixel of its radius. A quarter of a
/// circle reaches 1. These corners begin earlier and bend softly, as those of a MacBook do.
pub const REACH: f32 = 1.528_665;

/// The same corner as three curves, from one edge to the other: where each of them ends, and the
/// two points before that which pull at it. Counted in radii from the place where the edges would
/// meet.
const CURVES: [[(f32, f32); 3]; 3] = [
    [(1.088_493, 0.), (0.868_407, 0.), (0.631_494, 0.074_911)],
    [(0.372_824, 0.169_06), (0.169_06, 0.372_824), (0.074_911, 0.631_494)],
    [(0., 0.868_407), (0., 1.088_493), (0., REACH)],
];

/// Fills the outline around `bounds`. The upper corners reach `ear` pixels beyond them on either
/// side, and `radius` is that of the lower ones.
pub fn paint(bounds: Bounds<Pixels>, ear: f32, radius: f32, color: Hsla, window: &mut Window) {
    // The sides stand on whole pixels of the screen, or they would be blurred.
    let scale = window.scale_factor();
    let whole = |at: Pixels| (f32::from(at) * scale).round() / scale;
    let (left, top) = (whole(bounds.left()), whole(bounds.top()));
    let (right, bottom) = (whole(bounds.right()), whole(bounds.bottom()));
    if bottom <= top {
        return;
    }
    // Each corner: where it is, and the ways to the two edges that meet there.
    let corners = [
        ((right, top), (1., 0.), (0., 1.), ear / REACH),
        ((right, bottom), (0., -1.), (-1., 0.), radius),
        ((left, bottom), (1., 0.), (0., -1.), radius),
        ((left, top), (0., 1.), (-1., 0.), ear / REACH),
    ];
    let mut path = PathBuilder::fill();
    for (index, (at, from, to, radius)) in corners.into_iter().enumerate() {
        let place = |(back, on): (f32, f32)| {
            let (back, on) = (back * radius, on * radius);
            point(px(at.0 + from.0 * back + to.0 * on), px(at.1 + from.1 * back + to.1 * on))
        };
        let start = place((REACH, 0.));
        if index == 0 {
            path.move_to(start)
        } else {
            path.line_to(start)
        }
        for [first, second, end] in CURVES {
            path.cubic_bezier_to(place(end), place(first), place(second));
        }
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// The outline as an element, for drawings of the island.
pub fn outline(ear: f32, radius: f32, color: Hsla) -> impl IntoElement + Styled {
    canvas(|_, _, _| (), move |bounds, (), window, _| paint(bounds, ear, radius, color, window))
}
