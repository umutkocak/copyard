//! The parts of the Carbon framework Copyard needs. No crate has bindings for them.

use std::ffi::c_void;

use objc2_core_foundation::{CFArray, CFDictionary, CFString, CFType};

/// A pointer to something only Carbon looks into.
pub type Ref = *mut c_void;

pub const NO_ERROR: i32 = 0;
pub const EVENT_NOT_HANDLED: i32 = -9874;
pub const HOT_KEY_EXISTS: i32 = -9878;

pub const COMMAND: u32 = 0x100;
pub const SHIFT: u32 = 0x200;
pub const OPTION: u32 = 0x800;
pub const CONTROL: u32 = 0x1000;

pub const CLASS_KEYBOARD: u32 = u32::from_be_bytes(*b"keyb");
pub const HOT_KEY_PRESSED: u32 = 5;
pub const PARAM_DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");
pub const TYPE_HOT_KEY_ID: u32 = u32::from_be_bytes(*b"hkid");
/// For [`RegisterEventHotKey`]. Without it several apps can have the same hot key: a press
/// reaches them all, and none of them hears of the others.
pub const EXCLUSIVE: u32 = 1;

/// For [`UCKeyTranslate`]: what a key would type, without waiting for a second key after a
/// dead one such as `^`.
pub const ACTION_DISPLAY: u16 = 3;
pub const NO_DEAD_KEYS: u32 = 1;

#[repr(C)]
pub struct EventType {
    pub class: u32,
    pub kind: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct HotKeyId {
    /// Tells the hot keys of one part of a program from those of another.
    pub signature: u32,
    pub id: u32,
}

pub type EventHandler = extern "C" fn(next: Ref, event: Ref, user_data: Ref) -> i32;

/// The entries say which key a shortcut of the system uses, with which modifiers, and
/// whether it is on.
pub type SymbolicHotKeys = CFArray<CFDictionary<CFString, CFType>>;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    pub fn GetApplicationEventTarget() -> Ref;
    pub fn InstallEventHandler(
        target: Ref,
        handler: EventHandler,
        type_count: usize,
        types: *const EventType,
        user_data: Ref,
        installed: *mut Ref,
    ) -> i32;
    pub fn RemoveEventHandler(handler: Ref) -> i32;
    pub fn GetEventParameter(
        event: Ref,
        name: u32,
        wanted_type: u32,
        actual_type: *mut u32,
        buffer_size: usize,
        actual_size: *mut usize,
        buffer: *mut c_void,
    ) -> i32;
    pub fn RegisterEventHotKey(
        code: u32,
        modifiers: u32,
        id: HotKeyId,
        target: Ref,
        options: u32,
        registered: *mut Ref,
    ) -> i32;
    pub fn UnregisterEventHotKey(hot_key: Ref) -> i32;
    /// The caller has to release the list.
    pub fn CopySymbolicHotKeys(list: *mut *mut SymbolicHotKeys) -> i32;

    /// The caller has to release the source. Only on the main thread, like the next two: the
    /// system ends programs that call them elsewhere.
    pub fn TISCopyCurrentKeyboardLayoutInputSource() -> *mut CFType;
    /// The layout macOS uses for shortcuts when the current one has no Latin letters.
    pub fn TISCopyCurrentASCIICapableKeyboardLayoutInputSource() -> *mut CFType;
    pub fn TISGetInputSourceProperty(source: &CFType, key: &CFString) -> *mut c_void;
    pub static kTISPropertyUnicodeKeyLayoutData: &'static CFString;

    pub fn LMGetKbdType() -> u8;
    /// `modifiers` are those above, shifted right by eight bits.
    pub fn UCKeyTranslate(
        layout: *const c_void,
        code: u16,
        action: u16,
        modifiers: u32,
        keyboard_type: u32,
        options: u32,
        dead_keys: *mut u32,
        max_length: usize,
        length: *mut usize,
        text: *mut u16,
    ) -> i32;
}
