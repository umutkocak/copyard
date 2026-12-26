//! Reads key messages of the interface thread before its windows get them.

use std::{cell::RefCell, rc::Rc};

use windows::Win32::{
    Foundation::{LPARAM, LRESULT, WPARAM},
    System::Threading::GetCurrentThreadId,
    UI::{
        Input::KeyboardAndMouse::{
            GetKeyState, GetKeyboardLayout, GetKeyboardLayoutList, HKL, MAPVK_VK_TO_VSC, MAPVK_VSC_TO_VK_EX,
            MapVirtualKeyExW, ToUnicodeEx, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END,
            VK_ESCAPE, VK_F1, VK_F24, VK_HOME, VK_INSERT, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_LWIN,
            VK_MENU, VK_NEXT, VK_PRIOR, VK_PROCESSKEY, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU, VK_RSHIFT,
            VK_RWIN, VK_SHIFT, VK_SNAPSHOT, VK_SPACE, VK_TAB, VK_UP,
        },
        WindowsAndMessaging::{
            CallNextHookEx, HC_ACTION, HHOOK, MSG, PM_REMOVE, SetWindowsHookExW, UnhookWindowsHookEx,
            WH_GETMESSAGE, WM_KEYDOWN, WM_KEYUP, WM_NULL, WM_SYSKEYDOWN, WM_SYSKEYUP,
        },
    },
};

use super::hotkey::{LEFT_OF_ONE, virtual_key};
use crate::{
    Error, Result,
    hotkey::{Key, Shortcut},
    recorder::{Modifiers, Press},
};

type OnPress = Rc<dyn Fn(Press)>;

thread_local! {
    /// Who wants the keys of this thread.
    static LISTENER: RefCell<Option<OnPress>> = const { RefCell::new(None) };
}

pub struct Recorder {
    hook: HHOOK,
    listener: OnPress,
}

impl Recorder {
    pub fn start(on_press: impl Fn(Press) + 'static) -> Result<Recorder> {
        let thread = unsafe { GetCurrentThreadId() };
        let hook = unsafe { SetWindowsHookExW(WH_GETMESSAGE, Some(on_message), None, thread) }
            .map_err(|error| Error::System(error.to_string()))?;
        let listener: OnPress = Rc::new(on_press);
        LISTENER.set(Some(listener.clone()));
        Ok(Recorder { hook, listener })
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        // A new recorder can be there before the old one goes. It keeps its listener.
        let is_own = |listener: &OnPress| Rc::ptr_eq(listener, &self.listener);
        if LISTENER.with_borrow(|listener| listener.as_ref().is_some_and(is_own)) {
            LISTENER.take();
        }
        // Fails only when the hook is gone already.
        let _ = unsafe { UnhookWindowsHookEx(self.hook) };
    }
}

unsafe extern "system" fn on_message(code: i32, removed: WPARAM, message: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 && removed.0 as u32 == PM_REMOVE.0 {
        // SAFETY: Windows hands this hook a message it may change.
        let message = unsafe { &mut *(message.0 as *mut MSG) };
        if take(message) {
            // Nobody else reacts to the key: no menu opens, and nothing is typed.
            message.message = WM_NULL;
        }
    }
    unsafe { CallNextHookEx(None, code, removed, message) }
}

/// Reports a message about a key. Returns `false` for every other message.
fn take(message: &MSG) -> bool {
    let down = match message.message {
        WM_KEYDOWN | WM_SYSKEYDOWN => true,
        WM_KEYUP | WM_SYSKEYUP => false,
        _ => return false,
    };
    let Some(listener) = LISTENER.with_borrow(Clone::clone) else { return false };
    let stroke = Stroke::read(message);
    if let Some(press) = stroke.press(down, held(), unsafe { GetKeyboardLayout(0) }) {
        listener(press);
    }
    true
}

