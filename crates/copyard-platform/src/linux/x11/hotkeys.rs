//! Global shortcuts on an X server: a passive grab of the key, once for each state of the
//! lock keys, because the server compares those too.

use std::{
    collections::BTreeMap,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

use x11rb::{
    connection::Connection,
    cookie::VoidCookie,
    errors::{ConnectionError, ReplyError},
    protocol::{
        ErrorKind, Event,
        xkb::{self, ConnectionExt as _},
        xproto::{ConnectionExt as _, EventMask, GrabMode, KeyPressEvent, ModMask, Window},
    },
    wrapper::ConnectionExt as _,
};

use super::{Display, keyboard::Keyboard};
use crate::hotkey::{HotkeyError, Shortcut};

pub struct Hotkeys {
    shared: Arc<Shared>,
}

struct Shared {
    display: Display,
    /// Receives the message that wakes the thread.
    window: Window,
    grabs: Mutex<Grabs>,
    stopping: AtomicBool,
}

struct Grabs {
    keyboard: Keyboard,
    slots: BTreeMap<u32, Slot>,
}

struct Slot {
    shortcut: Shortcut,
    /// Missing when another app has the shortcut in the layout in use.
    grab: Option<Grab>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Grab {
    code: u8,
    modifiers: u16,
}

impl Hotkeys {
    pub fn new(on_press: impl Fn(u32) + Send + 'static) -> Result<Hotkeys, HotkeyError> {
        let display = Display::open().map_err(unsupported)?;
        let window = display.create_window(EventMask::NO_EVENT).map_err(unsupported)?;
        report_real_key_presses(&display);
        let keyboard = Keyboard::read(&display).ok_or_else(|| unsupported("no keyboard"))?;
        let shared = Arc::new(Shared {
            display,
            window,
            grabs: Mutex::new(Grabs { keyboard, slots: BTreeMap::new() }),
            stopping: AtomicBool::new(false),
        });
        let listening = shared.clone();
        thread::Builder::new()
            .name("copyard-hotkeys".to_owned())
            .spawn(move || {
                if let Err(error) = listening.run(&on_press) {
                    log::error!("shortcuts no longer work: {error}");
                }
            })
            .map_err(unsupported)?;
        Ok(Hotkeys { shared })
    }

    pub fn set(&self, slot: u32, shortcut: Option<Shortcut>) -> Result<(), HotkeyError> {
        let display = &self.shared.display;
        let mut grabs = self.shared.grabs();
        if let Some(grab) = grabs.slots.remove(&slot).and_then(|slot| slot.grab) {
            release(display, &grabs.keyboard, grab);
        }
        let result = shortcut.map_or(Ok(()), |shortcut| {
            let grab = Some(grabs.register(display, shortcut)?);
            grabs.slots.insert(slot, Slot { shortcut, grab });
            Ok(())
        });
        // The caller may press the keys of the old shortcut next, on another connection.
        let _ = display.conn.sync();
        result
    }
}

impl Drop for Hotkeys {
    fn drop(&mut self) {
        // Closing the connection releases the grabs, and that happens when the thread ends.
        self.shared.stopping.store(true, Ordering::Release);
        self.shared.display.wake(self.shared.window);
    }
}

impl Shared {
    fn grabs(&self) -> MutexGuard<'_, Grabs> {
        self.grabs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn run(&self, on_press: &impl Fn(u32)) -> Result<(), ConnectionError> {
        let mut held = None;
        while !self.stopping.load(Ordering::Acquire) {
            match self.display.conn.wait_for_event()? {
                // A key that is held down repeats its press without a release.
                Event::KeyPress(press) if held != Some(press.detail) => {
                    held = Some(press.detail);
                    let slot = self.grabs().slot_of(&press);
                    slot.into_iter().for_each(on_press);
                }
                Event::KeyRelease(release) if held == Some(release.detail) => held = None,
                Event::MappingNotify(_) | Event::XkbNewKeyboardNotify(_) | Event::XkbMapNotify(_) => {
                    self.grabs().register_again(&self.display);
                }
                _ => {}
            }
        }
        Ok(())
    }
}

impl Grabs {
    fn register(&self, display: &Display, shortcut: Shortcut) -> Result<Grab, HotkeyError> {
        let code = self.keyboard.code(shortcut.key, 0);
        let code = code.ok_or_else(|| unsupported("this keyboard does not have the key"))?;
        let grab = Grab { code, modifiers: modifiers(&shortcut).into() };
        // The server lets the same program take a shortcut twice.
        if self.slots.values().any(|slot| slot.grab == Some(grab)) {
            return Err(HotkeyError::Taken);
        }
        let requests: Vec<_> = lock_states(&self.keyboard)
            .into_iter()
            .map(|locks| {
                let modifiers = ModMask::from(grab.modifiers | u16::from(locks));
                let (root, mode) = (display.root, GrabMode::ASYNC);
                display.conn.grab_key(false, root, modifiers, grab.code, mode, mode)
            })
            .collect();
        // Every answer has to be read, so that no error ends up among the events.
        let mut refusals: Vec<ReplyError> = requests
            .into_iter()
            .filter_map(|request| request.map_err(ReplyError::from).and_then(VoidCookie::check).err())
            .collect();
        let Some(refusal) = refusals.pop() else {
            return Ok(grab);
        };
        release(display, &self.keyboard, grab);
        Err(match refusal {
            ReplyError::X11Error(error) if error.error_kind == ErrorKind::Access => HotkeyError::Taken,
            error => unsupported(error),
        })
    }

    /// After the layout has changed the letters are on other keys.
    fn register_again(&mut self, display: &Display) {
        for slot in self.slots.values_mut() {
            if let Some(grab) = slot.grab.take() {
                release(display, &self.keyboard, grab);
            }
        }
        if let Some(keyboard) = Keyboard::read(display) {
            self.keyboard = keyboard;
        }
        let shortcuts: Vec<_> = self.slots.iter().map(|(id, slot)| (*id, slot.shortcut)).collect();
        for (id, shortcut) in shortcuts {
            let grab = self.register(display, shortcut);
            if let Err(error) = &grab {
                log::warn!("shortcut {shortcut} is off in this keyboard layout: {error}");
            }
            self.slots.insert(id, Slot { shortcut, grab: grab.ok() });
        }
        let _ = display.conn.flush();
    }

    fn slot_of(&self, press: &KeyPressEvent) -> Option<u32> {
        let modifiers = u16::from(press.state) & u16::from(held_by_user());
        let pressed = Grab { code: press.detail, modifiers };
        self.slots.iter().find(|(_, slot)| slot.grab == Some(pressed)).map(|(id, _)| *id)
    }
}

fn release(display: &Display, keyboard: &Keyboard, grab: Grab) {
    for locks in lock_states(keyboard) {
        let modifiers = ModMask::from(grab.modifiers | u16::from(locks));
        let _ = display.conn.ungrab_key(grab.code, display.root, modifiers);
    }
}

/// Every combination of CapsLock and NumLock.
fn lock_states(keyboard: &Keyboard) -> [ModMask; 4] {
    let (caps, num) = (ModMask::LOCK, keyboard.num_lock());
    [ModMask::default(), caps, num, caps | num]
}

fn modifiers(shortcut: &Shortcut) -> ModMask {
    [
        (shortcut.ctrl, ModMask::CONTROL),
        (shortcut.alt, ModMask::M1),
        (shortcut.shift, ModMask::SHIFT),
        (shortcut.meta, ModMask::M4),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .fold(ModMask::default(), |all, (_, modifier)| all | modifier)
}

/// The modifiers a shortcut can have. Lock keys and mouse buttons do not matter.
fn held_by_user() -> ModMask {
    ModMask::CONTROL | ModMask::M1 | ModMask::SHIFT | ModMask::M4
}

/// Without this a held key looks like one that is pressed again and again. Also asks for a
/// note when the layout changes: servers do not send the old one to programs that use XKB.
fn report_real_key_presses(display: &Display) {
    let keyboard = xkb::ID::USE_CORE_KBD.into();
    let ask = || -> Result<(), ReplyError> {
        display.conn.xkb_use_extension(1, 0)?.reply()?;
        let flag = xkb::PerClientFlag::DETECTABLE_AUTO_REPEAT;
        let none = xkb::BoolCtrl::default();
        display.conn.xkb_per_client_flags(keyboard, flag, flag, none, none, none)?.reply()?;
        let events = xkb::EventType::NEW_KEYBOARD_NOTIFY | xkb::EventType::MAP_NOTIFY;
        let parts = xkb::MapPart::KEY_SYMS | xkb::MapPart::MODIFIER_MAP;
        let details = xkb::SelectEventsAux::new();
        display
            .conn
            .xkb_select_events(keyboard, xkb::EventType::default(), events, parts, parts, &details)?
            .check()
    };
    if let Err(error) = ask() {
        log::warn!("held shortcuts will repeat: {error}");
    }
}

fn unsupported(reason: impl ToString) -> HotkeyError {
    HotkeyError::Unsupported(reason.to_string())
}
