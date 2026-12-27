//! Copyard's windows on macOS.
//!
//! GPUI makes panels that can have the keyboard while the app in front stays the active one, which
//! is what pasting needs. Everything else that its panels bring along is taken away here: the
//! title bar, the movements of the system, and that they go away with an app that is not active.

use std::{
    mem,
    sync::Once,
    time::{Duration, Instant},
};

use dispatch2::{DispatchQueue, DispatchTime};
use objc2::{
    MainThreadMarker,
    rc::Retained,
    runtime::{AnyClass, Bool, Imp, NSObjectProtocol, Sel},
    sel,
};
use objc2_app_kit::{
    NSApplication, NSColor, NSColorSpace, NSEvent, NSEventModifierFlags, NSEventType, NSNormalWindowLevel,
    NSPanel, NSPopUpMenuWindowLevel, NSScreen, NSView, NSWindow, NSWindowAnimationBehavior,
    NSWindowCollectionBehavior, NSWindowOcclusionState, NSWindowStyleMask,
};
use objc2_foundation::{NSArray, NSPoint, NSRect, NSSize};
use objc2_quartz_core::CATransaction;
use raw_window_handle::RawWindowHandle;

use super::{
    Frame, Screen,
    points::{self, Area, Desktop, Display},
};

#[path = "macos/glass.rs"]
mod glass;

pub use glass::{Glass, has_liquid_glass};

/// The radius of the small corners of a card, in points.
const CORNER: f64 = 10.0;

/// How far apart the frames are that are drawn from here after a window was shown, in nanoseconds,
/// and for how long that goes on at most.
const FRAME: i64 = 8_000_000;
const OPENING: Duration = Duration::from_millis(300);

/// The number of a window. The app also asks for things after a window is gone. A number then finds
/// nothing, where a pointer would lead into freed memory.
#[derive(Clone, Copy)]
pub struct Handle(isize);

impl Handle {
    pub fn new(handle: RawWindowHandle, _: f32) -> Option<Handle> {
        let (RawWindowHandle::AppKit(handle), Some(_)) = (handle, MainThreadMarker::new()) else {
            return None;
        };
        // SAFETY: The handle holds the view of a window that is alive.
        let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
        // GPUI has its windows made at once and not when they are first shown, so even a hidden one
        // has a number.
        Some(view.window()?.windowNumber()).filter(|number| *number > 0).map(Handle)
    }

    /// `None` when the window is gone, and on every thread but the one that has the windows.
    fn window(self) -> Option<Retained<NSWindow>> {
        let app = NSApplication::sharedApplication(MainThreadMarker::new()?);
        // Apple only promises of the list that hidden windows are in it.
        let in_list = || app.windows().iter().find(|window| window.windowNumber() == self.0);
        app.windowWithWindowNumber(self.0).or_else(in_list)
    }

    pub fn make_panel(self) {
        let Some(window) = self.window() else { return };
        // Without a title bar the system also leaves the corners and the place of the window alone.
        // That the panel does not make Copyard the active app was settled when it was made. The
        // window server does not hear of a change, so this only keeps what is there.
        window.setStyleMask(NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel);
        debug_assert_eq!(window.windowNumber(), self.0, "the window cannot be found any more");
        // The change made another view the one that hears the keys.
        if let Some(view) = gpui_view(&window) {
            window.makeFirstResponder(Some(&view));
        }
        window.setHasShadow(false);
        // The system may still move it: it brings a card back when the screen of that card is taken
        // away, but not one that cannot be moved at all.
        window.setMovableByWindowBackground(false);
        // The system would move the window on top of our own movement.
        window.setAnimationBehavior(NSWindowAnimationBehavior::None);
        // Panels hide while their app is not active, which Copyard rarely is, and all windows do when
        // the user hides the other apps.
        window.setHidesOnDeactivate(false);
        window.setCanHide(false);
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::Transient
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
    }

    pub fn make_passive(self) {
        let panel = self.window().and_then(|window| window.downcast::<NSPanel>().ok());
        if let Some(panel) = panel {
            // Now a click only asks for the keyboard if it hits something to write in, and GPUI's
            // view does not say that it is.
            panel.setBecomesKeyOnlyIfNeeded(true);
            let_panels_refuse_keyboard();
        }
    }