/// One key in a message.
#[derive(Clone, Copy)]
struct Stroke {
    key: VIRTUAL_KEY,
    /// Where the key is on the keyboard.
    scan_code: u32,
    /// It was down before, so this only repeats it.
    repeated: bool,
}

impl Stroke {
    fn read(message: &MSG) -> Stroke {
        let details = message.lParam.0;
        Stroke {
            key: VIRTUAL_KEY(message.wParam.0 as u16),
            scan_code: (details >> 16) as u32 & 0xff,
            repeated: details & (1 << 30) != 0,
        }
    }

    fn press(self, down: bool, mut held: Modifiers, layout: HKL) -> Option<Press> {
        if let Some(modifier) = modifier(&mut held, self.key) {
            // The state may still be the one from before this message.
            *modifier = down;
            return (!down || !self.repeated).then_some(Press::Held(held));
        }
        // Windows keeps the press of Print Screen for itself and only tells when it goes up.
        let counts = if self.key == VK_SNAPSHOT { !down } else { down && !self.repeated };
        counts.then(|| match name(self.key, self.scan_code, layout) {
            Some(key) => Press::Key(Shortcut {
                ctrl: held.ctrl,
                alt: held.alt,
                shift: held.shift,
                meta: held.meta,
                key,
            }),
            None => Press::Other,
        })
    }
}

fn modifier(held: &mut Modifiers, key: VIRTUAL_KEY) -> Option<&mut bool> {
    match key {
        VK_CONTROL | VK_LCONTROL | VK_RCONTROL => Some(&mut held.ctrl),
        VK_MENU | VK_LMENU | VK_RMENU => Some(&mut held.alt),
        VK_SHIFT | VK_LSHIFT | VK_RSHIFT => Some(&mut held.shift),
        VK_LWIN | VK_RWIN => Some(&mut held.meta),
        _ => None,
    }
}

fn held() -> Modifiers {
    let down = |key: VIRTUAL_KEY| unsafe { GetKeyState(key.0.into()) } < 0;
    Modifiers {
        ctrl: down(VK_CONTROL),
        alt: down(VK_MENU),
        shift: down(VK_SHIFT),
        meta: down(VK_LWIN) || down(VK_RWIN),
    }
}

/// The name a key has in shortcuts. Only names that lead back to the same key count, so the
/// shortcut that is registered later is the one that was pressed.
fn name(key: VIRTUAL_KEY, scan_code: u32, layout: HKL) -> Option<Key> {
    let key = match key {
        // An input method has the key. Its place still says which one it is.
        VK_PROCESSKEY => {
            VIRTUAL_KEY(unsafe { MapVirtualKeyExW(scan_code, MAPVK_VSC_TO_VK_EX, Some(layout)) } as u16)
        }
        key => key,
    };
    let name = match key {
        VK_SPACE => Key::Space,
        VK_TAB => Key::Tab,
        VK_RETURN => Key::Enter,
        VK_ESCAPE => Key::Escape,
        VK_BACK => Key::Backspace,
        VK_DELETE => Key::Delete,
        VK_INSERT => Key::Insert,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_PRIOR => Key::PageUp,
        VK_NEXT => Key::PageDown,
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VK_LEFT => Key::Left,
        VK_RIGHT => Key::Right,
        VK_SNAPSHOT => Key::PrintScreen,
        VIRTUAL_KEY(code) if (VK_F1.0..=VK_F24.0).contains(&code) => {
            Key::Function((code - VK_F1.0 + 1) as u8)
        }
        // Digits and the letters A to Z have the code of their character on every keyboard.
        VIRTUAL_KEY(code @ (0x30..=0x39 | 0x41..=0x5a)) => Key::Char(char::from(code as u8)),
        _ if scan_code == LEFT_OF_ONE => Key::Backquote,
        _ => typed_name(key, scan_code, layout)?,
    };
    (virtual_key(name, layout) == Some(key)).then_some(name)
}

