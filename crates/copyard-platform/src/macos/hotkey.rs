//! Global shortcuts through Carbon. It is old, but it needs no permission of the user.

use std::{
    cell::RefCell,
    collections::HashMap,
    ptr::{self, NonNull},
    sync::{Arc, mpsc},
    thread,
};

use block2::RcBlock;
use dispatch2::{MainThreadBound, run_on_main};
use objc2::MainThreadMarker;
use objc2_app_kit::NSTextInputContextKeyboardSelectionDidChangeNotification;
use objc2_core_foundation::{CFBoolean, CFNumber, CFRetained, CFString};
use objc2_foundation::{NSNotification, NSNotificationCenter};

use super::{
    carbon::{self, HotKeyId},
    keyboard,
};
use crate::hotkey::{HotkeyError, Shortcut};

const SIGNATURE: u32 = u32::from_be_bytes(*b"Cpyd");

pub struct Hotkeys {
    registry: Arc<MainThreadBound<Registry>>,
}

impl Hotkeys {
    pub fn new(on_press: impl Fn(u32) + Send + 'static) -> Result<Hotkeys, HotkeyError> {
        // Presses arrive on the main thread, which must not wait for `on_press`.
        let (presses, pressed) = mpsc::channel();
        thread::Builder::new()
            .name("copyard-hotkeys".to_owned())
            .spawn(move || pressed.iter().for_each(on_press))
            .map_err(|error| HotkeyError::Unsupported(error.to_string()))?;
        let registry = run_on_main(|mtm| Ok(MainThreadBound::new(Registry::new(presses)?, mtm)))?;
        let hotkeys = Hotkeys { registry: Arc::new(registry) };
        hotkeys.follow_layout();
        Ok(hotkeys)
    }

    pub fn set(&self, slot: u32, shortcut: Option<Shortcut>) -> Result<(), HotkeyError> {
        run_on_main(|mtm| self.registry.get(mtm).set(slot, shortcut, mtm))
    }

    /// macOS registers keys and not letters, so a shortcut would stay where its letter was.
    fn follow_layout(&self) {
        let registry = Arc::downgrade(&self.registry);
        let note = RcBlock::new(move |_: NonNull<NSNotification>| {
            if let Some(registry) = registry.upgrade() {
                run_on_main(|mtm| registry.get(mtm).register_again(mtm));
            }
        });
        // SAFETY: the block can be called on every thread. The system keeps it for as long as the app runs.
        unsafe {
            NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
                Some(NSTextInputContextKeyboardSelectionDidChangeNotification),
                None,
                None,
                &note,
            );
        }
    }
}

struct Registry {
    slots: RefCell<HashMap<u32, Slot>>,
    handler: carbon::Ref,
    /// Belongs to the handler.
    presses: *mut mpsc::Sender<u32>,
}

struct Slot {
    shortcut: Shortcut,
    /// Where the key is. It stays there in a layout that does not have its letter.
    code: u8,
    /// Missing when macOS or another app has the shortcut in the layout in use.
    hot_key: Option<HotKey>,
}

impl Registry {
    fn new(presses: mpsc::Sender<u32>) -> Result<Registry, HotkeyError> {
        let event = carbon::EventType { class: carbon::CLASS_KEYBOARD, kind: carbon::HOT_KEY_PRESSED };
        let mut registry = Registry {
            slots: RefCell::default(),
            handler: ptr::null_mut(),
            presses: Box::into_raw(Box::new(presses)),
        };
        // SAFETY: the sender stays where it is until the registry has removed the handler.
        let status = unsafe {
            carbon::InstallEventHandler(
                carbon::GetApplicationEventTarget(),
                pressed,
                1,
                &event,
                registry.presses.cast(),
                &mut registry.handler,
            )
        };
        if status == carbon::NO_ERROR { Ok(registry) } else { Err(refused(status)) }
    }

    fn set(&self, slot: u32, shortcut: Option<Shortcut>, mtm: MainThreadMarker) -> Result<(), HotkeyError> {
        let mut slots = self.slots.borrow_mut();
        slots.remove(&slot);
        let Some(shortcut) = shortcut else {
            return Ok(());
        };
        if slots.values().any(|other| other.shortcut == shortcut) {
            return Err(HotkeyError::Taken);
        }
        let code = keyboard::code(shortcut.key, shortcut.meta, mtm)
            .ok_or_else(|| HotkeyError::Unsupported("this keyboard does not have the key".to_owned()))?;
        let hot_key = Some(HotKey::new(slot, &shortcut, code)?);
        slots.insert(slot, Slot { shortcut, code, hot_key });
        Ok(())
    }

