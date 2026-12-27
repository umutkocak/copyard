//! Native treatment of Copyard's own windows: where they go, how they appear, and the
//! glass behind them.
//!
//! All sizes and positions here are in physical pixels, with the origin at the top left
//! of the main screen, whatever the platform itself counts in.

use raw_window_handle::HasWindowHandle;

use crate::Result;

#[cfg(windows)]
mod glass;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
pub(crate) mod native;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
pub(crate) mod native;
#[cfg(windows)]
#[path = "windows.rs"]
pub(crate) mod native;
#[cfg(target_os = "macos")]
pub(crate) mod points;
#[cfg(any(windows, target_os = "macos"))]
mod shadow;
#[cfg(target_os = "linux")]
mod shape;
mod touch;

pub use touch::{TouchArea, take_second_click};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Frame {
    pub fn right(&self) -> i32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> i32 {
        self.y + self.height
    }

    pub fn contains(&self, (x, y): (i32, i32)) -> bool {
        (self.x..self.right()).contains(&x) && (self.y..self.bottom()).contains(&y)
    }

    /// The part that lies in both.
    pub fn overlap(self, other: Frame) -> Option<Frame> {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let (width, height) = (self.right().min(other.right()) - x, self.bottom().min(other.bottom()) - y);
        (width > 0 && height > 0).then_some(Frame { x, y, width, height })
    }

    /// Moves the frame so it lies inside `area`. When it is too large, its top left
    /// corner wins.
    pub fn inside(mut self, area: Frame) -> Frame {
        self.x = self.x.min(area.right() - self.width).max(area.x);
        self.y = self.y.min(area.bottom() - self.height).max(area.y);
        self
    }
}

/// The screen the pointer is on, or the main one when nobody says where the pointer is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    /// Missing in a Wayland session while the pointer is over another app.
    pub pointer: Option<(i32, i32)>,
    pub bounds: Frame,
    /// The part without task bar, dock and menu bar.
    pub work_area: Frame,
    /// Physical pixels per logical pixel.
    pub scale: f32,
    /// Width and height of the camera housing at the top centre, on MacBooks that have one.
    pub notch: Option<(i32, i32)>,
}

/// `None` when the system does not say.
pub fn pointer_screen() -> Option<Screen> {
    native::pointer_screen()
}

/// Whether this session can show windows of Copyard. The error says what is missing.
pub fn check_session() -> Result<()> {
    #[cfg(target_os = "linux")]
    native::check_session()?;
    Ok(())
}

/// See [`Screen::pointer`].
pub fn pointer() -> Option<(i32, i32)> {
    pointer_screen()?.pointer
}

/// Whether the key press that is being handled only comes from holding the key down. `None` where
/// the system tells when the key is let go. macOS does not while Cmd is held.
pub fn is_key_repeated() -> Option<bool> {
    #[cfg(target_os = "macos")]
    return native::is_key_repeated();
    #[cfg(not(target_os = "macos"))]
    None
}

/// The accent colour the user chose in the system settings, as red, green and blue.
pub fn accent_color() -> Option<[u8; 3]> {
    native::accent_color()
}

/// Colours the line that the system draws around a window with a title bar, in red, green and blue.
/// Only Windows 11 lets an app do that.
#[cfg_attr(not(windows), expect(unused_variables))]
pub fn set_edge(window: &impl HasWindowHandle, color: [u8; 3]) {
    #[cfg(windows)]
    if let Some(window) = Native::new(window, 1.) {
        window.0.set_edge(color);
    }
}

/// Whether the system can leave a window out of shared screens.
/// See [`Native::hide_in_captures`].
pub const CAN_HIDE_IN_CAPTURES: bool = cfg!(windows);

/// Whether the system lays a shadow around a card. See [`Native::make_card`].
pub const CARDS_HAVE_SHADOWS: bool = cfg!(any(windows, target_os = "macos"));