/// The name of a key that is only known by what it types: ş, ğ, İ, a comma.
fn typed_name(key: VIRTUAL_KEY, scan_code: u32, layout: HKL) -> Option<Key> {
    let plain = typed(key, scan_code, &[], layout)?;
    match plain {
        '-' => return Some(Key::Minus),
        '=' => return Some(Key::Equal),
        ',' => return Some(Key::Comma),
        '.' => return Some(Key::Period),
        '/' => return Some(Key::Slash),
        ';' => return Some(Key::Semicolon),
        _ => {}
    }
    // With Shift a letter is a capital, which is its name. That also tells the Turkish i from
    // the ı, which share one capital everywhere else.
    typed(key, scan_code, &[VK_SHIFT], layout).filter(|letter| letter.is_alphabetic()).map(Key::Char)
}

/// The character a key types while `held` are down.
fn typed(key: VIRTUAL_KEY, scan_code: u32, held: &[VIRTUAL_KEY], layout: HKL) -> Option<char> {
    /// Leaves an accent that waits for its letter alone.
    const KEEP_STATE: u32 = 4;
    let mut state = [0_u8; 256];
    for key in held {
        state[key.0 as usize] = 0x80;
    }
    let mut text = [0_u16; 8];
    let length = unsafe { ToUnicodeEx(key.0.into(), scan_code, &state, &mut text, KEEP_STATE, Some(layout)) };
    // A negative length is an accent on its own.
    let text = text.get(..length.unsigned_abs() as usize)?;
    let mut characters = char::decode_utf16(text.iter().copied());
    match (characters.next(), characters.next()) {
        (Some(Ok(character)), None) if !character.is_control() => Some(character),
        _ => None,
    }
}

/// The key that types a letter without AltGr, found by asking every key.
pub(super) fn key_of_letter(letter: char, layout: HKL) -> Option<VIRTUAL_KEY> {
    if !letter.is_alphabetic() {
        return None;
    }
    // From the row of digits to the key between Shift and Z.
    (0x02..=0x56).find_map(|scan_code| {
        let key =
            VIRTUAL_KEY(unsafe { MapVirtualKeyExW(scan_code, MAPVK_VSC_TO_VK_EX, Some(layout)) } as u16);
        let types = |held: &[VIRTUAL_KEY]| typed(key, scan_code, held, layout) == Some(letter);
        (types(&[]) || types(&[VK_SHIFT])).then_some(key)
    })
}

pub fn typed_by(shortcut: &Shortcut) -> Option<char> {
    let layout = unsafe { GetKeyboardLayout(0) };
    typed_with_alt_gr(shortcut, layout)
}

pub fn typed_on_any_keyboard(shortcut: &Shortcut) -> Option<char> {
    loaded_layouts().into_iter().find_map(|layout| typed_with_alt_gr(shortcut, layout))
}

fn loaded_layouts() -> Vec<HKL> {
    let count = unsafe { GetKeyboardLayoutList(None) };
    let mut layouts = vec![HKL::default(); count.max(0) as usize];
    let count = unsafe { GetKeyboardLayoutList(Some(&mut layouts)) };
    layouts.truncate(count.max(0) as usize);
    layouts
}

