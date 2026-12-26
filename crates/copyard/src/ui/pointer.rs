//! What GPUI leaves to do when the pointer leaves a window.

use gpui::{
    App, DispatchPhase, IntoElement, MouseExitEvent, MouseMoveEvent, PlatformInput, Styled, Window, canvas,
    point, px,
};

/// Belongs into the root of a window. GPUI goes on with the last place it knows of the pointer, and
/// what lies there looks as if the pointer was still on it. This tells it of a place outside.
pub fn forget_pointer() -> impl IntoElement {
    let paint = |_, (), window: &mut Window, _: &mut App| {
        window.on_mouse_event(|event: &MouseExitEvent, phase, window, cx| {
            // While a button is held, the movement goes on outside.
            if phase == DispatchPhase::Bubble && event.pressed_button.is_none() {
                let (position, modifiers) = (point(px(-1.), px(-1.)), event.modifiers);
                let gone = MouseMoveEvent { position, pressed_button: None, modifiers };
                window.defer(cx, |window, cx| {
                    window.dispatch_event(PlatformInput::MouseMove(gone), cx);
                });
            }
        });
    };
    canvas(|_, _, _| (), paint).absolute()
}
