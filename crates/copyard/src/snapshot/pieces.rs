//! Pictures of the parts of a clip that can be pasted on their own, and of the place for the
//! app the user comes from.

use copyard_core::settings::{PanelView, Settings};
use gpui::{Context, Modifiers, Window};

use super::{PanelScene, Scene, demo::MESSAGE};
use crate::panel::Panel;

const HYBRID: (f32, f32) = (1078., 716.);
const COMPACT: (f32, f32) = (784., 602.);

fn open(panel: &mut Panel, view: PanelView, window: &mut Window, cx: &mut Context<Panel>) {
    panel.demo_open(view, window, cx);
    panel.demo_choose_text(MESSAGE, cx);
    if view == PanelView::Compact {
        panel.demo_preview(cx);
    }
}

pub fn scenes() -> Vec<PanelScene> {
    let plain: fn(&mut Settings) = |_| {};
    let hybrid = |name, prepare| Scene { name, size: HYBRID, settings: plain, prepare };
    let compact = |name, prepare| Scene { name, size: COMPACT, settings: plain, prepare };
    vec![
        hybrid("pieces", |panel, window, cx| open(panel, PanelView::Hybrid, window, cx)),
        hybrid("pieces-alt", |panel, window, cx| {
            open(panel, PanelView::Hybrid, window, cx);
            panel.demo_hold(Modifiers::alt(), window, cx);
        }),
        hybrid("pieces-pointed", |panel, window, cx| {
            open(panel, PanelView::Hybrid, window, cx);
            panel.demo_point_at((793., 353.), window, cx);
        }),
        hybrid("pieces-actions", |panel, window, cx| {
            open(panel, PanelView::Hybrid, window, cx);
            panel.demo_actions(window, cx);
            panel.demo_type("phone", window, cx);
        }),
        compact("pieces-compact", |panel, window, cx| open(panel, PanelView::Compact, window, cx)),
        compact("pieces-compact-alt", |panel, window, cx| {
            open(panel, PanelView::Compact, window, cx);
            panel.demo_hold(Modifiers::alt(), window, cx);
        }),
        hybrid("for-app", |panel, window, cx| {
            panel.demo_open(PanelView::Hybrid, window, cx);
            panel.demo_for_front(cx);
        }),
        compact("for-app-compact", |panel, window, cx| {
            panel.demo_open(PanelView::Compact, window, cx);
            panel.demo_for_front(cx);
            panel.demo_go_in(window, cx);
        }),
    ]
}
