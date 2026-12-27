//! The edges of a window that draws its own title bar.
//!
//! On Windows the system does the work once it knows what is where: dragging, a double click,
//! snapping and the three buttons. macOS draws its own buttons and resizes the window, but leaves
//! dragging and the double click to the app. On Linux the window has to do everything itself,
//! including the frame to resize it.

use copyard_core::{lang::text, mark};
use gpui::{
    AnyElement, App, Bounds, BoxShadow, CursorStyle, Decorations, Div, HitboxBehavior, InteractiveElement,
    IntoElement, MouseButton, MouseDownEvent, ParentElement, Pixels, Point, ResizeEdge, Role, Size, Stateful,
    StatefulInteractiveElement, Styled, Window, WindowControlArea, black, canvas, div, point,
    prelude::FluentBuilder, px, rgb, white,
};

use crate::{
    theme::ActiveTheme,
    ui::{Icon, row},
};

/// An area that moves the window, like the title bar of other windows.
pub fn move_area(id: &'static str) -> Stateful<Div> {
    let area = div().id(id).window_control_area(WindowControlArea::Drag);
    if cfg!(windows) {
        return area;
    }
    area.on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, _| match event.click_count {
        // The user of a Mac chooses in the System Settings what this does.
        2 if cfg!(target_os = "macos") => window.titlebar_double_click(),
        2 => window.zoom_window(),
        _ => window.start_window_move(),
    })
    .when(cfg!(target_os = "linux"), |area| {
        area.on_mouse_down(MouseButton::Right, |event: &MouseDownEvent, window, _| {
            window.show_window_menu(event.position);
        })
    })
}

/// Minimise, maximise and close, where the system does not draw them.
pub fn caption_buttons(window: &Window, cx: &App) -> impl IntoElement {
    let theme = *cx.theme();
    let client_side = matches!(window.window_decorations(), Decorations::Client { .. });
    let shown = cfg!(windows) || (cfg!(target_os = "linux") && client_side);
    let supported = window.window_controls();
    let maximize = if window.is_maximized() { Icon::WindowRestore } else { Icon::WindowMaximize };
    let button = |name: &'static str, icon: Icon, area: WindowControlArea| {
        let close = area == WindowControlArea::Close;
        let (hover, pressed) = match close {
            true => (rgb(0xC42B1C).into(), rgb(0xB3271B).into()),
            false => (theme.field, theme.line),
        };
        row()
            .id(name)
            .role(Role::Button)
            .aria_label(text(name))
            .window_control_area(area)
            .justify_center()
            .w(px(46.))
            .h(px(32.))
            .text_color(theme.ink)
            .hover(move |style| style.bg(hover).text_color(if close { white() } else { theme.ink }))
            .active(move |style| style.bg(pressed))
            // Windows presses the buttons itself.
            .when(cfg!(target_os = "linux"), |button| {
                button.on_click(move |_, window, _| match area {
                    WindowControlArea::Min => window.minimize_window(),
                    WindowControlArea::Max => window.zoom_window(),
                    _ => window.remove_window(),
                })
            })
            .child(icon.size(px(16.)))
    };
    row().flex_none().when(shown, |buttons| {
        buttons
            .when(cfg!(windows) || supported.minimize, |buttons| {
                buttons.child(button(mark!("Minimize"), Icon::WindowMinimize, WindowControlArea::Min))
            })
            .when(cfg!(windows) || supported.maximize, |buttons| {
                buttons.child(button(mark!("Maximize"), maximize, WindowControlArea::Max))
            })
            .child(button(mark!("Close"), Icon::Dismiss, WindowControlArea::Close))
    })
}

/// Room around the window for its shadow, which also resizes it.
const SHADOW: Pixels = px(10.);
const RADIUS: Pixels = px(10.);

