//! Lets the system's glass follow the surfaces a view draws.
//!
//! Every surface measures itself while GPUI lays out a frame, and at the end of the frame
//! the glass moves to the same places. Animating a surface therefore animates its glass.

use std::{cell::RefCell, rc::Rc, sync::Arc};

use copyard_platform::window::{Glass, Pane};
use gpui::{
    App, Bounds, BoxShadow, Corners, Hsla, IntoElement, Path, PathBuilder, Pixels, Point, Styled, Task,
    Window, black, canvas, fill, linear_color_stop, linear_gradient, point, px, size, white,
};

use super::{
    cut::{Cut, Piece, physical, with_edge},
    lens::{self, Lens, Seen, Tint},
};
use crate::theme::{ActiveTheme, Theme};

#[derive(Clone, Default)]
pub struct Panes(Rc<RefCell<State>>);

#[derive(Default)]
struct State {
    glass: Option<Glass>,
    cut: Cut,
    measured: Vec<Piece>,
    opacity: f32,
    shown: Option<Shown>,
    lens: Option<Arc<Lens>>,
    /// What was last seen through each pane.
    through: Vec<Glimpse>,
}

/// What is known of the view through one pane.
#[derive(Default)]
struct Glimpse {
    seen: Option<(lens::Pane, Seen)>,
    /// What is being worked out.
    next: Option<(lens::Pane, Task<()>)>,
    /// Where the pane was in the last frame.
    last: Option<lens::Pane>,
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

    /// Whether the glass is of the kind that is wanted.
    pub fn has_glass_like(&self, liquid: bool) -> bool {
        self.0.borrow().glass.as_ref().is_some_and(|glass| glass.is_liquid() == liquid)
    }

