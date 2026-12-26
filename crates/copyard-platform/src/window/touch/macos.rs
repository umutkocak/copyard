//! macOS can let the pointer through a whole window or not at all. While there are panes, the
//! system reports every movement of the pointer, and the window is switched when it comes onto
//! a pane or leaves it. Without panes nothing is reported.

use std::{
    cell::RefCell,
    ptr::NonNull,
    rc::{Rc, Weak},
};

use block2::RcBlock;
use objc2::{rc::Retained, runtime::AnyObject};
use objc2_app_kit::{NSEvent, NSEventMask, NSView, NSWindow};
use raw_window_handle::RawWindowHandle;

use super::Pane;

pub fn knows(window: &RawWindowHandle) -> bool {
    matches!(window, RawWindowHandle::AppKit(_))
}

pub struct Touch {
    state: Rc<State>,
    /// What reports the movements, inside of Copyard and in other apps.
    monitors: RefCell<Vec<Retained<AnyObject>>>,
}

struct State {
    window: Retained<NSWindow>,
    panes: RefCell<Vec<Pane>>,
}

impl Touch {
    pub fn new(handle: RawWindowHandle) -> Option<Touch> {
        let RawWindowHandle::AppKit(handle) = handle else { return None };
        // SAFETY: The handle holds the view of a window that is alive.
        let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
        let window = view.window()?;
        window.setIgnoresMouseEvents(true);
        let state = State { window, panes: RefCell::default() };
        Some(Touch { state: Rc::new(state), monitors: RefCell::default() })
    }

    pub fn set(&self, panes: &[Pane]) {
        self.state.panes.replace(panes.to_vec());
        self.state.follow_pointer();
        if panes.is_empty() {
            self.stop();
        } else if self.monitors.borrow().is_empty() {
            self.start();
        }
    }

    fn start(&self) {
        let moves = NSEventMask::MouseMoved | NSEventMask::LeftMouseUp;
        let state = Rc::downgrade(&self.state);
        let elsewhere = RcBlock::new(move |_: NonNull<NSEvent>| follow(&state));
        let state = Rc::downgrade(&self.state);
        let here = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
            follow(&state);
            // The window still gets this event, so nothing on it stays highlighted.
            event.as_ptr()
        });
        // SAFETY: The second block returns the event it was given.
        let monitors = unsafe {
            [
                NSEvent::addGlobalMonitorForEventsMatchingMask_handler(moves, &elsewhere),
                NSEvent::addLocalMonitorForEventsMatchingMask_handler(moves, &here),
            ]
        };
        self.monitors.borrow_mut().extend(monitors.into_iter().flatten());
    }

    fn stop(&self) {
        for monitor in self.monitors.take() {
            // SAFETY: It came from one of the two calls above and is removed once.
            unsafe { NSEvent::removeMonitor(&monitor) };
        }
    }
}

impl Drop for Touch {
    fn drop(&mut self) {
        self.stop();
    }
}

pub fn take_second_click(_: (i32, i32)) {}

fn follow(state: &Weak<State>) {
    if let Some(state) = state.upgrade() {
        state.follow_pointer();
    }
}

impl State {
    /// Lets the window take the pointer while it is on a pane.
    fn follow_pointer(&self) {
        // While a button is held, the pointer may go anywhere and come back. Only a window that has
        // no panes any more lets go of it at once.
        if NSEvent::pressedMouseButtons() != 0 && !self.panes.borrow().is_empty() {
            return;
        }
        // Counted from the bottom left of the main screen, as the frame is.
        let (pointer, frame) = (NSEvent::mouseLocation(), self.window.frame());
        let scale = self.window.backingScaleFactor();
        let x = (pointer.x - frame.origin.x) * scale;
        let y = (frame.origin.y + frame.size.height - pointer.y) * scale;
        let is_on_pane = self.panes.borrow().iter().any(|pane| pane.contains(x as f32, y as f32));
        if self.window.ignoresMouseEvents() == is_on_pane {
            self.window.setIgnoresMouseEvents(!is_on_pane);
        }
    }
}
