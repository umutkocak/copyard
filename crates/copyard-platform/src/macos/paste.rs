//! Pasting into another app by pressing Command+V.

use std::time::Duration;

use dispatch2::run_on_main;
use objc2::rc::autoreleasepool;
use objc2_application_services::{
    AXIsProcessTrusted, AXIsProcessTrustedWithOptions, kAXTrustedCheckOptionPrompt,
};
use objc2_core_foundation::{CFBoolean, CFDictionary};
use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation};
use objc2_foundation::NSProcessInfo;

use super::{foreground::Target, keyboard, wait_until};
use crate::{Error, Result, hotkey::Key};

/// How long to wait until the user lets go of the shortcut that opened the panel.
const RELEASE_TIME: Duration = Duration::from_millis(400);
/// Set next to the Command flag when it is the left key. Some apps look only at this one.
const LEFT_COMMAND: u64 = 0x8;

pub fn paste_into(target: &Target) -> Result<()> {
    if !is_allowed() {
        return Err(Error::PermissionMissing);
    }
    autoreleasepool(|_| {
        let code = run_on_main(|mtm| keyboard::code(Key::Char('V'), true, mtm));
        let code = code.ok_or(Error::Unsupported(copyard_core::mark!("this keyboard has no V key")))?;
        if !target.activate() {
            return Err(Error::TargetGone);
        }
        wait_for_release();
        press_with_command(code)
    })
}

/// Command may stay down: it belongs to what is pressed next.
fn wait_for_release() {
    let others = CGEventFlags::MaskShift | CGEventFlags::MaskControl | CGEventFlags::MaskAlternate;
    let held = || CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState);
    wait_until(RELEASE_TIME, || !held().intersects(others));
}

pub fn press(target: &Target, key: Key) -> Result<()> {
    if !is_allowed() {
        return Err(Error::PermissionMissing);
    }
    autoreleasepool(|_| {
        let code = run_on_main(|mtm| keyboard::code(key, false, mtm));
        let code = code.ok_or(Error::Unsupported(copyard_core::mark!("this keyboard has no such key")))?;
        if !target.activate() {
            return Err(Error::TargetGone);
        }
        wait_for_release();
        // The event says itself which keys are down, so Command may stay down here too.
        press_with(CGEventFlags::empty(), code)
    })
}

fn press_with_command(code: u8) -> Result<()> {
    press_with(CGEventFlags::MaskCommand | CGEventFlags::from_bits_retain(LEFT_COMMAND), code)
}

fn press_with(modifiers: CGEventFlags, code: u8) -> Result<()> {
    let source = CGEventSource::new(CGEventSourceStateID::CombinedSessionState);
    // Otherwise macOS drops what the user types in the next quarter of a second.
    CGEventSource::set_local_events_suppression_interval(source.as_deref(), 0.);
    for is_down in [true, false] {
        let event = CGEvent::new_keyboard_event(source.as_deref(), code.into(), is_down)
            .ok_or_else(|| Error::System("macOS did not make a key press".to_owned()))?;
        CGEvent::set_flags(Some(&event), modifiers);
        CGEvent::post(CGEventTapLocation::SessionEventTap, Some(&event));
    }
    Ok(())
}

pub fn is_allowed() -> bool {
    // SAFETY: only asks for a setting.
    unsafe { AXIsProcessTrusted() }
}

pub fn request_permission() {
    // SAFETY: the option wants a boolean.
    unsafe {
        let options = CFDictionary::from_slices(&[kAXTrustedCheckOptionPrompt], &[CFBoolean::new(true)]);
        AXIsProcessTrustedWithOptions(Some(options.as_opaque()));
    }
}

pub fn permission_page() -> &'static str {
    let version = NSProcessInfo::processInfo().operatingSystemVersion();
    page_in(version.majorVersion, version.minorVersion)
}

/// macOS 27 has renamed the page, and 27.3 has given apps that press keys a page of their own.
fn page_in(major: isize, minor: isize) -> &'static str {
    match (major, minor) {
        (..27, _) => copyard_core::mark!("Accessibility"),
        (27, ..3) => copyard_core::mark!("Device Control and Data Access"),
        _ => copyard_core::mark!("System & App Protection Override"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_has_the_name_that_this_macos_gives_it() {
        assert_eq!(page_in(15, 7), "Accessibility");
        assert_eq!(page_in(26, 4), "Accessibility");
        assert_eq!(page_in(27, 2), "Device Control and Data Access");
        assert_eq!(page_in(27, 3), "System & App Protection Override");
        assert_eq!(page_in(28, 0), "System & App Protection Override");
    }
}