    /// After the layout has changed the letters are on other keys.
    fn register_again(&self, mtm: MainThreadMarker) {
        // Whoever sets a shortcut right now asks for the new layout anyway.
        let Ok(mut slots) = self.slots.try_borrow_mut() else { return };
        // One may need the key another has had.
        slots.values_mut().for_each(|slot| slot.hot_key = None);
        for (id, Slot { shortcut, code, hot_key }) in slots.iter_mut() {
            *code = keyboard::code(shortcut.key, shortcut.meta, mtm).unwrap_or(*code);
            *hot_key = HotKey::new(*id, shortcut, *code)
                .inspect_err(|error| {
                    log::warn!("shortcut {shortcut} is off in this keyboard layout: {error}")
                })
                .ok();
        }
    }
}

impl Drop for Registry {
    fn drop(&mut self) {
        self.slots.get_mut().clear();
        // SAFETY: nothing uses the sender once the handler is gone.
        unsafe {
            if !self.handler.is_null() {
                carbon::RemoveEventHandler(self.handler);
            }
            drop(Box::from_raw(self.presses));
        }
    }
}

/// A key that macOS reports to this program while it lives.
struct HotKey(carbon::Ref);

impl HotKey {
    fn new(slot: u32, shortcut: &Shortcut, code: u8) -> Result<HotKey, HotkeyError> {
        let modifiers = modifiers(shortcut);
        if is_used_by_system(code, modifiers) {
            return Err(HotkeyError::Taken);
        }
        let id = HotKeyId { signature: SIGNATURE, id: slot };
        let mut hot_key = ptr::null_mut();
        // SAFETY: the target is that of this program, and the pointer lives through the call.
        let status = unsafe {
            let target = carbon::GetApplicationEventTarget();
            carbon::RegisterEventHotKey(code.into(), modifiers, id, target, carbon::EXCLUSIVE, &mut hot_key)
        };
        match status {
            carbon::NO_ERROR => Ok(HotKey(hot_key)),
            carbon::HOT_KEY_EXISTS => Err(HotkeyError::Taken),
            _ => Err(refused(status)),
        }
    }
}

impl Drop for HotKey {
    fn drop(&mut self) {
        // SAFETY: it was registered and is released only here.
        unsafe { carbon::UnregisterEventHotKey(self.0) };
    }
}

fn refused(status: i32) -> HotkeyError {
    HotkeyError::Unsupported(format!("macOS answered with error {status}"))
}

fn modifiers(shortcut: &Shortcut) -> u32 {
    let modifiers = [
        (shortcut.meta, carbon::COMMAND),
        (shortcut.shift, carbon::SHIFT),
        (shortcut.alt, carbon::OPTION),
        (shortcut.ctrl, carbon::CONTROL),
    ];
    modifiers.iter().filter(|(held, _)| *held).map(|(_, modifier)| modifier).sum()
}

/// Whether macOS keeps the shortcut for itself, such as Command+Space for the search. It lets
/// apps register those too, but they never hear of them.
fn is_used_by_system(code: u8, modifiers: u32) -> bool {
    const ALL: u32 = carbon::COMMAND | carbon::SHIFT | carbon::OPTION | carbon::CONTROL;
    let mut list = ptr::null_mut();
    // SAFETY: when there is no error, the list belongs to this function.
    let list = unsafe {
        let status = carbon::CopySymbolicHotKeys(&mut list);
        NonNull::new(list).filter(|_| status == carbon::NO_ERROR).map(|list| CFRetained::from_raw(list))
    };
    let Some(list) = list else { return false };
    list.iter().any(|entry| {
        let value = |key: &str| entry.get(&CFString::from_str(key));
        let number = |key: &str| value(key)?.downcast_ref::<CFNumber>()?.as_i64();
        let is_on = value("kHISymbolicHotKeyEnabled")
            .and_then(|value| value.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool))
            .unwrap_or(false);
        is_on
            && number("kHISymbolicHotKeyCode") == Some(code.into())
            && number("kHISymbolicHotKeyModifiers").map(|held| held & i64::from(ALL))
                == Some(modifiers.into())
    })
}

extern "C" fn pressed(_next: carbon::Ref, event: carbon::Ref, presses: carbon::Ref) -> i32 {
    let mut id = HotKeyId::default();
    // SAFETY: the buffer has the type and the size that are asked for.
    let status = unsafe {
        carbon::GetEventParameter(
            event,
            carbon::PARAM_DIRECT_OBJECT,
            carbon::TYPE_HOT_KEY_ID,
            ptr::null_mut(),
            size_of::<HotKeyId>(),
            ptr::null_mut(),
            (&raw mut id).cast(),
        )
    };
    if status != carbon::NO_ERROR || id.signature != SIGNATURE {
        return carbon::EVENT_NOT_HANDLED;
    }
    // SAFETY: the registry keeps the sender as long as this handler is installed.
    let presses = unsafe { &*presses.cast::<mpsc::Sender<u32>>() };
    // Without a receiver the app is about to quit.
    let _ = presses.send(id.id);
    carbon::NO_ERROR
}
