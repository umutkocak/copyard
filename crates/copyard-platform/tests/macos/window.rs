//! Copyard's windows, tried with panels that are made like those of GPUI. They stay hidden, so
//! nobody who works on this Mac notices them.

use std::{cell::Cell, ptr::NonNull};

use copyard_platform::window::{self, Frame, Glass, Native, Pane, has_liquid_glass};
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    rc::{Retained, autoreleasepool},
};
use objc2_app_kit::{
    NSBackingStoreType, NSEvent, NSGlassEffectView, NSPanel, NSView, NSVisualEffectView, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use objc2_quartz_core::CALayer;
use raw_window_handle::{AppKitWindowHandle, HandleError, HasWindowHandle, WindowHandle};

define_class!(
    // SAFETY: GPUI makes the same class out of `NSPanel`. This one does not implement `Drop`.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "GPUIPanel"]
    struct Panel;

    impl Panel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }
    }
);

/// What a view was asked to do.
#[derive(Default)]
struct Asked {
    draws: Cell<u32>,
    new_scales: Cell<u32>,
    released_at: Cell<Option<NSPoint>>,
}

define_class!(
    // SAFETY: GPUI makes the same class out of `NSView`. This one does not implement `Drop`.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "GPUIView"]
    #[ivars = Asked]
    struct View;

    impl View {
        #[unsafe(method_id(makeBackingLayer))]
        fn make_backing_layer(&self) -> Retained<CALayer> {
            CALayer::layer()
        }

        #[unsafe(method(displayLayer:))]
        fn display_layer(&self, _: &CALayer) {
            self.ivars().draws.update(|draws| draws + 1);
        }

        #[unsafe(method(viewDidChangeBackingProperties))]
        fn scale_changed(&self) {
            self.ivars().new_scales.update(|scales| scales + 1);
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            self.ivars().released_at.set(Some(event.locationInWindow()));
        }
    }
);

struct Window {
    panel: Retained<Panel>,
    view: Retained<View>,
}

impl Window {
    fn new() -> Window {
        let mtm = MainThreadMarker::new().unwrap();
        let frame = NSRect::new(NSPoint::ZERO, NSSize::new(400.0, 300.0));
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::FullSizeContentView
            | NSWindowStyleMask::NonactivatingPanel;
        let panel = Panel::alloc(mtm).set_ivars(());
        // SAFETY: `NSPanel` has this initializer.
        let panel: Retained<Panel> = unsafe {
            msg_send![
                super(panel),
                initWithContentRect: frame,
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: false,
            ]
        };
        let view = View::alloc(mtm).set_ivars(Asked::default());
        // SAFETY: `NSView` has this initializer.
        let view: Retained<View> = unsafe { msg_send![super(view), initWithFrame: frame] };
        view.setWantsLayer(true);
        panel.contentView().unwrap().addSubview(&view);
        Window { panel, view }
    }

    fn native(&self) -> Native {
        Native::new(self, 2.0).expect("the window has no number")
    }
}

impl HasWindowHandle for Window {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let handle = AppKitWindowHandle::new(NonNull::from(&*self.view).cast());
        // SAFETY: The view lives as long as this window.
        Ok(unsafe { WindowHandle::borrow_raw(handle.into()) })
    }
}

pub fn knows_the_screen_with_the_pointer() {
    let screen = window::pointer_screen().expect("this Mac has no screen");
    println!("  {screen:?}");
    assert!(screen.pointer.is_some() && screen.scale >= 1.0);
    assert!(copyard_platform::screen::pointer().is_some());
    assert!(screen.work_area.width > 0 && screen.work_area.height > 0);
    assert_eq!(screen.work_area.inside(screen.bounds), screen.work_area);
    assert!(window::accent_color().is_some());
}

