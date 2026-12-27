//! Listens to the keys of this program while a shortcut is chosen.

use std::ptr::{self, NonNull};

use block2::RcBlock;
use objc2::{MainThreadMarker, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{NSEvent, NSEventMask, NSEventModifierFlags, NSEventType};

use super::keyboard;
use crate::{
    Error, Result,
    hotkey::Shortcut,
    recorder::{Modifiers, Press},
};

const REFUSED: Error = Error::Unsupported(copyard_core::mark!("reading keys for a shortcut"));

pub struct Recorder {
    monitor: Retained<AnyObject>,
}

impl Recorder {
    pub fn start(on_press: impl Fn(Press) + 'static) -> Result<Recorder> {
        let mtm = MainThreadMarker::new().ok_or(REFUSED)?;
        let take = RcBlock::new(move |event: NonNull<NSEvent>| {
            // SAFETY: the system hands it over for the time of this call.
            if let Some(press) = press(unsafe { event.as_ref() }, mtm) {
                on_press(press);
            }
            // Nobody else reacts to the key: no menu opens, and nothing is typed.
            ptr::null_mut()
        });
        let keys = NSEventMask::KeyDown | NSEventMask::FlagsChanged;
        // SAFETY: the block may answer with null, which keeps the event from everyone else.
        let monitor = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(keys, &take) };
        monitor.map(|monitor| Recorder { monitor }).ok_or(REFUSED)
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        // SAFETY: it is the monitor from above, and is removed only here.
        unsafe { NSEvent::removeMonitor(&self.monitor) };
    }
}

fn press(event: &NSEvent, mtm: MainThreadMarker) -> Option<Press> {
    let flags = event.modifierFlags();
    let held = Modifiers {
        ctrl: flags.contains(NSEventModifierFlags::Control),
        alt: flags.contains(NSEventModifierFlags::Option),
        shift: flags.contains(NSEventModifierFlags::Shift),
        meta: flags.contains(NSEventModifierFlags::Command),
    };
    if event.r#type() == NSEventType::FlagsChanged {
        return Some(Press::Held(held));
    }
    if event.isARepeat() {
        return None;
    }
    let Modifiers { ctrl, alt, shift, meta } = held;
    let key = keyboard::key(event.keyCode(), meta, mtm);
    Some(key.map_or(Press::Other, |key| Press::Key(Shortcut { ctrl, alt, shift, meta, key })))
}

/// Option types something with nearly every key, and nobody misses most of it. What counts is
/// ASCII, such as the `@` of a German keyboard, which addresses and programs are written with.
pub fn typed_by(shortcut: &Shortcut) -> Option<char> {
    let mtm = MainThreadMarker::new()?;
    keyboard::typed_with_option(shortcut.key, shortcut.shift, mtm).filter(char::is_ascii_graphic)
}

/// Only the keyboard in use is asked here.
pub fn typed_on_any_keyboard(shortcut: &Shortcut) -> Option<char> {
    typed_by(shortcut)
}
