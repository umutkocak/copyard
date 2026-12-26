//! Pictures of clips that stay on the screen.

use copyard_core::settings::Settings;
use gpui::App;

use super::{HasPanes, Scene};
use crate::{floating::demo::Desk, shot::demo::SIZE};

impl HasPanes for Desk {
    fn panes(&self) -> String {
        "[]".into()
    }

    fn is_loading(&self, _: &App) -> bool {
        false
    }
}

pub fn scenes() -> Vec<Scene<Desk>> {
    let plain: fn(&mut Settings) = |_| {};
    let scene = |name, prepare| Scene { name, size: SIZE, settings: plain, prepare };
    vec![
        scene("floating", |desk, window, cx| {
            desk.add(Some("pub fn open"), (760., 90.), 1., window, cx);
            desk.add(Some("Galata Tower"), (150., 560.), 1., window, cx);
            desk.add(Some("#0F7B5C"), (880., 470.), 1., window, cx);
            desk.add(None, (180., 120.), 0.6, window, cx);
            desk.hover(cx);
        }),
        scene("floating-text", |desk, window, cx| {
            desk.add(None, (700., 380.), 0.35, window, cx);
            desk.add(Some("Can you send"), (120., 120.), 1.6, window, cx);
            desk.add(Some("#0F7B5C"), (120., 480.), 0.5, window, cx);
            desk.add(Some("pub fn open"), (620., 90.), 1., window, cx);
            desk.hover(cx);
        }),
    ]
}