    pub fn make_card(self) {
        self.make_panel();
        self.make_passive();
        let Some(window) = self.window() else { return };
        // GPUI lays black below the picture, which would show in the corners.
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setHasShadow(true);
        let Some(content) = window.contentView() else { return };
        content.setWantsLayer(true);
        if let Some(layer) = content.layer() {
            layer.setCornerRadius(CORNER);
            layer.setMasksToBounds(true);
        }
    }

    /// Copyard's panels lie above the menu bar already, and only covers of its own come later.
    pub fn make_cover(self) {
        self.make_panel();
    }

    /// The app in front was active all the time.
    pub fn give_back_keyboard(self) {}

    pub fn set_opacity(self, opacity: f32) {
        if let Some(window) = self.window() {
            window.setAlphaValue(opacity.clamp(0.0, 1.0).into());
        }
    }

    /// Newer versions of macOS capture every window, whatever it asks for.
    pub fn hide_in_captures(self, _: bool) {}

    pub fn place(self, frame: Frame) {
        if let (Some(window), Some(screens)) = (self.window(), Screens::now()) {
            window.setFrame_display(screens.rect(frame), false);
            follow_scale(&window);
            renew_shadow(&window);
        }
    }

    pub fn frame(self) -> Frame {
        match (self.window(), Screens::now()) {
            (Some(window), Some(screens)) => screens.frame(window.frame()),
            _ => Frame::default(),
        }
    }

    /// Nothing asks a hidden window for a picture, but GPUI also draws when its layer has to show
    /// something new, and a layer does not mind being hidden.
    pub fn draw(self) {
        let view = self.window().and_then(|window| gpui_view(&window));
        let Some(layer) = view.and_then(|view| view.layer()) else { return };
        layer.setNeedsDisplay();
        layer.displayIfNeeded();
        // The picture is handed over together with everything else that changed. By itself that
        // waits until the main loop goes on, which may be after the window is shown.
        CATransaction::flush();
    }

    pub fn show(self, focus: bool) {
        let Some(window) = self.window() else { return };
        // Also while another app is the active one, which is nearly always so.
        window.orderFrontRegardless();
        if focus {
            window.makeKeyWindow();
        }
        renew_shadow(&window);
        self.keep_drawing(Instant::now() + OPENING);
    }

    /// GPUI only draws windows that are visible, and the system says a moment later that this one
    /// is. Whatever moves while it opens would stand still until then.
    fn keep_drawing(self, end: Instant) {
        let waits = |window: Retained<NSWindow>| {
            window.isVisible() && !window.occlusionState().contains(NSWindowOcclusionState::Visible)
        };
        if Instant::now() < end && self.window().is_some_and(waits) {
            // The time runs from one frame to the next, and not only between them.
            let again = move || {
                self.keep_drawing(end);
                self.draw();
            };
            let _ = DispatchQueue::main().after(DispatchTime::NOW.time(FRAME), again);
        }
    }

    /// The app in front was active all the time, so it has the keyboard again.
    pub fn hide(self) {
        if let Some(window) = self.window() {
            window.orderOut(None);
        }
    }

    pub fn let_go_of_mouse(self) {
        let Some(window) = self.window() else { return };
        let Some(view) = gpui_view(&window) else { return };
        // One point left of the window and one above it, so that nothing is clicked. Without the
        // keys that are held: for GPUI, Control makes it the other button.
        let outside = NSPoint::new(-1.0, window.frame().size.height + 1.0);
        let released = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            NSEventType::LeftMouseUp,
            outside,
            NSEventModifierFlags::empty(),
            0.0,
            self.0,
            None,
            0,
            1,
            0.0,
        );
        if let Some(released) = released {
            view.mouseUp(&released);
        }
    }

    pub fn is_interrupted(self) -> bool {
        false
    }

    pub fn is_visible(self) -> bool {
        self.window().is_some_and(|window| window.isVisible())
    }

    pub fn set_always_on_top(self, on: bool) {
        if let Some(window) = self.window() {
            // Above the menu bar as well, because the island lies on it.
            window.setLevel(if on { NSPopUpMenuWindowLevel } else { NSNormalWindowLevel });
        }
    }
}

/// The view that GPUI draws in and that hears of the keys and the mouse. The glass lies below it.
fn gpui_view(window: &NSWindow) -> Option<Retained<NSView>> {
    let class = AnyClass::get(c"GPUIView")?;
    window.contentView()?.subviews().iter().find(|view| view.isKindOfClass(class))
}

