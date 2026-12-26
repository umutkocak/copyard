//! The way of the keyboard through controls, and the ring that shows where it is.

use gpui::{
    App, Div, ElementId, FocusHandle, InteractiveElement, IntoElement, ParentElement, SpringConfig, Stateful,
    Styled, Window, canvas, transparent_black,
};

use crate::theme::ActiveTheme;

/// Lets Tab reach a control, and lets a page that scrolls bring it into view.
pub fn focus_stop(
    control: Stateful<Div>,
    id: &ElementId,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let focus = window.use_keyed_state((id.clone(), "focus"), cx, |_, cx| cx.focus_handle());
    let focus = focus.read(cx).clone().tab_index(0).tab_stop(true);
    let place = focus_place(&focus);
    control.track_focus(&focus).child(place)
}

/// The same with a ring around the control while the keyboard is used. The ring is a border
/// that is there all the time, so nothing moves when it appears.
pub fn focus_ring(
    control: Stateful<Div>,
    id: &ElementId,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    let ring = cx.theme().accent_ink;
    focus_stop(control, id, window, cx)
        .border_2()
        .border_color(transparent_black())
        .focus_visible(move |style| style.border_color(ring))
}

/// Tells a page that scrolls where the control with the focus is. Goes into that control.
pub fn focus_place(focus: &FocusHandle) -> impl IntoElement + use<> {
    let focus = focus.clone();
    canvas(
        move |bounds, window, _| {
            if focus.is_focused(window) {
                window.request_autoscroll(bounds);
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

/// How parts of a control slide to their new place: at once, and without swinging over.
pub const SLIDE: SpringConfig = SpringConfig::new(700., 48., 1.);
