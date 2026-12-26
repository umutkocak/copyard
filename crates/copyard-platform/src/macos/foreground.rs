//! The app in front. macOS gives the keyboard to apps and not to single windows, so a target
//! is an app here; its own front window gets the keys. Copyard's panel is the exception: it takes
//! the keys without its app coming to the front, so the other app stays there.

use std::{
    process,
    ptr::NonNull,
    sync::{Mutex, PoisonError},
    time::Duration,
};

use block2::RcBlock;
use copyard_core::SourceApp;
use dispatch2::run_on_main;
use objc2::{
    AllocAnyThread, MainThreadMarker, available,
    rc::{Retained, autoreleasepool},
};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationOptions, NSApplicationActivationPolicy,
    NSApplicationPresentationOptions, NSBitmapImageRep, NSPanel, NSRunningApplication, NSWindow,
    NSWindowStyleMask, NSWorkspace, NSWorkspaceApplicationKey, NSWorkspaceDidActivateApplicationNotification,
};
use objc2_foundation::{NSNotification, NSPoint, NSRect, NSSize, NSString};

use super::{bitmap, unix::picture, wait_until};
use crate::window::Native;

const ICON_SIZE: u32 = 64;
/// How long an app may take to come to the front.
const ACTIVATION_TIME: Duration = Duration::from_millis(300);
/// The app that was in front before Copyard. macOS does not tell that afterwards.
static BEFORE: Mutex<Option<Target>> = Mutex::new(None);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    process: libc::pid_t,
}

impl Target {
    pub fn current() -> Option<Target> {
        let mtm = MainThreadMarker::new();
        if mtm.and_then(window_with_keys).is_some() {
            return None;
        }
        Target::in_front().or_else(|| before(mtm?))
    }

    pub fn behind(_: &Native, known: Option<&Target>) -> Option<Target> {
        Target::in_front().or_else(|| known.cloned())
    }

    fn in_front() -> Option<Target> {
        autoreleasepool(|_| {
            let process = running_app_in_front()?.processIdentifier();
            let is_own = u32::try_from(process) == Ok(process::id());
            (!is_own).then_some(Target { process })
        })
    }

    pub fn app(&self) -> Option<SourceApp> {
        autoreleasepool(|_| source_app(&*self.running()?))
    }

    pub fn activate(&self) -> bool {
        autoreleasepool(|_| {
            let Some(app) = self.running() else {
                return false;
            };
            if app.isActive() {
                run_on_main(return_keys);
                return true;
            }
            // Which app is active only changes while the main thread runs, so waiting for it
            // there would take for ever.
            let is_main = MainThreadMarker::new().is_some();
            request_activation(&app) && (is_main || wait_until(ACTIVATION_TIME, || app.isActive()))
        })
    }

    fn running(&self) -> Option<Retained<NSRunningApplication>> {
        NSRunningApplication::runningApplicationWithProcessIdentifier(self.process)
    }
}

/// The window of Copyard that has the keys. Asks every window, because `keyWindow` may say
/// nothing while Copyard is not the active app.
fn window_with_keys(mtm: MainThreadMarker) -> Option<Retained<NSWindow>> {
    NSApplication::sharedApplication(mtm).windows().iter().find(|window| window.isKeyWindow())
}