    /// Lets the panes bend the light of what is behind the window, or stops that.
    pub fn set_lens(&self, lens: Option<Lens>, cx: &mut App) {
        let mut state = self.0.borrow_mut();
        let has_lens = lens.is_some();
        state.lens = lens.map(Arc::new);
        for glimpse in &mut state.through {
            // Another picture is on its way, so the last one may stay until it is there.
            glimpse.next = None;
            match &mut glimpse.seen {
                Some((pane, _)) if has_lens => pane.width = 0.,
                seen => seen.take().into_iter().for_each(|(_, seen)| drop_pictures(seen, None, cx)),
            }
        }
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
        let painted = state.clone();
        canvas(
            move |bounds, _, _| {
                let measured = &mut state.borrow_mut().measured;
                measured.push((bounds, radius));
                measured.len() - 1
            },
            move |bounds, index, window, cx| {
                let theme = *cx.theme();
                let seen = State::see_through(&painted, index, bounds, radius, window, cx);
                let has_light = seen.is_some();
                if let Some(seen) = seen {
                    paint_seen(&seen, bounds, radius, window);
                }
                if theme.shine > 0. && !has_light {
                    let strength = if theme.dark { 0.62 } else { 1. };
                    paint_light(bounds, radius, theme.shine * strength, window);
                }
            },
        )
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

fn drop_pictures(seen: Seen, mut window: Option<&mut Window>, cx: &mut App) {
    seen.parts.into_iter().for_each(|(_, image)| cx.drop_image(image, window.as_deref_mut()));
}

/// Paints the parts at their places. The first is the whole pane, and the others have their corners cut out.
fn paint_seen(seen: &Seen, pane: Bounds<Pixels>, radius: Pixels, window: &mut Window) {
    let scale = window.scale_factor();
    let points = |pixels: i32| px(pixels as f32 / scale);
    for (index, (part, image)) in seen.parts.iter().enumerate() {
        let (bounds, corners) = match index {
            0 => (pane, Corners::all(radius)),
            _ => {
                let at = pane.origin + point(points(part.left), points(part.top));
                (Bounds::new(at, size(points(part.width), points(part.height))), Corners::default())
            }
        };
        if let Err(error) = window.paint_image(bounds, bounds, corners, image.clone(), 0, false) {
            log::error!("the glass could not be drawn: {error}");
        }
    }
}

/// The colour a pane has on top of what is behind it. It needs less of it than on glass of the system,
/// because the lens sees to it that text can be read.
fn tint(theme: &Theme) -> Tint {
    let color = theme.surface.to_rgb();
    Tint {
        color: [color.b, color.g, color.r].map(|part| part * 255.),
        opacity: theme.surface.a * 0.5,
        dark: theme.dark,
    }
}

/// The light on a pane of Liquid Glass, as from a lamp above its left corner: a sheen on its upper
/// part, a bright line where the edge catches the light, a weaker one where it leaves the glass, and a
/// faint one inside that makes the edge look thick.
fn paint_light(bounds: Bounds<Pixels>, radius: Pixels, strength: f32, window: &mut Window) {
    let light = |opacity: f32| white().opacity(opacity * strength);
    let sheen = Bounds::new(bounds.origin, size(bounds.size.width, bounds.size.height.min(px(150.))));
    let corners = Corners { top_left: radius, top_right: radius, ..Corners::default() };
    let fades = linear_gradient(180., linear_color_stop(light(0.1), 0.), linear_color_stop(light(0.), 1.));
    window.paint_quad(fill(sheen, fades).corner_radii(corners));

    let mut line = |inset: f32, width: f32, angle: f32, from: f32| {
        let Some(path) = outline(bounds.dilate(px(-inset)), radius - px(inset), px(width)) else { return };
        let stops = (linear_color_stop(light(from), 0.), linear_color_stop(light(from * 0.06), 0.62));
        window.paint_path(path, linear_gradient(angle, stops.0, stops.1));
    };
    line(1.6, 2.4, 150., 0.09);
    line(0.5, 1., 150., 0.42);
    line(0.5, 1., 330., 0.2);
}

/// The edge of a rounded rectangle as a line.
fn outline(bounds: Bounds<Pixels>, radius: Pixels, width: Pixels) -> Option<Path> {
    let radius = radius.max(px(0.)).min(bounds.size.width / 2.).min(bounds.size.height / 2.);
    let (left, top, right, bottom) = (bounds.left(), bounds.top(), bounds.right(), bounds.bottom());
    let round = point(radius, radius);
    let mut path = PathBuilder::stroke(width);
    path.move_to(point(left + radius, top));
    path.line_to(point(right - radius, top));
    path.arc_to(round, px(0.), false, true, point(right, top + radius));
    path.line_to(point(right, bottom - radius));
    path.arc_to(round, px(0.), false, true, point(right - radius, bottom));
    path.line_to(point(left + radius, bottom));
    path.arc_to(round, px(0.), false, true, point(left, bottom - radius));
    path.line_to(point(left, top + radius));
    path.arc_to(round, px(0.), false, true, point(left + radius, top));
    path.close();
    path.build().ok()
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
    /// What to paint behind a pane: the newest that is ready. If the pane has another size or place since,
    /// the right one is worked out beside, and until then the last one is good enough.
    fn see_through(
        state: &Rc<RefCell<State>>,
        index: usize,
        bounds: Bounds<Pixels>,
        radius: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Seen> {
        let mut this = state.borrow_mut();
        let lens = this.lens.clone()?;
        let scale = window.scale_factor();
        let pane = lens::Pane {
            left: f32::from(bounds.left()) * scale,
            top: f32::from(bounds.top()) * scale,
            width: f32::from(bounds.size.width) * scale,
            height: f32::from(bounds.size.height) * scale,
            radius: f32::from(radius) * scale,
        };
        if this.through.len() <= index {
            this.through.resize_with(index + 1, Glimpse::default);
        }
        let glimpse = &mut this.through[index];
        let is_right = |other: &lens::Pane| other.is_near(&pane, scale);
        let is_ready = glimpse.seen.as_ref().is_some_and(|(seen, _)| is_right(seen));
        let is_coming = glimpse.next.as_ref().is_some_and(|(next, _)| is_right(next));
        let tint = tint(cx.theme());
        if !is_ready && cfg!(feature = "snapshots") {
            // Pictures do not wait for anything.
            glimpse.seen = lens.through(pane, tint).map(|seen| (pane, seen));
        } else if !is_ready && glimpse.last.replace(pane) != Some(pane) {
            // It moves, as while the panel opens. Whatever is worked out now would be wrong in the next
            // frame.
            window.request_animation_frame();
        } else if !is_ready && !is_coming {
            let state = state.clone();
            let work = window.spawn(cx, async move |cx| {
                let seen = cx.background_executor().spawn(async move { lens.through(pane, tint) }).await;
                let _ = cx.update(|window, cx| {
                    let mut state = state.borrow_mut();
                    let Some(glimpse) = state.through.get_mut(index) else { return };
                    let old = std::mem::replace(&mut glimpse.seen, seen.map(|seen| (pane, seen)));
                    old.into_iter().for_each(|(_, old)| drop_pictures(old, Some(window), cx));
                    window.refresh();
                });
            });
            glimpse.next = Some((pane, work));
        }
        glimpse.seen.as_ref().map(|(_, seen)| seen.clone())
    }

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