fn typed_with_alt_gr(shortcut: &Shortcut, layout: HKL) -> Option<char> {
    let key = virtual_key(shortcut.key, layout)?;
    let scan_code = unsafe { MapVirtualKeyExW(key.0.into(), MAPVK_VK_TO_VSC, Some(layout)) };
    let mut held = vec![VK_CONTROL, VK_MENU];
    held.extend(shortcut.shift.then_some(VK_SHIFT));
    typed(key, scan_code, &held, layout).filter(|character| !character.is_whitespace())
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use windows::Win32::UI::{
        Input::KeyboardAndMouse::SetKeyboardState,
        WindowsAndMessaging::{PeekMessageW, PostThreadMessageW, WM_CHAR},
    };

    use super::*;

    /// The Turkish Q keyboard, on computers that have it.
    fn turkish_q() -> Option<HKL> {
        const TURKISH: usize = 0x041f;
        let found = loaded_layouts().into_iter().find(|layout| layout.0 as usize == TURKISH << 16 | TURKISH);
        if found.is_none() {
            eprintln!("skipped: this computer has no Turkish Q keyboard");
        }
        found
    }

    /// What the key at this place of the keyboard is called.
    fn name_at(scan_code: u32, layout: HKL) -> Option<Key> {
        let key = unsafe { MapVirtualKeyExW(scan_code, MAPVK_VSC_TO_VK_EX, Some(layout)) };
        name(VIRTUAL_KEY(key as u16), scan_code, layout)
    }

    #[test]
    fn turkish_keys_keep_their_names() {
        let Some(layout) = turkish_q() else { return };
        // Scan codes say where a key is: the first row starts at 0x10, the second at 0x1e.
        for (scan_code, key) in [
            (0x10, Key::Char('Q')),
            (0x17, Key::Char('I')),
            (0x1a, Key::Char('Ğ')),
            (0x1b, Key::Char('Ü')),
            (0x1f, Key::Char('S')),
            (0x27, Key::Char('Ş')),
            (0x28, Key::Char('İ')),
            (0x2f, Key::Char('V')),
            (0x33, Key::Char('Ö')),
            (0x34, Key::Char('Ç')),
            (0x35, Key::Period),
            (0x2b, Key::Comma),
            (0x08, Key::Char('7')),
            (0x0d, Key::Minus),
            (LEFT_OF_ONE, Key::Backquote),
        ] {
            assert_eq!(name_at(scan_code, layout), Some(key), "{scan_code:#x}");
        }
        // The key right of 0 types a star, which has no name in shortcuts.
        assert_eq!(name_at(0x0c, layout), None);
    }

    #[test]
    fn turkish_alt_gr_types_characters() {
        let Some(layout) = turkish_q() else { return };
        let typed = |keys: &str| typed_with_alt_gr(&keys.parse().unwrap(), layout);
        assert_eq!(typed("ctrl+alt+q"), Some('@'));
        assert_eq!(typed("ctrl+alt+e"), Some('€'));
        assert_eq!(typed("ctrl+alt+3"), Some('#'));
        assert_eq!(typed("ctrl+alt+v"), None);
        assert_eq!(typed("ctrl+alt+f5"), None);
    }

    #[test]
    fn a_character_of_any_keyboard_is_found() {
        let layouts = loaded_layouts();
        assert!(!layouts.is_empty());
        for letter in 'a'..='z' {
            for keys in [format!("ctrl+alt+{letter}"), format!("ctrl+alt+shift+{letter}")] {
                let shortcut = keys.parse().unwrap();
                let is_typed = layouts.iter().any(|layout| typed_with_alt_gr(&shortcut, *layout).is_some());
                assert_eq!(typed_on_any_keyboard(&shortcut).is_some(), is_typed, "{keys}");
            }
        }
    }

    #[test]
    fn every_name_leads_back_to_its_key_on_all_keyboards() {
        for layout in loaded_layouts() {
            for scan_code in 0x02..0x58 {
                let Some(name) = name_at(scan_code, layout) else { continue };
                let key = unsafe { MapVirtualKeyExW(scan_code, MAPVK_VSC_TO_VK_EX, Some(layout)) };
                assert_eq!(virtual_key(name, layout), Some(VIRTUAL_KEY(key as u16)), "{name:?}");
            }
        }
    }

    /// Puts a key message into the queue of this thread only.
    fn post(message: u32, key: VIRTUAL_KEY, repeated: bool) {
        let scan_code = unsafe { MapVirtualKeyExW(key.0.into(), MAPVK_VK_TO_VSC, None) } as isize;
        let details = scan_code << 16 | isize::from(repeated) << 30;
        let thread = unsafe { GetCurrentThreadId() };
        unsafe { PostThreadMessageW(thread, message, WPARAM(key.0.into()), LPARAM(details)) }.unwrap();
    }

    /// Reads all messages the way a message loop does, and returns what is left of them.
    fn pump() -> Vec<u32> {
        let mut message = MSG::default();
        let mut seen = Vec::new();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            seen.push(message.message);
        }
        seen
    }

    /// Sets which keys are down, for this thread only.
    fn hold(keys: &[VIRTUAL_KEY]) {
        let mut state = [0_u8; 256];
        for key in keys {
            state[key.0 as usize] = 0x80;
        }
        unsafe { SetKeyboardState(&state) }.unwrap();
    }

    #[test]
    fn a_recorder_sees_every_key_and_nobody_else_does() {
        // The queue has to exist before something is posted to it.
        pump();
        let pressed = Rc::new(RefCell::new(Vec::new()));
        let recorder = {
            let pressed = pressed.clone();
            Recorder::start(move |press| pressed.borrow_mut().push(press)).unwrap()
        };
        let v = VIRTUAL_KEY(b'V'.into());
        let ctrl = Modifiers { ctrl: true, ..Modifiers::default() };
        let both = Modifiers { shift: true, ..ctrl };

        hold(&[VK_CONTROL]);
        post(WM_KEYDOWN, VK_CONTROL, false);
        post(WM_KEYDOWN, VK_CONTROL, true);
        post(WM_CHAR, v, false);
        assert_eq!(pump(), [WM_NULL, WM_NULL, WM_CHAR]);
        assert_eq!(pressed.take(), [Press::Held(ctrl)]);

        hold(&[VK_CONTROL, VK_SHIFT]);
        post(WM_KEYDOWN, VK_SHIFT, false);
        post(WM_KEYDOWN, v, false);
        post(WM_KEYDOWN, v, true);
        assert_eq!(pump(), [WM_NULL; 3]);
        assert_eq!(pressed.take(), [Press::Held(both), Press::Key("ctrl+shift+v".parse().unwrap())]);

        hold(&[VK_CONTROL]);
        post(WM_KEYUP, VK_SNAPSHOT, false);
        post(WM_SYSKEYDOWN, VK_F1, false);
        assert_eq!(pump(), [WM_NULL; 2]);
        let keys = ["ctrl+printscreen", "ctrl+f1"].map(|keys| Press::Key(keys.parse().unwrap()));
        assert_eq!(pressed.take(), keys);

        drop(recorder);
        post(WM_KEYDOWN, v, false);
        assert_eq!(pump(), [WM_KEYDOWN]);
        assert_eq!(pressed.take(), []);
        hold(&[]);
    }

    #[test]
    fn a_new_recorder_keeps_listening_when_the_old_one_goes() {
        pump();
        let heard = Rc::new(Cell::new(0));
        let count = heard.clone();
        let old = Recorder::start(|_| {}).unwrap();
        let new = Recorder::start(move |_| count.set(count.get() + 1)).unwrap();
        drop(old);
        post(WM_KEYDOWN, VIRTUAL_KEY(b'A'.into()), false);
        assert_eq!((pump(), heard.get()), (vec![WM_NULL], 1));
        drop(new);
        post(WM_KEYDOWN, VIRTUAL_KEY(b'A'.into()), false);
        assert_eq!((pump(), heard.get()), (vec![WM_KEYDOWN], 1));
    }

    #[test]
    fn letting_go_of_a_modifier_is_told() {
        let held = Cell::new(Modifiers { ctrl: true, shift: true, ..Modifiers::default() });
        let stroke = Stroke { key: VK_LSHIFT, scan_code: 0x2a, repeated: true };
        let layout = unsafe { GetKeyboardLayout(0) };
        let ctrl = Modifiers { ctrl: true, ..Modifiers::default() };
        assert_eq!(stroke.press(false, held.get(), layout), Some(Press::Held(ctrl)));
    }
}