/// Where the user goes on when Copyard is in front without a window for it. macOS leaves it there
/// when its last window is closed, and puts it there when the user opens it once more.
fn before(mtm: MainThreadMarker) -> Option<Target> {
    // A dialog is a panel too, and may take a moment to go away.
    let is_needed = |window: &NSWindow| {
        let is_panel = window.downcast_ref::<NSPanel>().is_some();
        !is_panel && window.isVisible() && window.styleMask().contains(NSWindowStyleMask::Titled)
    };
    if NSApplication::sharedApplication(mtm).windows().iter().any(|window| is_needed(&window)) {
        return None;
    }
    BEFORE.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

pub fn follow() {
    let note = RcBlock::new(|change: NonNull<NSNotification>| {
        // SAFETY: the system hands it over for the time of this call.
        let app = activated(unsafe { change.as_ref() });
        // Not Spotlight and its like. They come to the front only to open something, maybe Copyard.
        let is_regular =
            |app: &NSRunningApplication| app.activationPolicy() == NSApplicationActivationPolicy::Regular;
        if let Some(app) = app.filter(|app| is_regular(app)) {
            let target = Target { process: app.processIdentifier() };
            *BEFORE.lock().unwrap_or_else(PoisonError::into_inner) = Some(target);
        }
    });
    // SAFETY: the block can be called on every thread. The system keeps it for as long as the app runs.
    unsafe {
        NSWorkspace::sharedWorkspace().notificationCenter().addObserverForName_object_queue_usingBlock(
            Some(NSWorkspaceDidActivateApplicationNotification),
            None,
            None,
            &note,
        );
    }
}

fn activated(change: &NSNotification) -> Option<Retained<NSRunningApplication>> {
    // SAFETY: a constant of the system.
    let key = unsafe { NSWorkspaceApplicationKey };
    change.userInfo()?.objectForKey(key)?.downcast().ok()
}

pub fn step_back() {
    let before = MainThreadMarker::new().filter(|_| Target::in_front().is_none()).and_then(before);
    if let Some(target) = before {
        target.activate();
    }
}

/// Leaves the keys to the app in front while the panel stays on the screen. A window only lets go
/// of them when it goes away, so it does and is back at once.
fn return_keys(mtm: MainThreadMarker) {
    if let Some(window) = window_with_keys(mtm) {
        window.orderOut(None);
        window.orderFrontRegardless();
    }
}

/// Since macOS 14 an app only comes to the front when the active one lets it.
fn request_activation(app: &NSRunningApplication) -> bool {
    if available!(macos = 14.0) {
        run_on_main(|mtm| NSApplication::sharedApplication(mtm).yieldActivationToApplication(app));
        let own = NSRunningApplication::currentApplication();
        return app.activateFromApplication_options(&own, NSApplicationActivationOptions::empty());
    }
    #[expect(deprecated, reason = "older systems need it")]
    app.activateWithOptions(NSApplicationActivationOptions::ActivateIgnoringOtherApps)
}

pub fn app_in_front() -> Option<SourceApp> {
    source_app(&*running_app_in_front()?)
}

/// A running app with this bundle identifier.
pub fn app_by_id(id: &str) -> Option<SourceApp> {
    let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(id));
    source_app(&*apps.firstObject()?)
}

fn running_app_in_front() -> Option<Retained<NSRunningApplication>> {
    NSWorkspace::sharedWorkspace().frontmostApplication()
}

/// Programs without a bundle have no identifier. Their path stands in for it.
fn source_app(app: &NSRunningApplication) -> Option<SourceApp> {
    let path = || app.executableURL().and_then(|url| url.path());
    let key = app.bundleIdentifier().or_else(path)?.to_string();
    let name = app.localizedName().map_or_else(|| key.clone(), |name| name.to_string());
    Some(SourceApp { key, name })
}

pub fn app_icon(app: &SourceApp) -> Option<Vec<u8>> {
    autoreleasepool(|_| {
        let workspace = NSWorkspace::sharedWorkspace();
        let key = NSString::from_str(&app.key);
        let path = if app.key.starts_with('/') {
            key
        } else {
            workspace.URLForApplicationWithBundleIdentifier(&key)?.path()?
        };
        let side = f64::from(ICON_SIZE);
        let mut area = NSRect::new(NSPoint::new(0., 0.), NSSize::new(side, side));
        // SAFETY: the area outlives the call, and there are no hints of a wrong type.
        let icon = unsafe {
            workspace.iconForFile(&path).CGImageForProposedRect_context_hints(&mut area, None, None)
        }?;
        let png = bitmap::to_png(&NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &icon))?;
        let icon = image::load_from_memory(&png).ok()?;
        picture::square_png(icon.into_rgba8(), ICON_SIZE)
    })
}

/// Only a window that is on the screen can have the keyboard.
pub fn is_stolen() -> bool {
    false
}

/// True for every app in a full-screen space: macOS does not tell what the app shows there. Only the
/// main thread knows. Nothing waits for it, because the tests of the app have none that answers.
pub fn is_full_screen() -> bool {
    let Some(mtm) = MainThreadMarker::new() else { return false };
    NSApplication::sharedApplication(mtm).currentSystemPresentationOptions().intersects(
        NSApplicationPresentationOptions::FullScreen | NSApplicationPresentationOptions::HideMenuBar,
    )
}
