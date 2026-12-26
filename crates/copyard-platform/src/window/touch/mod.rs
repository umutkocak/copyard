//! Lets clicks through a window except where something is drawn on it, and keeps those back that
//! were meant for a window that has just closed.

use std::cell::OnceCell;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::Pane;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod native;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod native;
#[cfg(windows)]
#[path = "windows.rs"]
mod native;

/// The parts of a window that take the pointer. Everywhere else the pointer reaches the
/// window below, also one of another app.
///
/// Use it on the thread that made the window. Nothing runs while the pointer is elsewhere.
pub struct TouchArea {
    window: RawWindowHandle,
    touch: OnceCell<Option<native::Touch>>,
}

impl TouchArea {
    /// Changes nothing yet. `None` when the system has no such area for this window.
    pub fn new(window: &impl HasWindowHandle) -> Option<TouchArea> {
        let window = window.window_handle().ok()?.as_raw();
        native::knows(&window).then(|| TouchArea { window, touch: OnceCell::new() })
    }

    /// From now on the window takes the pointer inside these panes and nowhere else. They are
    /// in physical pixels of the window. Call it again after the window was moved, and never
    /// while the interface library is busy with the window.
    pub fn set(&self, panes: &[Pane]) {
        if let Some(touch) = self.touch.get_or_init(|| native::Touch::new(self.window)) {
            touch.set(panes);
        }
    }
}

/// Takes the second click of a double click here, when the first one has closed a window of
/// Copyard. It would land in the app behind that window otherwise.
///
/// Use it on the thread of the interface. Not available on macOS and Linux yet.
pub fn take_second_click(place: (i32, i32)) {
    native::take_second_click(place);
}

impl Pane {
    /// Whether a point of the window lies on this pane, its round corners included.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        let radius = self.radius.min(self.width / 2.).min(self.height / 2.).max(0.);
        // How far the point is outside of the pane without its rounded border.
        let beyond =
            |at: f32, from: f32, size: f32| (from + radius - at).max(at - (from + size - radius)).max(0.);
        let is_inside =
            (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y);
        is_inside && beyond(x, self.x, self.width).hypot(beyond(y, self.y, self.height)) <= radius.max(0.001)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pane_ends_at_its_round_corners() {
        let pill = Pane { x: 100., y: 10., width: 200., height: 40., radius: 20. };
        assert!(pill.contains(200., 30.) && pill.contains(101., 30.) && pill.contains(299., 30.));
        assert!(!pill.contains(101., 11.) && !pill.contains(299., 49.));
        assert!(!pill.contains(99., 30.) && !pill.contains(200., 51.));
        let square = Pane { radius: 0., ..pill };
        assert!(square.contains(100., 10.) && !square.contains(300., 10.));
        // A radius that is too large is the largest possible one.
        assert!(Pane { radius: 500., ..pill }.contains(101., 30.));
    }
}