/// Whether the system can blur what is behind a window. See [`Glass`].
pub const CAN_HAVE_GLASS: bool = cfg!(any(windows, target_os = "macos"));

/// Whether the desktop mixes see-through windows with what lies behind them. On an X server only a
/// compositor does that, and it can come and go. Without one, whatever is see-through is black.
#[cfg(target_os = "linux")]
pub fn can_see_through() -> bool {
    native::can_see_through()
}

/// Whether the desktop mixes see-through windows with what lies behind them.
#[cfg(not(target_os = "linux"))]
pub fn can_see_through() -> bool {
    true
}

/// Whether nobody sees a window that is opened hidden. With X11 each one is shown for a moment
/// before it can be hidden.
pub const CAN_BEGIN_HIDDEN: bool = cfg!(not(target_os = "linux"));

/// One of Copyard's own windows. Use it only on the thread that made the window, and not
/// while the interface library is busy with that window.
#[derive(Clone, Copy)]
pub struct Native(pub(crate) native::Handle);

impl Native {
    /// `None` when the window has no native handle this platform knows. `scale` is physical pixels
    /// per logical pixel, as the interface library counts them for this window.
    pub fn new(window: &impl HasWindowHandle, scale: f32) -> Option<Native> {
        native::Handle::new(window.window_handle().ok()?.as_raw(), scale).map(Native)
    }

    /// Removes frame, title bar and system shadow, and keeps the window out of the task
    /// bar and the window switcher.
    pub fn make_panel(&self) {
        self.0.make_panel();
    }

    /// The window never takes the keyboard, not even when it is clicked.
    pub fn make_passive(&self) {
        self.0.make_passive();
    }

    /// A card that lies on top of everything: without a frame, with the shadow and the small
    /// round corners of the system where it has them, and never with the keyboard.
    pub fn make_card(&self) {
        self.0.make_card();
    }

    /// A window that covers a whole screen with everything on it for a moment, and that can have the
    /// keyboard. Nothing may move it or change its size.
    pub fn make_cover(&self) {
        self.0.make_cover();
    }

    /// Right before a cover is closed. Where no window manager knows it, nobody else can tell which
    /// window had the keyboard before.
    pub fn give_back_keyboard(&self) {
        self.0.give_back_keyboard();
    }

    /// Lets what is behind the window shine through, from 0 to 1.
    pub fn set_opacity(&self, opacity: f32) {
        self.0.set_opacity(opacity);
    }

    /// Leaves the window out of shared screens, recordings and screenshots, while the user still
    /// sees it. Does nothing where [`CAN_HIDE_IN_CAPTURES`] is `false`.
    pub fn hide_in_captures(&self, on: bool) {
        self.0.hide_in_captures(on);
    }

    /// Cuts the window down to these panes, in physical pixels of the window, or makes it whole
    /// again. Whatever lies outside is gone, for the eyes and for the pointer. Cheap enough to call
    /// for every frame, and only there for desktops where [`can_see_through`] is `false`.
    #[cfg_attr(not(target_os = "linux"), expect(unused_variables))]
    pub fn cut_out(&self, panes: Option<&[Pane]>) {
        #[cfg(target_os = "linux")]
        self.0.cut_out(panes);
    }

    /// Moves and resizes without showing or activating.
    pub fn place(&self, frame: Frame) {
        self.0.place(frame);
    }

    pub fn frame(&self) -> Frame {
        self.0.frame()
    }

    /// Draws the window right now, also while it is hidden. When it is shown afterwards,
    /// nobody sees the picture from the last time.
    pub fn draw(&self) {
        self.0.draw();
    }

    pub fn show(&self, focus: bool) {
        self.0.show(focus);
    }

    pub fn hide(&self) {
        self.0.hide();
    }

    /// Tells the window that the mouse button came up. It does not notice that by itself after
    /// something was dragged out of it.
    pub fn let_go_of_mouse(&self) {
        self.0.let_go_of_mouse();
    }