/// Puts a frame around `content` where the system leaves that to the app.
pub fn frame(content: Div, window: &mut Window, cx: &App) -> AnyElement {
    let Decorations::Client { tiling } = window.window_decorations() else {
        return content.into_any_element();
    };
    let theme = *cx.theme();
    window.set_client_inset(SHADOW);
    let round = |element: Div| {
        element
            .when(!(tiling.top || tiling.left), |element| element.rounded_tl(RADIUS))
            .when(!(tiling.top || tiling.right), |element| element.rounded_tr(RADIUS))
            .when(!(tiling.bottom || tiling.left), |element| element.rounded_bl(RADIUS))
            .when(!(tiling.bottom || tiling.right), |element| element.rounded_br(RADIUS))
    };
    let edges = canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        |bounds, hitbox, window, _| {
            if let Some(edge) = edge_at(window.mouse_position(), bounds.size) {
                window.set_cursor_style(cursor(edge), &hitbox);
            }
        },
    );
    div()
        .id("frame")
        .size_full()
        .when(!tiling.top, |frame| frame.pt(SHADOW))
        .when(!tiling.bottom, |frame| frame.pb(SHADOW))
        .when(!tiling.left, |frame| frame.pl(SHADOW))
        .when(!tiling.right, |frame| frame.pr(SHADOW))
        .on_mouse_move(|_, window, _| window.refresh())
        .on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, _| {
            let bounds = Bounds::new(point(px(0.), px(0.)), window.viewport_size());
            if let Some(edge) = edge_at(event.position, bounds.size) {
                window.start_window_resize(edge);
            }
        })
        .child(edges.absolute().size_full())
        .child(
            round(content.border_1().border_color(theme.edge()).overflow_hidden())
                .when(!tiling.is_tiled(), |content| {
                    let shadow = BoxShadow::new(px(0.), px(1.), black().opacity(0.35)).blur_radius(px(5.));
                    content.shadow(vec![shadow])
                })
                .cursor(CursorStyle::Arrow)
                .on_mouse_move(|_, _, cx| cx.stop_propagation()),
        )
        .into_any_element()
}

fn cursor(edge: ResizeEdge) -> CursorStyle {
    match edge {
        ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
        ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
        ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
        ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
    }
}

/// The edge or corner of a window with this size that is under the pointer.
fn edge_at(pointer: Point<Pixels>, window: Size<Pixels>) -> Option<ResizeEdge> {
    let (left, right) = (pointer.x < SHADOW, pointer.x > window.width - SHADOW);
    let (top, bottom) = (pointer.y < SHADOW, pointer.y > window.height - SHADOW);
    Some(match (top, bottom, left, right) {
        (true, _, true, _) => ResizeEdge::TopLeft,
        (true, _, _, true) => ResizeEdge::TopRight,
        (_, true, true, _) => ResizeEdge::BottomLeft,
        (_, true, _, true) => ResizeEdge::BottomRight,
        (true, ..) => ResizeEdge::Top,
        (_, true, ..) => ResizeEdge::Bottom,
        (_, _, true, _) => ResizeEdge::Left,
        (_, _, _, true) => ResizeEdge::Right,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use gpui::size;

    use super::*;

    #[test]
    fn edges_and_corners_resize_the_window() {
        let window = size(px(800.), px(600.));
        let at = |x: f32, y: f32| edge_at(point(px(x), px(y)), window);
        assert_eq!(at(400., 300.), None);
        assert_eq!(at(3., 300.), Some(ResizeEdge::Left));
        assert_eq!(at(797., 300.), Some(ResizeEdge::Right));
        assert_eq!(at(400., 2.), Some(ResizeEdge::Top));
        assert_eq!(at(400., 598.), Some(ResizeEdge::Bottom));
        assert_eq!(at(3., 3.), Some(ResizeEdge::TopLeft));
        assert_eq!(at(797., 597.), Some(ResizeEdge::BottomRight));
        assert_eq!(at(797., 3.), Some(ResizeEdge::TopRight));
        assert_eq!(at(3., 597.), Some(ResizeEdge::BottomLeft));
    }
}
