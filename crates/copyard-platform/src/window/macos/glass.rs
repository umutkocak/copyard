//! Glass on macOS, made of the material the system uses for its own floating panels: Liquid Glass
//! since macOS 26, if it is wanted, and what blurred the background before that.
//!
//! The panes are views below the one GPUI draws in. That one covers the whole window, so they never
//! get in the way of the mouse.

use std::{
    cell::{Cell, RefCell},
    ptr,
};

use block2::RcBlock;
use objc2::{
    MainThreadMarker, MainThreadOnly,
    rc::Retained,
    runtime::{AnyClass, Bool},
};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSAutoresizingMaskOptions, NSBezierPath, NSColor, NSGlassEffectView, NSGlassEffectViewStyle, NSImage,
    NSImageResizingMode, NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState,
    NSVisualEffectView, NSWindowOrderingMode, NSWorkspace,
};
use objc2_core_graphics::{CGMutablePath, CGPath};
use objc2_foundation::{NSEdgeInsets, NSPoint, NSRect, NSSize};
use objc2_quartz_core::{CALayer, CAShapeLayer, CATransaction, kCAFillRuleEvenOdd};

use super::Handle;
use crate::window::{
    Pane,
    shadow::{Shadow, shadows},
};

pub struct Glass {
    /// Holds all panes and is as large as the window.
    ground: Retained<NSView>,
    sheets: RefCell<Vec<Sheet>>,
    opacity: Cell<f64>,
    dark: Cell<Option<bool>>,
    liquid: bool,
}

/// What a pane is made of.
enum Material {
    Frosted(Retained<NSVisualEffectView>),
    Liquid(Retained<NSGlassEffectView>),
}

impl Material {
    fn new(liquid: bool, mtm: MainThreadMarker) -> Material {
        if liquid {
            let glass = NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(mtm), NSRect::ZERO);
            glass.setStyle(NSGlassEffectViewStyle::Regular);
            return Material::Liquid(glass);
        }
        let glass = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), NSRect::ZERO);
        glass.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        // The one with the least colour of its own, because the interface lays its colour on top.
        glass.setMaterial(NSVisualEffectMaterial::HUDWindow);
        // Glass turns dull in an app that is not active, and Copyard nearly never is.
        glass.setState(NSVisualEffectState::Active);
        Material::Frosted(glass)
    }

    fn view(&self) -> &NSView {
        match self {
            Material::Frosted(view) => view,
            Material::Liquid(view) => view,
        }
    }

    fn round(&self, radius: f64) {
        match self {
            Material::Frosted(view) => view.setMaskImage(Some(&rounded(radius))),
            Material::Liquid(view) => view.setCornerRadius(radius),
        }
    }
}

/// The class came with macOS 26. Asking an older system to make one would end the app.
pub fn has_liquid_glass() -> bool {
    AnyClass::get(c"NSGlassEffectView").is_some()
}

/// The views of one pane. They are kept and only moved, so panes can follow an animation frame by
/// frame.
struct Sheet {
    glass: Material,
    shade: Retained<NSView>,
    shadows: [Retained<CALayer>; 2],
    /// Cuts out of the shadows what lies below the glass. It would show while the glass fades.
    hole: Retained<CAShapeLayer>,
    shape: Option<Shape>,
    /// How round the glass is, in points. This stays the same while a pane only grows.
    radius: Option<f64>,
}

/// Everything about a pane but its place, in points. A pane that keeps its shape is only moved.
#[derive(Clone, Copy, PartialEq)]
struct Shape {
    width: f32,
    height: f32,
    radius: f32,
    dark: bool,
    scale: f32,
}

impl Glass {
    pub fn new(window: Handle, liquid: bool) -> Option<Glass> {
        let mtm = MainThreadMarker::new()?;
        if NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceTransparency() {
            return None;
        }
        let content = window.window()?.contentView()?;
        let ground = NSView::initWithFrame(NSView::alloc(mtm), content.bounds());
        ground.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        ground.setWantsLayer(true);
        content.addSubview_positioned_relativeTo(&ground, NSWindowOrderingMode::Below, None);
        let liquid = liquid && has_liquid_glass();
        Some(Glass {
            ground,
            sheets: RefCell::default(),
            opacity: Cell::new(1.0),
            dark: Cell::default(),
            liquid,
        })
    }

    pub fn set_panes(&self, panes: &[Pane], dark: bool, scale: f32) {
        at_once(|| {
            if self.dark.replace(Some(dark)) != Some(dark) {
                self.ground.setAppearance(appearance(dark).as_deref());
            }
            let mut sheets = self.sheets.borrow_mut();
            sheets.resize_with(panes.len(), || self.create_sheet());
            let height = self.ground.bounds().size.height;
            for (sheet, pane) in sheets.iter_mut().zip(panes) {
                sheet.follow(pane, dark, scale, height);
            }
        });
    }

    pub fn set_opacity(&self, opacity: f32) {
        let opacity = f64::from(opacity.clamp(0.0, 1.0));
        if self.opacity.replace(opacity) != opacity {
            at_once(|| self.sheets.borrow().iter().for_each(|sheet| sheet.fade(opacity)));
        }
    }

    fn create_sheet(&self) -> Sheet {
        let sheet = Sheet::new(self.liquid, self.ground.mtm());
        sheet.fade(self.opacity.get());
        // All shadows lie below all glass, so none falls on another pane.
        self.ground.addSubview_positioned_relativeTo(&sheet.shade, NSWindowOrderingMode::Below, None);
        self.ground.addSubview(sheet.glass.view());
        sheet
    }
}