pub fn places_a_hidden_window() {
    let window = Window::new();
    let native = window.native();
    native.make_panel();
    native.set_always_on_top(true);
    // On the menu bar, where the system puts no window by itself. The numbers are even, because a
    // point can have two pixels.
    let bounds = window::pointer_screen().unwrap().bounds;
    let frame = Frame { x: bounds.x + 40, y: bounds.y, width: 480, height: 320 };
    native.place(frame);
    assert_eq!(native.frame(), frame);
    assert!(!native.is_visible());
}

pub fn a_hidden_window_hears_of_another_scale() {
    let window = Window::new();
    let native = window.native();
    native.make_panel();
    let layer = window.view.layer().unwrap();
    let new_scales = || window.view.ivars().new_scales.get();
    // As if the picture was made for another screen.
    layer.setContentsScale(3.0);
    let before = new_scales();
    native.place(native.frame());
    assert!(before < new_scales());
    layer.setContentsScale(window.panel.screen().unwrap().backingScaleFactor());
    let before = new_scales();
    native.place(native.frame());
    assert_eq!(before, new_scales());
}

pub fn draws_a_hidden_window() {
    let window = Window::new();
    let native = window.native();
    native.make_panel();
    let draws = || window.view.ivars().draws.get();
    let before = draws();
    native.draw();
    let first = draws();
    native.draw();
    println!("  {before}, {first} and {} pictures", draws());
    assert!(before < first && first < draws());
    assert!(!native.is_visible());
}

pub fn only_passive_panels_refuse_the_keyboard() {
    let (passive, other) = (Window::new(), Window::new());
    passive.native().make_panel();
    passive.native().make_passive();
    other.native().make_panel();
    assert!(!passive.panel.canBecomeKeyWindow());
    assert!(other.panel.canBecomeKeyWindow());
}

pub fn a_window_hears_that_the_button_came_up() {
    let window = Window::new();
    window.native().let_go_of_mouse();
    let place = window.view.ivars().released_at.get().expect("the view did not hear of it");
    assert!(place.x < 0.0 && place.y > 300.0, "{place:?}");
}

pub fn lays_glass_below_the_window() {
    // The same places, whatever the panes are made of. Before macOS 26 both are the same glass.
    for liquid in [false, true] {
        let window = Window::new();
        let Some(glass) = Glass::new(&window.native(), liquid) else {
            return println!("  transparency is turned off here");
        };
        assert_eq!(glass.is_liquid(), liquid);
        let content = window.panel.contentView().unwrap();
        let panes = || -> Vec<NSRect> {
            let ground = content.subviews().firstObject().unwrap();
            let views = ground.subviews();
            let is_glass = |view: &NSView| match liquid && has_liquid_glass() {
                true => view.downcast_ref::<NSGlassEffectView>().is_some(),
                false => view.downcast_ref::<NSVisualEffectView>().is_some(),
            };
            views.iter().filter(|view| is_glass(view)).map(|view| view.frame()).collect()
        };
        let pane = Pane { x: 20.0, y: 10.0, width: 200.0, height: 100.0, radius: 20.0 };
        glass.set_panes(&[pane, Pane { x: 300.0, ..pane }], true, 2.0);
        assert_eq!(panes().len(), 2);
        glass.set_opacity(0.5);
        glass.set_panes(&[pane], false, 2.0);
        let top = content.bounds().size.height;
        assert_eq!(panes(), [NSRect::new(NSPoint::new(10.0, top - 55.0), NSSize::new(100.0, 50.0))]);
        drop(glass);
        assert_eq!(content.subviews().len(), 1);
    }
}

pub fn a_window_that_is_gone_does_no_harm() {
    let native = autoreleasepool(|_| {
        let window = Window::new();
        let native = window.native();
        native.make_card();
        window.panel.close();
        native
    });
    native.place(Frame { x: 0, y: 0, width: 100, height: 100 });
    native.draw();
    native.let_go_of_mouse();
    native.hide();
    assert!(!native.is_visible());
    assert!(Glass::new(&native, true).is_none());
}
