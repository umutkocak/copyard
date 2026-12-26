//! Glass on Windows, made with the compositor the system uses for its own menus.
//!
//! The panes live in the lower of the two places a window has for composition content;
//! GPUI draws in the upper one (see `third_party/gpui_renderer_d3d11/README.md`).

use std::cell::RefCell;

use windows::{
    System::DispatcherQueueController,
    UI::{
        Color,
        Composition::{
            CompositionDropShadowSourcePolicy, Compositor, ContainerVisual, Desktop::DesktopWindowTarget,
            DropShadow, LayerVisual, RectangleClip, SpriteVisual,
        },
        ViewManagement::UISettings,
    },
    Win32::{
        Foundation::{HWND, TRUE},
        Graphics::Dwm::{
            DWMWA_USE_HOSTBACKDROPBRUSH, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND,
            DwmSetWindowAttribute,
        },
        System::{
            LibraryLoader::{GetModuleHandleW, GetProcAddress},
            WinRT::{
                Composition::ICompositorDesktopInterop, CreateDispatcherQueueController, DQTAT_COM_NONE,
                DQTYPE_THREAD_CURRENT, DispatcherQueueOptions,
            },
        },
    },
    core::{Interface, Result, s, w},
};
use windows_numerics::{Vector2, Vector3};

use super::{Pane, native::Handle, shadow::shadows};

pub struct Glass {
    compositor: Compositor,
    root: ContainerVisual,
    panes: RefCell<Vec<Sheet>>,
    // Both must live as long as the panes should be visible.
    _target: DesktopWindowTarget,
    _queue: Option<DispatcherQueueController>,
}

/// The native parts of one pane. They are kept and only moved, so panes can follow an
/// animation frame by frame.
struct Sheet {
    glass: SpriteVisual,
    clip: RectangleClip,
    shadows: [Shade; 2],
}

struct Shade {
    layer: LayerVisual,
    shape: SpriteVisual,
    clip: RectangleClip,
    drop: DropShadow,
}

impl Glass {
    pub fn new(window: Handle) -> Option<Glass> {
        let transparency = UISettings::new().and_then(|settings| settings.AdvancedEffectsEnabled());
        if !transparency.unwrap_or(true) {
            return None;
        }
        Glass::create(window.hwnd()).inspect_err(|error| log::warn!("no glass: {error}")).ok()
    }

    fn create(hwnd: HWND) -> Result<Glass> {
        let options = DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_NONE,
        };
        // Fails when the thread already has a queue, which is just as good.
        let queue = unsafe { CreateDispatcherQueueController(options) }.ok();
        let compositor = Compositor::new()?;
        let interop: ICompositorDesktopInterop = compositor.cast()?;
        let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, false)? };
        allow_backdrop(hwnd)?;

        let root = compositor.CreateContainerVisual()?;
        root.SetRelativeSizeAdjustment(Vector2 { X: 1.0, Y: 1.0 })?;
        target.SetRoot(&root)?;
        let panes = RefCell::default();
        Ok(Glass { compositor, root, panes, _target: target, _queue: queue })
    }

    pub fn set_opacity(&self, opacity: f32) {
        if let Err(error) = self.root.SetOpacity(opacity) {
            log::warn!("glass could not fade: {error}");
        }
    }

    pub fn set_panes(&self, panes: &[Pane], dark: bool, scale: f32) {
        if let Err(error) = self.try_set_panes(panes, dark, scale) {
            log::warn!("glass panes could not be drawn: {error}");
        }
    }

    fn try_set_panes(&self, panes: &[Pane], dark: bool, scale: f32) -> Result<()> {
        let children = self.root.Children()?;
        let mut sheets = self.panes.borrow_mut();
        let kept = panes.len().min(sheets.len());
        for extra in sheets.drain(kept..) {
            children.Remove(&extra.glass)?;
            for shade in &extra.shadows {
                children.Remove(&shade.layer)?;
            }
        }
        while sheets.len() < panes.len() {
            let sheet = self.create_sheet()?;
            for shade in &sheet.shadows {
                children.InsertAtTop(&shade.layer)?;
            }
            children.InsertAtTop(&sheet.glass)?;
            sheets.push(sheet);
        }
        for (sheet, pane) in sheets.iter().zip(panes) {
            sheet.follow(pane, dark, scale)?;
        }
        Ok(())
    }

    fn create_sheet(&self) -> Result<Sheet> {
        let clip = self.compositor.CreateRectangleClip()?;
        let glass = self.compositor.CreateSpriteVisual()?;
        glass.SetBrush(&self.compositor.CreateHostBackdropBrush()?)?;
        glass.SetClip(&clip)?;
        Ok(Sheet { glass, clip, shadows: [self.create_shade()?, self.create_shade()?] })
    }

    fn create_shade(&self) -> Result<Shade> {
        let clip = self.compositor.CreateRectangleClip()?;
        let shape = self.compositor.CreateSpriteVisual()?;
        shape.SetBrush(&self.compositor.CreateColorBrushWithColor(BLACK)?)?;
        shape.SetClip(&clip)?;

        let drop = self.compositor.CreateDropShadow()?;
        drop.SetColor(BLACK)?;
        drop.SetSourcePolicy(CompositionDropShadowSourcePolicy::InheritFromVisualContent)?;

        let layer = self.compositor.CreateLayerVisual()?;
        layer.SetShadow(&drop)?;
        layer.Children()?.InsertAtTop(&shape)?;
        Ok(Shade { layer, shape, clip, drop })
    }
}