impl Drop for Glass {
    fn drop(&mut self) {
        self.ground.removeFromSuperview();
    }
}

impl Sheet {
    fn new(liquid: bool, mtm: MainThreadMarker) -> Sheet {
        let glass = Material::new(liquid, mtm);

        let (layer, hole) = (CALayer::layer(), CAShapeLayer::layer());
        // SAFETY: It is a constant of the system, and the mask is new, so no other layer has it.
        unsafe {
            hole.setFillRule(kCAFillRuleEvenOdd);
            layer.setMask(Some(&hole));
        }
        let shadows = [CALayer::layer(), CALayer::layer()];
        shadows.iter().for_each(|shadow| layer.addSublayer(shadow));
        let shade = NSView::initWithFrame(NSView::alloc(mtm), NSRect::ZERO);
        // In this order. Otherwise AppKit makes a layer of its own and draws in it.
        shade.setLayer(Some(&layer));
        shade.setWantsLayer(true);

        for view in [glass.view(), &*shade] {
            // The window may change its height before the next frame. The panes then keep their
            // distance from its top, as everything GPUI draws does.
            view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinYMargin);
        }
        Sheet { glass, shade, shadows, hole, shape: None, radius: None }
    }

    fn fade(&self, opacity: f64) {
        self.glass.view().setAlphaValue(opacity);
        self.shade.setAlphaValue(opacity);
    }

    /// `ground` is the height of the window. AppKit counts from its lower edge.
    fn follow(&mut self, pane: &Pane, dark: bool, scale: f32, ground: f64) {
        let [x, y, width, height, radius] =
            [pane.x, pane.y, pane.width, pane.height, pane.radius].map(|pixels| pixels / scale);
        let shape = Shape { width, height, radius, dark, scale };
        let shadows = shadows(height, dark, 1.0);
        let reach = shadows.iter().map(|shadow| f64::from(shadow.blur + shadow.drop)).fold(0.0, f64::max);

        let size = NSSize::new(width.into(), height.into());
        let corner = NSPoint::new(x.into(), ground - f64::from(y + height));
        self.glass.view().setFrame(NSRect::new(corner, size));
        self.shade.setFrame(NSRect::new(
            NSPoint::new(corner.x - reach, corner.y - reach),
            NSSize::new(size.width + 2.0 * reach, size.height + 2.0 * reach),
        ));
        if self.shape.replace(shape) == Some(shape) {
            return;
        }
        let radius = f64::from(radius).min(size.width / 2.0).min(size.height / 2.0).max(0.0);
        if self.radius.replace(radius) != Some(radius) {
            self.glass.round(radius);
        }
        self.cast(shadows, NSRect::new(NSPoint::new(reach, reach), size), radius, scale.into());
    }

    /// `pane` lies in the middle of the view of the shadows here.
    fn cast(&self, shadows: [Shadow; 2], pane: NSRect, radius: f64, scale: f64) {
        let all = NSRect::new(NSPoint::ZERO, self.shade.bounds().size);
        let hole = CGMutablePath::new();
        // SAFETY: No path is moved while it is copied. The corners fit into the pane.
        let outline = unsafe {
            let outline = CGPath::with_rounded_rect(pane, radius, radius, ptr::null());
            CGMutablePath::add_rect(Some(&hole), ptr::null(), all);
            CGMutablePath::add_path(Some(&hole), ptr::null(), Some(&outline));
            outline
        };
        self.hole.setFrame(all);
        self.hole.setContentsScale(scale);
        self.hole.setPath(Some(&hole));
        for (layer, shadow) in self.shadows.iter().zip(shadows) {
            layer.setFrame(all);
            layer.setShadowPath(Some(&outline));
            // Core Animation wants the standard deviation of the blur.
            layer.setShadowRadius((shadow.blur / 3.0).into());
            layer.setShadowOffset(NSSize::new(0.0, -f64::from(shadow.drop)));
            layer.setShadowOpacity(shadow.opacity);
        }
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        self.glass.view().removeFromSuperview();
        self.shade.removeFromSuperview();
    }
}

/// Core Animation would let every change glide to its new value on its own.
fn at_once(change: impl FnOnce()) {
    // A transaction for these changes alone would hand them over at its end. That is in the middle
    // of a frame, so the glass would move before the picture that belongs to it is drawn.
    let before = CATransaction::disableActions();
    CATransaction::setDisableActions(true);
    change();
    CATransaction::setDisableActions(before);
}

fn appearance(dark: bool) -> Option<Retained<NSAppearance>> {
    // SAFETY: These are constants of the system.
    let name = unsafe { if dark { NSAppearanceNameDarkAqua } else { NSAppearanceNameAqua } };
    NSAppearance::appearanceNamed(name)
}

/// Rounds the corners of a pane. Only the middle of this picture is stretched, so it is right for
/// panes of every size.
fn rounded(radius: f64) -> Retained<NSImage> {
    let draw = RcBlock::new(move |all: NSRect| {
        NSColor::blackColor().set();
        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(all, radius, radius).fill();
        Bool::YES
    });
    let side = 2.0 * radius + 1.0;
    let mask = NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(side, side), false, &draw);
    mask.setCapInsets(NSEdgeInsets { top: radius, left: radius, bottom: radius, right: radius });
    mask.setResizingMode(NSImageResizingMode::Stretch);
    mask
}