    pub fn is_visible(&self) -> bool {
        self.0.is_visible()
    }

    /// Whether the window only has to do without keys for a moment. On X11 all keys go to whoever
    /// waits for a shortcut, from the moment it is pressed until it is released.
    pub fn is_interrupted(&self) -> bool {
        self.0.is_interrupted()
    }

    pub fn set_always_on_top(&self, on: bool) {
        self.0.set_always_on_top(on);
    }
}

/// A rounded piece of glass, relative to the window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pane {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub radius: f32,
}

/// Whether the system has Liquid Glass of its own, which draws its light itself.
pub fn has_liquid_glass() -> bool {
    #[cfg(target_os = "macos")]
    return native::has_liquid_glass();
    #[cfg(not(target_os = "macos"))]
    false
}

/// Blurred glass with a soft shadow behind parts of a transparent window. It lies below
/// everything the window draws itself.
pub struct Glass {
    #[cfg(windows)]
    inner: glass::Glass,
    #[cfg(not(windows))]
    inner: native::Glass,
    liquid: bool,
}

impl Glass {
    /// `None` when the system cannot blur, or the user turned transparency off. The window
    /// then has to draw solid surfaces.
    ///
    /// `liquid` asks for the Liquid Glass of the system. Where there is none, the glass is the usual
    /// one, and what makes it look liquid is drawn on top of it.
    pub fn new(window: &Native, liquid: bool) -> Option<Glass> {
        #[cfg(windows)]
        let inner = glass::Glass::new(window.0)?;
        #[cfg(not(windows))]
        let inner = native::Glass::new(window.0, liquid)?;
        Some(Glass { inner, liquid })
    }

    /// Whether it was asked to be liquid.
    pub fn is_liquid(&self) -> bool {
        self.liquid
    }

    /// Moves the panes, and adds or removes some when their number changed. Cheap enough to
    /// call for every frame. `scale` is physical pixels per logical pixel, for the shadows.
    pub fn set_panes(&self, panes: &[Pane], dark: bool, scale: f32) {
        self.inner.set_panes(panes, dark, scale);
    }

    /// Fades glass and shadows, from 0 to 1.
    pub fn set_opacity(&self, opacity: f32) {
        self.inner.set_opacity(opacity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Frame = Frame { x: 0, y: 0, width: 1000, height: 800 };

    #[test]
    fn frame_that_fits_stays() {
        let frame = Frame { x: 100, y: 50, width: 300, height: 400 };
        assert_eq!(frame.inside(AREA), frame);
    }

    #[test]
    fn frame_moves_away_from_the_edges() {
        let frame = Frame { x: 900, y: 700, width: 300, height: 400 };
        assert_eq!(frame.inside(AREA), Frame { x: 700, y: 400, ..frame });
        let left_screen = Frame { x: -1920, y: 0, width: 1920, height: 1080 };
        assert_eq!(
            Frame { x: -2000, y: -20, width: 300, height: 400 }.inside(left_screen),
            Frame { x: -1920, y: 0, width: 300, height: 400 }
        );
    }

    #[test]
    fn frames_overlap_where_both_are() {
        let frame = Frame { x: 900, y: 700, width: 300, height: 400 };
        assert_eq!(frame.overlap(AREA), Some(Frame { x: 900, y: 700, width: 100, height: 100 }));
        assert_eq!(Frame { x: 1000, ..frame }.overlap(AREA), None);
        assert!(AREA.contains((999, 0)) && !AREA.contains((1000, 0)) && !AREA.contains((0, -1)));
    }

    #[test]
    fn frame_larger_than_the_screen_keeps_its_corner() {
        let frame = Frame { x: 20, y: 20, width: 2000, height: 900 };
        assert_eq!(frame.inside(AREA), Frame { x: 0, y: 0, ..frame });
    }
}
