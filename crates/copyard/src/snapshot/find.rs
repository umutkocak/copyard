//! Pictures of what the search understands, of close words, and of the history around a clip.

use copyard_core::settings::{PanelView, Settings};
use gpui::{Context, Window};

use super::{PanelScene, Scene};
use crate::{clip::actions::Act, panel::Panel};

const HYBRID: (f32, f32) = (1078., 716.);
const COMPACT: (f32, f32) = (784., 602.);

fn search(panel: &mut Panel, view: PanelView, text: &str, window: &mut Window, cx: &mut Context<Panel>) {
    panel.demo_open(view, window, cx);
    panel.demo_search(text, window, cx);
}

fn around(panel: &mut Panel, view: PanelView, window: &mut Window, cx: &mut Context<Panel>) {
    search(panel, view, "phone yesterday", window, cx);
    panel.demo_act(Act::Around, window, cx);
}

pub fn scenes() -> Vec<PanelScene> {
    use PanelView::{Compact, Hybrid};
    let plain: fn(&mut Settings) = |_| {};
    let hybrid = |name, prepare| Scene { name, size: HYBRID, settings: plain, prepare };
    let compact = |name, prepare| Scene { name, size: COMPACT, settings: plain, prepare };
    vec![
        hybrid("find-offer", |panel, window, cx| search(panel, Hybrid, "browser", window, cx)),
        hybrid("find-understood", |panel, window, cx| search(panel, Hybrid, "link yesterday", window, cx)),
        hybrid("find-only-one", |panel, window, cx| {
            search(panel, Hybrid, "the picture I copied from design today", window, cx);
        }),
        hybrid("find-taken", |panel, window, cx| {
            search(panel, Hybrid, "dünkü linkler browser", window, cx);
            panel.demo_take(window, cx);
        }),
        hybrid("find-taken-rest", |panel, window, cx| {
            search(panel, Hybrid, "yesterday milk", window, cx);
            panel.demo_take(window, cx);
        }),
        hybrid("find-missed", |panel, window, cx| search(panel, Hybrid, "colors last month", window, cx)),
        hybrid("find-offer-long", |panel, window, cx| {
            search(panel, Hybrid, "https://github.com/umutkocak browser", window, cx);
        }),
        hybrid("find-here", |panel, window, cx| {
            search(panel, Hybrid, "", window, cx);
            panel.demo_folder("Snippets", cx);
            panel.demo_search("link yesterday", window, cx);
        }),
        hybrid("find-menu", |panel, window, cx| {
            search(panel, Hybrid, "link yesterday", window, cx);
            panel.demo_actions(window, cx);
        }),
        hybrid("find-close", |panel, window, cx| search(panel, Hybrid, "invocie", window, cx)),
        hybrid("find-close-words", |panel, window, cx| search(panel, Hybrid, "breaf", window, cx)),
        hybrid("find-around", |panel, window, cx| around(panel, Hybrid, window, cx)),
        compact("find-compact-offer", |panel, window, cx| search(panel, Compact, "browser", window, cx)),
        compact("find-compact-understood", |panel, window, cx| {
            search(panel, Compact, "link yesterday", window, cx);
        }),
        compact("find-compact-taken", |panel, window, cx| {
            search(panel, Compact, "link yesterday browser", window, cx);
            panel.demo_take(window, cx);
        }),
        compact("find-compact-taken-one", |panel, window, cx| {
            search(panel, Compact, "yesterday milk", window, cx);
            panel.demo_take(window, cx);
        }),
        compact("find-compact-turkish", |panel, window, cx| {
            search(panel, Compact, "dun kopyaladigim linkler", window, cx);
        }),
        compact("find-compact-missed", |panel, window, cx| {
            search(panel, Compact, "colors last month", window, cx);
        }),
        compact("find-compact-close-next", |panel, window, cx| {
            search(panel, Compact, "breaf", window, cx);
            panel.demo_give_back(window, cx);
        }),
        compact("find-compact-close", |panel, window, cx| search(panel, Compact, "breaf", window, cx)),
        compact("find-compact-around", |panel, window, cx| around(panel, Compact, window, cx)),
    ]
}
