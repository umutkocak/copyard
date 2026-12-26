use std::sync::mpsc::{Receiver, Sender, channel};

use windows::{
    Win32::{
        Foundation::{ERROR_HOTKEY_ALREADY_REGISTERED, HWND, LRESULT},
        UI::{
            Input::KeyboardAndMouse::{
                GetKeyboardLayout, HKL, HOT_KEY_MODIFIERS, MAPVK_VSC_TO_VK_EX, MOD_ALT, MOD_CONTROL,
                MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, MapVirtualKeyExW, RegisterHotKey, UnregisterHotKey,
                VIRTUAL_KEY, VK_BACK, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_F1, VK_HOME, VK_INSERT,
                VK_LEFT, VK_NEXT, VK_OEM_1, VK_OEM_2, VK_OEM_3, VK_OEM_COMMA, VK_OEM_MINUS, VK_OEM_PERIOD,
                VK_OEM_PLUS, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SNAPSHOT, VK_SPACE, VK_TAB, VK_UP,
                VkKeyScanExW,
            },
            WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, WM_HOTKEY},
        },
    },
    core::HRESULT,
};

use super::message_window::{Kind, MessageWindow, WM_OWN};
use crate::hotkey::{HotkeyError, Key, Shortcut};

/// Scan code of the key left of 1.
pub(super) const LEFT_OF_ONE: u32 = 0x29;

/// Windows delivers a shortcut to the thread that registered it, so one thread does both.
pub struct Hotkeys {
    requests: Sender<Request>,
    window: MessageWindow,
}

struct Request {
    slot: u32,
    shortcut: Option<Shortcut>,
    answer: Sender<Result<(), HotkeyError>>,
}

impl Hotkeys {
    pub fn new(on_press: impl Fn(u32) + Send + 'static) -> Result<Hotkeys, HotkeyError> {
        let (requests, incoming) = channel();
        let window = MessageWindow::spawn("copyard-hotkeys", Kind::MessageOnly, move |window| {
            Ok(move |message, wparam: windows::Win32::Foundation::WPARAM, _| {
                match message {
                    WM_HOTKEY => on_press(wparam.0 as u32),
                    WM_OWN => serve(&incoming, window.hwnd()),
                    _ => return None,
                }
                Some(LRESULT(0))
            })
        })
        .map_err(unsupported)?;
        Ok(Hotkeys { requests, window })
    }

    pub fn set(&self, slot: u32, shortcut: Option<Shortcut>) -> Result<(), HotkeyError> {
        if self.window.runs_here() {
            return register(self.window.id().hwnd(), slot, shortcut);
        }
        // Waiting on a channel, unlike SendMessage, does not let other messages in, so the
        // interface that calls this is not entered a second time.
        let gone = || HotkeyError::Unsupported("the shortcut thread has ended".to_owned());
        let (answer, result) = channel();
        self.requests.send(Request { slot, shortcut, answer }).map_err(|_| gone())?;
        self.window.id().post(WM_OWN, 0, 0).map_err(unsupported)?;
        result.recv().map_err(|_| gone())?
    }
}

fn unsupported(error: windows::core::Error) -> HotkeyError {
    HotkeyError::Unsupported(error.to_string())
}

fn serve(requests: &Receiver<Request>, window: HWND) {
    while let Ok(request) = requests.try_recv() {
        let _ = request.answer.send(register(window, request.slot, request.shortcut));
    }
}

fn register(window: HWND, slot: u32, shortcut: Option<Shortcut>) -> Result<(), HotkeyError> {
    let id = slot as i32;
    // Fails when the slot was empty, which is fine.
    let _ = unsafe { UnregisterHotKey(Some(window), id) };
    let Some(shortcut) = shortcut else {
        return Ok(());
    };
    let key = virtual_key(shortcut.key, current_layout())
        .ok_or_else(|| HotkeyError::Unsupported("the keyboard does not have this key".to_owned()))?;
    let result = unsafe { RegisterHotKey(Some(window), id, modifiers(&shortcut), key.0.into()) };
    result.map_err(|error| {
        if error.code() == HRESULT::from_win32(ERROR_HOTKEY_ALREADY_REGISTERED.0) {
            HotkeyError::Taken
        } else {
            unsupported(error)
        }
    })
}

fn modifiers(shortcut: &Shortcut) -> HOT_KEY_MODIFIERS {
    [
        (shortcut.ctrl, MOD_CONTROL),
        (shortcut.alt, MOD_ALT),
        (shortcut.shift, MOD_SHIFT),
        (shortcut.meta, MOD_WIN),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .fold(MOD_NOREPEAT, |all, (_, modifier)| all | modifier)
}

/// The keyboard layout of the window in front. The layout of our own thread is the one from
/// when it started.
fn current_layout() -> HKL {
    unsafe { GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None)) }
}

