//! Small building blocks every view shares.

mod button;
pub mod cut;
mod focus;
pub mod form;
pub mod icon;
mod keys;
pub mod lens;
pub mod menu;
pub mod motion;
mod overlay;
pub mod pane;
mod pointer;
mod segmented;
mod select;
pub mod spring;
mod switch;
mod tile;
mod tooltip;

pub use button::{Button, IconButton};
pub use focus::{SLIDE, focus_place, focus_ring, focus_stop};
pub use icon::Icon;
pub use keys::{BACKSPACE, ENTER, KeyHint, key, key_cap, key_caps, shortcut_label};
pub use overlay::{HasOverlay, Overlay};
pub use pointer::forget_pointer;
pub use segmented::Segmented;
pub use select::Select;
pub use switch::Switch;
pub use tile::{Swatch, TILE_CORNER, Tile, tiles};
pub use tooltip::Tooltip;

use gpui::{AnyWindowHandle, App, ClickEvent, Div, Styled, div, px};

use crate::theme::Theme;

/// A picture of 256 by 256 pixels.
pub const LOGO: &[u8] = include_bytes!("../../assets/app/copyard-256.png");

/// Children side by side, vertically centred.
pub fn row() -> Div {
    div().flex().items_center()
}

/// Children below each other.
pub fn column() -> Div {
    div().flex().flex_col()
}

/// Marks something that has news.
pub fn news_dot(theme: &Theme) -> Div {
    div().size(px(7.)).flex_none().rounded_full().bg(theme.pin)
}

/// The second half of a double click. The first one has done everything by then, and something
/// else can be in its place.
pub fn is_second(click: &ClickEvent) -> bool {
    click.click_count() > 1
}

/// The window of Copyard that has the keyboard. Asks every window, because `active_window` knows no
/// panels on macOS.
pub fn window_with_keys(cx: &mut App) -> Option<AnyWindowHandle> {
    let mut windows = cx.windows().into_iter();
    windows.find(|window| window.update(cx, |_, window, _| window.is_window_active()).unwrap_or(false))
}

/// The interface font. On a Mac it is the one of the system. Elsewhere it is Inter, which looks much like
/// it and comes with Copyard, so that Copyard looks the same on all devices of somebody.
pub const FONT: &str = if cfg!(target_os = "macos") { ".AppleSystemUIFont" } else { "Inter" };

/// Makes [`FONT`] known. `tools/fonts` cuts these files out of the whole font.
pub fn load_fonts(cx: &App) {
    #[cfg(not(target_os = "macos"))]
    {
        use std::borrow::Cow;

        let fonts: [&[u8]; 4] = [
            include_bytes!("../../assets/fonts/Inter-Regular.ttf"),
            include_bytes!("../../assets/fonts/Inter-Medium.ttf"),
            include_bytes!("../../assets/fonts/Inter-SemiBold.ttf"),
            include_bytes!("../../assets/fonts/Inter-Bold.ttf"),
        ];
        if let Err(error) = cx.text_system().add_fonts(fonts.map(Cow::Borrowed).into()) {
            log::warn!("the font was not loaded: {error}");
        }
    }
    #[cfg(target_os = "macos")]
    let _ = cx;
}

/// For code and anything where every character counts.
pub const MONO: &str = if cfg!(windows) {
    "Cascadia Mono"
} else if cfg!(target_os = "macos") {
    "Menlo"
} else {
    "DejaVu Sans Mono"
};