impl Sheet {
    fn follow(&self, pane: &Pane, dark: bool, scale: f32) -> Result<()> {
        let offset = Vector3 { X: pane.x, Y: pane.y, Z: 0.0 };
        let size = Vector2 { X: pane.width, Y: pane.height };
        self.glass.SetOffset(offset)?;
        self.glass.SetSize(size)?;
        round(&self.clip, pane)?;
        for (shade, shadow) in self.shadows.iter().zip(shadows(pane.height, dark, scale)) {
            shade.layer.SetOffset(offset)?;
            shade.layer.SetSize(size)?;
            shade.shape.SetSize(size)?;
            round(&shade.clip, pane)?;
            shade.drop.SetBlurRadius(shadow.blur)?;
            shade.drop.SetOffset(Vector3 { X: 0.0, Y: shadow.drop, Z: 0.0 })?;
            shade.drop.SetOpacity(shadow.opacity)?;
        }
        Ok(())
    }
}

fn round(clip: &RectangleClip, pane: &Pane) -> Result<()> {
    let radius = pane.radius.min(pane.width / 2.0).min(pane.height / 2.0);
    let radius = Vector2 { X: radius, Y: radius };
    clip.SetRight(pane.width)?;
    clip.SetBottom(pane.height)?;
    clip.SetTopLeftRadius(radius)?;
    clip.SetTopRightRadius(radius)?;
    clip.SetBottomLeftRadius(radius)?;
    clip.SetBottomRightRadius(radius)
}

const BLACK: Color = Color { A: 255, R: 0, G: 0, B: 0 };

/// Lets the compositor read what is behind the window.
fn allow_backdrop(hwnd: HWND) -> Result<()> {
    let (on, square) = (TRUE, DWMWCP_DONOTROUND);
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_HOSTBACKDROPBRUSH,
            (&raw const on).cast(),
            size_of_val(&on) as u32,
        )?;
        // Windows 10 has no rounded windows and no such attribute.
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const square).cast(),
            size_of_val(&square) as u32,
        );
    }
    set_backdrop_accent(hwnd);
    Ok(())
}

/// GPUI asks for a see-through window with an undocumented call that also stops the
/// backdrop brush from working. The same call with this state turns it back on.
fn set_backdrop_accent(hwnd: HWND) {
    const HOST_BACKDROP: u32 = 5;
    const ACCENT_POLICY: u32 = 0x13;

    #[repr(C)]
    struct Accent {
        state: u32,
        flags: u32,
        color: u32,
        animation: u32,
    }
    #[repr(C)]
    struct Attribute {
        attribute: u32,
        data: *mut Accent,
        size: usize,
    }
    type SetAttribute = unsafe extern "system" fn(HWND, *mut Attribute) -> i32;

    unsafe {
        let Ok(user32) = GetModuleHandleW(w!("user32.dll")) else { return };
        let Some(function) = GetProcAddress(user32, s!("SetWindowCompositionAttribute")) else {
            return;
        };
        let set_attribute: SetAttribute = std::mem::transmute(function);
        let mut accent = Accent { state: HOST_BACKDROP, flags: 0, color: 0, animation: 0 };
        let mut attribute =
            Attribute { attribute: ACCENT_POLICY, data: &mut accent, size: size_of::<Accent>() };
        set_attribute(hwnd, &mut attribute);
    }
}