/// A hidden window only hears of the scale of another screen when it is shown there. Until then
/// GPUI would draw for the new scale into a picture that still has the size for the old one.
fn follow_scale(window: &NSWindow) {
    let (Some(screen), Some(view)) = (window.screen(), gpui_view(window)) else { return };
    if view.layer().is_some_and(|layer| layer.contentsScale() != screen.backingScaleFactor()) {
        view.viewDidChangeBackingProperties();
    }
}

/// The system takes the outline of the shadow from what is in the window, but not by itself when
/// that changes.
fn renew_shadow(window: &NSWindow) {
    if window.hasShadow() {
        window.invalidateShadow();
    }
}

/// GPUI's panels answer that they can always have the keyboard. So macOS could give it to one that
/// must not have it, for example when the panel with the keyboard closes. This lets those that
/// were made passive say no.
fn let_panels_refuse_keyboard() {
    static ONCE: Once = Once::new();

    extern "C-unwind" fn can_become_key(panel: &NSPanel, _: Sel) -> Bool {
        Bool::new(!panel.becomesKeyOnlyIfNeeded())
    }

    ONCE.call_once(|| {
        // Only what the class itself has. A method from above belongs to all windows of the app.
        let methods = AnyClass::get(c"GPUIPanel").map(AnyClass::instance_methods);
        let methods = methods.as_deref().unwrap_or_default();
        let Some(method) = methods.iter().find(|method| method.name() == sel!(canBecomeKeyWindow)) else {
            return log::warn!("the windows of the interface library have changed");
        };
        // SAFETY: The method takes nothing and returns a `BOOL`, and only panels have this class.
        unsafe {
            let answer: Imp = mem::transmute(can_become_key as extern "C-unwind" fn(&NSPanel, Sel) -> Bool);
            method.set_implementation(answer);
        }
    });
}

/// All screens as they are right now. AppKit counts from the bottom left of the main screen, which
/// is the first one.
struct Screens {
    all: Retained<NSArray<NSScreen>>,
    main_height: f64,
    desktop: Desktop,
}

impl Screens {
    fn now() -> Option<Screens> {
        let all = NSScreen::screens(MainThreadMarker::new()?);
        let main_height = all.firstObject().map_or(0.0, |main| main.frame().size.height);
        let displays = all.iter().map(|screen| Display {
            area: area(screen.frame()).flipped(main_height),
            scale: screen.backingScaleFactor(),
        });
        let desktop = Desktop::new(displays.collect());
        Some(Screens { all, main_height, desktop })
    }

    fn frame(&self, rect: NSRect) -> Frame {
        self.desktop.to_pixels(area(rect).flipped(self.main_height))
    }

    fn rect(&self, frame: Frame) -> NSRect {
        let Area { x, y, width, height } = self.desktop.to_points(frame).flipped(self.main_height);
        NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
    }
}

fn area(rect: NSRect) -> Area {
    Area { x: rect.origin.x, y: rect.origin.y, width: rect.size.width, height: rect.size.height }
}

pub fn pointer_screen() -> Option<Screen> {
    let screens = Screens::now()?;
    let pointer = NSEvent::mouseLocation();
    let pointer = (pointer.x, screens.main_height - pointer.y);
    let index = screens.desktop.index_at(pointer)?;
    let (screen, display) = (screens.all.objectAtIndex(index), screens.desktop.displays()[index]);
    let left = screen.auxiliaryTopLeftArea().size.width;
    let right = screen.auxiliaryTopRightArea().size.width;
    Some(Screen {
        pointer: Some(screens.desktop.pixel(pointer)),
        bounds: screens.frame(screen.frame()),
        work_area: screens.frame(screen.visibleFrame()),
        scale: display.scale as f32,
        notch: points::notch(display, left, right, screen.safeAreaInsets().top),
    })
}

/// `None` while something else than a key press is being handled.
pub fn is_key_repeated() -> Option<bool> {
    let event = NSApplication::sharedApplication(MainThreadMarker::new()?).currentEvent()?;
    (event.r#type() == NSEventType::KeyDown).then(|| event.isARepeat())
}

pub fn accent_color() -> Option<[u8; 3]> {
    MainThreadMarker::new()?;
    let color = NSColor::controlAccentColor().colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    let parts = [color.redComponent(), color.greenComponent(), color.blueComponent()];
    Some(parts.map(|part| (part * 255.0).round() as u8))
}