pub(super) fn virtual_key(key: Key, layout: HKL) -> Option<VIRTUAL_KEY> {
    Some(match key {
        Key::Char(letter) if letter.is_ascii_alphanumeric() => {
            VIRTUAL_KEY(letter.to_ascii_uppercase() as u16)
        }
        // Letters outside A to Z sit on different keys in every layout.
        Key::Char(letter) => key_typing(letter, layout)?,
        Key::Function(number @ 1..=24) => VIRTUAL_KEY(VK_F1.0 + u16::from(number) - 1),
        Key::Function(_) => return None,
        Key::Space => VK_SPACE,
        Key::Tab => VK_TAB,
        Key::Enter => VK_RETURN,
        Key::Escape => VK_ESCAPE,
        Key::Backspace => VK_BACK,
        Key::Delete => VK_DELETE,
        Key::Insert => VK_INSERT,
        Key::Home => VK_HOME,
        Key::End => VK_END,
        Key::PageUp => VK_PRIOR,
        Key::PageDown => VK_NEXT,
        Key::Up => VK_UP,
        Key::Down => VK_DOWN,
        Key::Left => VK_LEFT,
        Key::Right => VK_RIGHT,
        Key::PrintScreen => VK_SNAPSHOT,
        Key::Backquote => match unsafe { MapVirtualKeyExW(LEFT_OF_ONE, MAPVK_VSC_TO_VK_EX, Some(layout)) } {
            0 => VK_OEM_3,
            key => VIRTUAL_KEY(key as u16),
        },
        Key::Minus => key_typing('-', layout).unwrap_or(VK_OEM_MINUS),
        Key::Equal => key_typing('=', layout).unwrap_or(VK_OEM_PLUS),
        Key::Comma => key_typing(',', layout).unwrap_or(VK_OEM_COMMA),
        Key::Period => key_typing('.', layout).unwrap_or(VK_OEM_PERIOD),
        Key::Slash => key_typing('/', layout).unwrap_or(VK_OEM_2),
        Key::Semicolon => key_typing(';', layout).unwrap_or(VK_OEM_1),
    })
}

/// The key that types a character without a modifier, or with Shift for a capital letter.
fn key_typing(letter: char, layout: HKL) -> Option<VIRTUAL_KEY> {
    let unit = u16::try_from(u32::from(letter)).ok()?;
    let [key, modifiers] = unsafe { VkKeyScanExW(unit, layout) }.to_le_bytes();
    let reachable = modifiers == 0 || modifiers == 1 && letter.is_alphabetic();
    if key != 0xff && reachable {
        return Some(VIRTUAL_KEY(key.into()));
    }
    // Windows names only one way to type a letter. For the Turkish "İ" that is AltGr+Shift+I,
    // although the letter has a key of its own.
    super::recorder::key_of_letter(letter, layout)
}

#[cfg(test)]
mod tests {
    use std::{
        sync::{Arc, Weak},
        time::Duration,
    };

    use super::*;

    fn code(key: Key) -> Option<u16> {
        virtual_key(key, current_layout()).map(|key| key.0)
    }

    #[test]
    fn keys_have_their_windows_codes() {
        assert_eq!(code(Key::Char('V')), Some(0x56));
        assert_eq!(code(Key::Char('7')), Some(0x37));
        assert_eq!(code(Key::Function(1)), Some(0x70));
        assert_eq!(code(Key::Function(24)), Some(0x87));
        assert_eq!(code(Key::Function(25)), None);
        assert_eq!(code(Key::Char('漢')), None);
        for key in
            [Key::Backquote, Key::Minus, Key::Equal, Key::Comma, Key::Period, Key::Slash, Key::Semicolon]
        {
            assert!(code(key).is_some_and(|code| code != 0), "{key:?}");
        }
    }

    #[test]
    fn modifiers_are_combined() {
        let shortcut: Shortcut = "ctrl+shift+v".parse().unwrap();
        assert_eq!(modifiers(&shortcut), MOD_NOREPEAT | MOD_CONTROL | MOD_SHIFT);
        let shortcut: Shortcut = "win+alt+v".parse().unwrap();
        assert_eq!(modifiers(&shortcut), MOD_NOREPEAT | MOD_WIN | MOD_ALT);
    }

    // The shortcut is one no keyboard can press, and it is released right away.
    #[test]
    fn a_shortcut_has_one_owner_at_a_time() {
        let shortcut: Option<Shortcut> = "ctrl+alt+shift+f23".parse().ok();
        let first = Hotkeys::new(|_| {}).unwrap();
        let second = Hotkeys::new(|_| {}).unwrap();
        assert_eq!(first.set(1, shortcut), Ok(()));
        assert_eq!(first.set(1, shortcut), Ok(()));
        assert_eq!(second.set(1, shortcut), Err(HotkeyError::Taken));
        assert_eq!(first.set(1, None), Ok(()));
        assert_eq!(second.set(7, shortcut), Ok(()));
        drop(second);
        assert_eq!(first.set(2, shortcut), Ok(()));
    }

    #[test]
    fn a_press_may_change_shortcuts() {
        let (sender, results) = channel();
        let hotkeys = Arc::new_cyclic(|hotkeys: &Weak<Hotkeys>| {
            let hotkeys = hotkeys.clone();
            let on_press = move |slot| {
                let result = hotkeys.upgrade().map(|hotkeys| hotkeys.set(slot, None));
                sender.send(result).unwrap();
            };
            Hotkeys::new(on_press).unwrap()
        });
        hotkeys.window.id().post(WM_HOTKEY, 3, 0).unwrap();
        let result = results.recv_timeout(Duration::from_secs(10));
        assert_eq!(result, Ok(Some(Ok(()))));
    }

    #[test]
    fn a_press_reports_its_slot() {
        let (pressed, presses) = channel();
        let hotkeys = Hotkeys::new(move |slot| pressed.send(slot).unwrap()).unwrap();
        hotkeys.window.id().post(WM_HOTKEY, 3, 0).unwrap();
        assert_eq!(presses.recv(), Ok(3));
    }
}
