//! The window of the island. It is made once, lies hidden most of the time, never takes the
//! keyboard, and lets every click through that does not hit the island itself.

use std::{rc::Rc, time::Duration};

use copyard_platform::window::{Frame, Native, Pane, Screen, TouchArea};
use gpui::{
    App, AsyncApp, Bounds, Context, Task, WeakEntity, WindowBackgroundAppearance, WindowBounds, WindowHandle,
    WindowKind, WindowOptions, px, size,
};

use super::{
    Island,
    place::{Place, Shape},
};
use crate::{shot, ui::cut::Cut};

/// A click that was on its way when the island came still reaches the app below.
const TAKES_POINTER_AFTER: Duration = Duration::from_millis(220);

#[derive(Default)]
pub struct IslandWindow {
    is_opening: bool,
    /// Whether it is shown, or will be in a moment.
    pub is_visible: bool,
    open: Option<Open>,
    /// The screen it is on right now, and how large its pixels are.
    screen: Option<Screen>,
    /// Shows the window, and later lets it take the pointer.
    task: Option<Task<()>>,
    pub cut: Cut,
}

#[derive(Clone)]
struct Open {
    handle: WindowHandle<Island>,
    native: Native,
    /// `None` where the interface library sets the area itself.
    touch: Option<Rc<TouchArea>>,
}

impl IslandWindow {
    /// Whether the island has to appear in another place than where it is.
    pub fn moves_to(&self, screen: Option<&Screen>, place: &Place) -> bool {
        match (&self.screen, screen) {
            (Some(before), Some(now)) => place.frame(before) != place.frame(now),
            _ => false,
        }
    }
}

impl Island {
    /// Makes the hidden window, if there is none yet.
    pub(super) fn open_window(&mut self, cx: &mut Context<Self>) {
        let is_there = self.window.open.as_ref().is_some_and(|open| open.exists(cx));
        if !self.clock.is_running() || self.window.is_opening || is_there {
            return;
        }
        self.window.is_opening = true;
        let island = cx.entity();
        let (width, height) = Place::default().window_size();
        let opened = cx.open_window(options(width, height), move |window, cx| {
            // Some programs ask every window to close. This one is needed again.
            window.on_window_should_close(cx, |_, _| false);
            island
        });
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let handle = match opened.await {
                Ok(handle) => handle,
                Err(error) => return log::error!("the island could not be opened: {error}"),
            };
            let window = handle.update(cx, |_, window, _| {
                (Native::new(window, window.scale_factor()), TouchArea::new(window))
            });
            let Ok((Some(native), touch)) = window else { return };
            let hidden =
                this.read_with(cx, |this, cx| this.model.read(cx).settings().panel.hidden_in_captures);
            // Outside of the update above: the window answers these calls right away.
            native.make_panel();
            native.make_passive();
            native.hide_in_captures(hidden.unwrap_or_default());
            native.set_always_on_top(true);
            let open = Open { handle, native, touch: touch.map(Rc::new) };
            open.set_touch_area(None, 1., cx);
            let _ = this.update(cx, |this, cx| {
                this.window.is_opening = false;
                this.window.open = Some(open);
                // Something happened meanwhile, and now it can be seen.
                if let Some(face) = this.face.take() {
                    this.motion = super::Motion::new(this.motion.place());
                    let color = this.cloth.1;
                    this.show(face, color, cx);
                }
            });
        })
        .detach();
    }

    pub fn native(&self) -> Option<Native> {
        self.window.open.as_ref().map(|open| open.native)
    }

    /// Brings the window to the screen the user is on. During a screenshot it has to wait.
    pub(super) fn appear(&mut self, screen: Option<Screen>, cx: &mut Context<Self>) {
        self.window.screen = screen;
        self.window.is_visible = !shot::is_open(cx);
        if !self.window.is_visible {
            return;
        }
        let open = self.window.open.clone().filter(|open| open.exists(cx));
        let Some(open) = open else { return self.open_window(cx) };
        self.window.cut.ask_again();
        let frame = screen.as_ref().map(|screen| self.motion.place().frame(screen));
        self.window.task = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            show(open.native, frame);
            cx.background_executor().timer(TAKES_POINTER_AFTER).await;
            let _ = this.update(cx, |this, cx| this.take_pointer(cx));
        }));
    }

    pub(super) fn disappear(&mut self, cx: &mut Context<Self>) {
        self.window.is_visible = false;
        self.window.task = None;
        let Some(open) = self.window.open.clone() else { return };
        cx.spawn(async move |_, _| open.native.hide()).detach();
    }

    /// Hides the window before the screens are captured. What the island shows stays the same.
    /// Returns whether it could be seen until now.
    pub fn make_way(&mut self, cx: &mut Context<Self>) -> bool {
        let was_visible = self.window.is_visible;
        self.on_pointer(false, cx);
        self.let_go(cx);
        self.disappear(cx);
        was_visible
    }

    /// The screens are free again, so whatever the island still has to show can be seen.
    pub(super) fn come_back(&mut self, cx: &mut Context<Self>) {
        if !shot::is_open(cx) && !self.window.is_visible && self.motion.is_shown() {
            self.appear(self.window.screen, cx);
            self.message_seen(cx);
        }
    }

    /// The island takes the pointer where it will be in a moment, and nowhere else.
    pub(super) fn take_pointer(&mut self, cx: &mut Context<Self>) {
        self.set_touch_area(self.rest_shape(), cx);
    }

    /// Clicks go through from now on.
    pub(super) fn let_go(&mut self, cx: &mut Context<Self>) {
        self.window.task = None;
        self.set_touch_area(None, cx);
    }

    fn set_touch_area(&mut self, shape: Option<Shape>, cx: &mut Context<Self>) {
        let Some(open) = self.window.open.clone() else { return };
        let scale = self.window.screen.map_or(1., |screen| screen.scale);
        // The window answers with messages of its own, which must not arrive while the
        // interface is in the middle of an update.
        cx.spawn(async move |_, cx: &mut AsyncApp| open.set_touch_area(shape, scale, cx)).detach();
    }
}

impl Open {
    /// Nothing closes the window, but the system has the last word.
    fn exists(&self, cx: &App) -> bool {
        cx.windows().contains(&self.handle.into())
    }

    fn set_touch_area(&self, shape: Option<Shape>, scale: f32, cx: &mut AsyncApp) {
        if let Some(touch) = &self.touch {
            let panes: Vec<Pane> = shape.iter().map(|shape| shape.pane(scale)).collect();
            return touch.set(&panes);
        }
        // On Wayland. A surface there counts in logical pixels.
        let areas: Vec<_> = shape.iter().map(Shape::bounds).collect();
        let _ = self.handle.update(cx, |_, window, _| window.set_input_region(Some(&areas)));
    }
}

fn show(native: Native, frame: Option<Frame>) {
    if let Some(frame) = frame {
        native.place(frame);
        // On a screen with another scale the window changes its size by itself.
        if native.frame() != frame {
            native.place(frame);
        }
    }
    native.show(false);
    native.set_always_on_top(true);
}

fn options(width: f32, height: f32) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            gpui::Point::default(),
            size(px(width), px(height)),
        ))),
        titlebar: None,
        focus: false,
        show: false,
        kind: WindowKind::PopUp,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        // It moves, but it is never the active window.
        inactive_frame_interval: None,
        ..Default::default()
    }
}
