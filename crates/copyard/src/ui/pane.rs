//! Lets the system's glass follow the surfaces a view draws.
//!
//! Every surface measures itself while GPUI lays out a frame, and at the end of the frame
//! the glass moves to the same places. Animating a surface therefore animates its glass.

use std::{cell::RefCell, rc::Rc};

use copyard_platform::window::{Glass, Pane};
use gpui::{BoxShadow, Corners, Hsla, IntoElement, Pixels, Point, Styled, Window, black, canvas, fill, px};

use super::cut::{Cut, Piece, physical, with_edge};
use crate::theme::ActiveTheme;

#[derive(Clone, Default)]
pub struct Panes(Rc<RefCell<State>>);

#[derive(Default)]
struct State {
    glass: Option<Glass>,
    cut: Cut,
    measured: Vec<Piece>,
    opacity: f32,
    shown: Option<Shown>,
}

/// What the glass was last told, to leave it alone while nothing moves.
#[derive(PartialEq)]
struct Shown {
    panes: Vec<Pane>,
    opacity: f32,
    dark: bool,
}

impl Panes {
    pub fn set_glass(&self, glass: Option<Glass>) {
        let mut state = self.0.borrow_mut();
        state.glass = glass;
        state.shown = None;
    }

    pub fn has_glass(&self) -> bool {
        self.0.borrow().glass.is_some()
    }

    /// Whether nothing is there between the panes, not even shadows. See [`super::cut`].
    pub fn are_cut_out(&self) -> bool {
        self.0.borrow().cut.is_needed()
    }

    /// Call when the window is opened.
    pub fn ask_again(&self) {
        self.0.borrow_mut().cut.ask_again();
    }

    /// Whether a place in the window is on one of the panes, or at most this far from it.
    pub fn reach(&self, place: Point<Pixels>, distance: Pixels) -> bool {
        self.0.borrow().measured.iter().any(|(bounds, _)| bounds.dilate(distance).contains(&place))
    }

    /// The panes of the last frame in logical pixels, for pictures of the interface.
    #[cfg(feature = "snapshots")]
    pub fn as_json(&self) -> String {
        let state = self.0.borrow();
        let panes = state.measured.iter().map(|(bounds, radius)| {
            let [x, y, width, height, radius] =
                [bounds.origin.x, bounds.origin.y, bounds.size.width, bounds.size.height, *radius]
                    .map(f32::from);
            format!("[{x},{y},{width},{height},{radius}]")
        });
        format!("[{}]", panes.collect::<Vec<_>>().join(","))
    }

    /// Call at the start of every render.
    pub fn begin(&self, window: &Window) {
        let mut state = self.0.borrow_mut();
        state.cut.begin(window);
        state.measured.clear();
        state.opacity = 1.;
    }

    pub fn set_opacity(&self, opacity: f32) {
        self.0.borrow_mut().opacity = opacity;
    }

    /// Add this as a child of a surface with rounded corners to put glass behind it.
    pub fn behind(&self, radius: impl Into<Pixels>) -> impl IntoElement {
        let (state, radius) = (self.0.clone(), radius.into());
        canvas(move |bounds, _, _| state.borrow_mut().measured.push((bounds, radius)), |_, _, _, _| {})
            .absolute()
            .inset_0()
    }

    /// Add this as the first child of the window's root. Without glass the panes get their shadows
    /// from here, all of them below all panes.
    pub fn shadows(&self) -> impl IntoElement {
        let state = self.0.clone();
        canvas(
            |_, _, _| {},
            move |_, _, window, cx| {
                let (theme, state) = (cx.theme(), state.borrow());
                if state.cut.is_needed() {
                    state.paint_edges(theme.surface.blend(theme.line_strong), window);
                } else if theme.surface.a >= 1. {
                    state.paint_shadows(theme.dark, window);
                }
            },
        )
        .absolute()
        .size_0()
    }

    /// Add this as the last child of the window's root.
    pub fn commit(&self) -> impl IntoElement {
        let state = self.0.clone();
        canvas(
            |_, _, _| {},
            move |_, _, window, cx| state.borrow_mut().commit(window.scale_factor(), cx.theme().dark),
        )
        .absolute()
        .size_0()
    }
}

/// A tight shadow that draws the edge and a wide one that lifts the pane, like those of the glass.
fn shadows(height: Pixels, dark: bool, opacity: f32) -> [BoxShadow; 2] {
    let strength = if dark { 1.7 } else { 1. } * opacity;
    let (drop, blur, darkness) = if height > px(120.) { (9., 12., 0.17) } else { (4., 7., 0.12) };
    [(drop, blur, darkness), (1., 1.5, 0.1)].map(|(drop, blur, darkness)| {
        BoxShadow::new(px(0.), px(drop), black().opacity(darkness * strength)).blur_radius(px(blur))
    })
}

impl State {
    fn paint_shadows(&self, dark: bool, window: &mut Window) {
        for (bounds, radius) in &self.measured {
            let shadows = shadows(bounds.size.height, dark, self.opacity);
            window.paint_drop_shadows(*bounds, Corners::all(*radius), &shadows);
        }
    }

    fn paint_edges(&self, color: Hsla, window: &mut Window) {
        // Its outer pixels would mix with the black around them, so they lie where it is cut off.
        let beyond = px(1.);
        for piece in &self.measured {
            let (bounds, radius) = with_edge(piece);
            window.paint_quad(fill(bounds.dilate(beyond), color).corner_radii(radius + beyond));
        }
    }

    fn commit(&mut self, scale: f32, dark: bool) {
        self.cut.commit(self.measured.iter().map(with_edge));
        let Some(glass) = &self.glass else { return };
        let panes = self.measured.iter().map(|piece| physical(piece, scale));
        let next = Shown { panes: panes.collect(), opacity: self.opacity, dark };
        if self.shown.as_ref() == Some(&next) {
            return;
        }
        glass.set_panes(&next.panes, dark, scale);
        glass.set_opacity(next.opacity);
        self.shown = Some(next);
    }
}
