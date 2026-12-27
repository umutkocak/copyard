use std::{
    thread,
    time::{Duration, Instant},
};

use windows::Win32::{
    Foundation::{LPARAM, WPARAM},
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, GetKeyboardLayout, HKL, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
            KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC_EX, MapVirtualKeyExW, SendInput,
            VIRTUAL_KEY, VK_INSERT, VK_LCONTROL, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_RCONTROL, VK_RMENU,
            VK_RSHIFT, VK_RWIN, VK_V,
        },
        WindowsAndMessaging::{
            GUITHREADINFO, GetGUIThreadInfo, GetWindowThreadProcessId, PostMessageW, WM_COMMAND,
        },
    },
};

use super::{
    foreground::{Target, class_name},
    hotkey::virtual_key,
};
use crate::{Error, Result, hotkey::Key};

/// How long to wait for the user to let go of the keys that opened the panel.
const RELEASE: Duration = Duration::from_millis(400);

/// How long a program may take to give the keyboard to one of its windows.
pub const FOCUS: Duration = Duration::from_millis(200);

/// The frame around a packaged app. It passes the keyboard on to the app inside.
const FRAME: &str = "ApplicationFrameWindow";

pub const MODIFIERS: [VIRTUAL_KEY; 8] =
    [VK_LCONTROL, VK_RCONTROL, VK_LSHIFT, VK_RSHIFT, VK_LMENU, VK_RMENU, VK_LWIN, VK_RWIN];

/// The classic console window.
const CONSOLE: &str = "ConsoleWindowClass";
/// "Paste" in the menu of the classic console.
const CONSOLE_PASTE: usize = 0xfff1;

/// Windows where Ctrl+V is no paste, or only sometimes: it belongs to the program inside a
/// terminal, scrolls in Emacs and selects in Vim. Shift+Insert pastes in all of them.
/// Ctrl+Shift+V would too, but it is Copyard's own shortcut.
const SHIFT_INSERT: [&str; 8] = [
    "CASCADIA_HOSTING_WINDOW_CLASS", // Windows Terminal
    "mintty",                        // Git Bash, Cygwin, MSYS2
    "PuTTY",
    "KiTTY",
    "VirtualConsoleClass", // ConEmu, Cmder
    "org.wezfurlong.wezterm",
    "Emacs",
    "Vim",
];
/// The same for terminals whose window class says nothing, because many programs have it.
const SHIFT_INSERT_PROGRAMS: [&str; 3] = ["alacritty.exe", "hyper.exe", "tabby.exe"];

/// The clipboard of the other computer follows a moment later.
const REMOTE_PROGRAMS: [&str; 4] = ["mstsc.exe", "msrdc.exe", "msrdcw.exe", "vmconnect.exe"];
const REMOTE_DELAY: Duration = Duration::from_millis(150);

/// What makes a window paste.
#[derive(Debug, PartialEq, Eq)]
enum Method {
    /// A menu command. It works whatever runs in the console and needs no key press.
    ConsoleCommand,
    Keys {
        modifier: VIRTUAL_KEY,
        key: VIRTUAL_KEY,
    },
}

impl Method {
    /// Takes the class of the window and the file name of its program in lower case.
    fn of(class: &str, program: &str) -> Method {
        if class == CONSOLE {
            Method::ConsoleCommand
        } else if SHIFT_INSERT.contains(&class) || SHIFT_INSERT_PROGRAMS.contains(&program) {
            Method::Keys { modifier: VK_LSHIFT, key: VK_INSERT }
        } else {
            Method::Keys { modifier: VK_LCONTROL, key: VK_V }
        }
    }
}

pub fn paste_into(target: &Target) -> Result<()> {
    let start = Instant::now();
    if !target.exists() {
        return Err(Error::TargetGone);
    }
    if target.is_out_of_reach() {
        // The user can still paste there, and should not have to look for the window.
        target.activate();
        return Err(Error::TargetElevated);
    }
    if !target.activate() {
        return Err(not_in_front());
    }
    let in_front = start.elapsed();
    let program = target.program();
    if REMOTE_PROGRAMS.contains(&program.as_str()) {
        thread::sleep(REMOTE_DELAY);
    }
    match Method::of(&target.class_name(), &program) {
        Method::ConsoleCommand => unsafe {
            let command = WPARAM(CONSOLE_PASTE);
            Ok(PostMessageW(Some(target.hwnd()), WM_COMMAND, command, LPARAM(0))?)
        },
        Method::Keys { modifier, key } => {
            wait_for_focus(FOCUS);
            let focused = start.elapsed();
            let layout = layout_of(target);
            let held = wait_for_release(modifier, RELEASE);
            let released = start.elapsed();
            let strokes = strokes(modifier, key, &held, layout);
            // The last chance to notice that another window came up while waiting.
            if !target.is_in_front() {
                return Err(not_in_front());
            }
            send(&strokes)?;
            log::debug!(
                "paste: in front after {in_front:?}, with the keyboard after {focused:?}, \
                 other keys up after {released:?}, pressed after {:?}",
                start.elapsed(),
            );
            Ok(())
        }
    }
}

pub fn press(target: &Target, key: Key) -> Result<()> {
    if target.is_out_of_reach() {
        return Err(Error::TargetElevated);
    }
    if !target.activate() {
        return Err(not_in_front());
    }
    wait_for_focus(FOCUS);
    let layout = layout_of(target);
    let key = virtual_key(key, layout)
        .ok_or(Error::Unsupported(copyard_core::mark!("this keyboard has no such key")))?;
    let held = wait_for_release(VK_LCONTROL, RELEASE);
    if !target.is_in_front() {
        return Err(not_in_front());
    }
    send(&strokes_alone(key, &held, layout))
}

pub fn layout_of(target: &Target) -> HKL {
    unsafe { GetKeyboardLayout(GetWindowThreadProcessId(target.hwnd(), None)) }
}

pub fn not_in_front() -> Error {
    Error::System("the window to paste into did not come to the front".to_owned())
}

/// Waits until the program in front has given the keyboard to one of its windows. It does so
/// on its own after it came to the front, and a key that is pressed before that can get lost.
/// Some programs never do, so this is no reason to give up.
pub fn wait_for_focus(limit: Duration) {
    let start = Instant::now();
    while !has_focus() && start.elapsed() < limit {
        thread::sleep(Duration::from_millis(2));
    }
}

fn has_focus() -> bool {
    let mut info = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    // 0 stands for the thread of the window in front.
    let is_known = unsafe { GetGUIThreadInfo(0, &mut info) }.is_ok();
    is_known && !info.hwndFocus.is_invalid() && class_name(info.hwndFocus) != FRAME
}

/// Waits until no modifier key is down except the one the paste needs, and returns those
/// that are down in the end.
fn wait_for_release(needed: VIRTUAL_KEY, limit: Duration) -> Vec<VIRTUAL_KEY> {
    let start = Instant::now();
    loop {
        // The highest bit, which makes the number negative, says that a key is down.
        let is_down = |key: &VIRTUAL_KEY| unsafe { GetAsyncKeyState(key.0.into()) } < 0;
        let held: Vec<VIRTUAL_KEY> = MODIFIERS.into_iter().filter(is_down).collect();
        let in_the_way = held.iter().any(|key| !is_same_modifier(*key, needed));
        if !in_the_way || start.elapsed() > limit {
            return held;
        }
        thread::sleep(Duration::from_millis(5));
    }
}

/// The key presses for one paste, with every other modifier in `held` let go first.
///
/// Our own modifier goes down before that: letting go of Alt or the Windows key alone would
/// open a menu. When the user holds it already, it is left alone. Otherwise somebody who
/// keeps Ctrl down and presses V again and again would type a "v" the second time.
fn strokes(modifier: VIRTUAL_KEY, key: VIRTUAL_KEY, held: &[VIRTUAL_KEY], layout: HKL) -> Vec<INPUT> {
    let press = |key| stroke(key, false, layout);
    let release = |key| stroke(key, true, layout);
    // On many keyboards the right Alt key is AltGr, which Windows reports as Ctrl and Alt.
    // Letting go of it lets go of that Ctrl key too, so ours has to go down once more.
    let has_alt_gr = held.contains(&VK_RMENU);
    let (ours, others): (Vec<VIRTUAL_KEY>, Vec<VIRTUAL_KEY>) =
        held.iter().partition(|held| is_same_modifier(**held, modifier));
    let needs_ours = ours.is_empty() || has_alt_gr;

    let mut strokes = Vec::new();
    if needs_ours {
        strokes.push(press(modifier));
    }
    strokes.extend(others.into_iter().map(release));
    if has_alt_gr {
        strokes.push(press(modifier));
    }
    strokes.extend([press(key), release(key)]);
    if needs_ours {
        strokes.push(release(modifier));
    }
    strokes
}

/// The key presses for one key without any modifier. With Ctrl still down, Tab would go to the
/// next tab of a browser. It goes down again afterwards, because the user still holds it and
/// may press V once more.
fn strokes_alone(key: VIRTUAL_KEY, held: &[VIRTUAL_KEY], layout: HKL) -> Vec<INPUT> {
    let press = |key: &VIRTUAL_KEY| stroke(*key, false, layout);
    let release = |key: &VIRTUAL_KEY| stroke(*key, true, layout);
    let (control, others): (Vec<VIRTUAL_KEY>, Vec<VIRTUAL_KEY>) =
        held.iter().partition(|held| is_same_modifier(**held, VK_LCONTROL));
    let mut strokes = Vec::new();
    if !others.is_empty() {
        // Letting go of Alt or the Windows key alone would open a menu.
        strokes.push(press(&VK_LCONTROL));
        strokes.extend(others.iter().map(release));
        strokes.push(release(&VK_LCONTROL));
    }
    strokes.extend(control.iter().map(release));
    strokes.extend([press(&key), release(&key)]);
    strokes.extend(control.iter().map(press));
    strokes
}

/// Whether both are the same modifier, on the left or on the right.
fn is_same_modifier(one: VIRTUAL_KEY, other: VIRTUAL_KEY) -> bool {
    // The left and the right key have neighbouring codes, the left one an even code for all
    // but the Windows keys, which are never `other`.
    one.0 & !1 == other.0 & !1
}

pub fn stroke(key: VIRTUAL_KEY, up: bool, layout: HKL) -> INPUT {
    let scan = unsafe { MapVirtualKeyExW(key.0.into(), MAPVK_VK_TO_VSC_EX, Some(layout)) };
    // Keys that came after the first PC keyboard have a prefix in their scan code. For Insert
    // Windows names the older key on the number pad, which types 0.
    let is_extended = scan & 0xff00 != 0 || key == VK_INSERT;
    let mut flags = Default::default();
    if is_extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    let key = KEYBDINPUT { wVk: key, wScan: (scan & 0xff) as u16, dwFlags: flags, ..Default::default() };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: key } }
}

/// Sends all strokes at once, so nothing the user types gets between them.
pub fn send(strokes: &[INPUT]) -> Result<()> {
    let sent = unsafe { SendInput(strokes, size_of::<INPUT>() as i32) };
    if sent as usize == strokes.len() {
        return Ok(());
    }
    Err(Error::System("Windows did not accept the key presses".to_owned()))
}

pub fn is_allowed() -> bool {
    true
}

pub fn request_permission() {}

pub fn permission_page() -> &'static str {
    ""
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::Input::KeyboardAndMouse::VK_TAB;

    use super::*;

    /// The keys with their scan codes, `-` for a release.
    fn described(modifier: VIRTUAL_KEY, key: VIRTUAL_KEY, held: &[VIRTUAL_KEY]) -> Vec<(i32, u16, bool)> {
        let layout = unsafe { GetKeyboardLayout(0) };
        strokes(modifier, key, held, layout)
            .iter()
            .map(|stroke| {
                let key = unsafe { stroke.Anonymous.ki };
                let sign = if key.dwFlags.contains(KEYEVENTF_KEYUP) { -1 } else { 1 };
                (sign * i32::from(key.wVk.0), key.wScan, key.dwFlags.contains(KEYEVENTF_EXTENDEDKEY))
            })
            .collect()
    }

    fn code(key: VIRTUAL_KEY) -> i32 {
        key.0.into()
    }

    #[test]
    fn control_v_in_one_batch() {
        let (control, v) = (code(VK_LCONTROL), code(VK_V));
        let strokes = described(VK_LCONTROL, VK_V, &[]);
        // Where the V is depends on the keyboard.
        let place = strokes[1].1;
        assert_ne!(place, 0);
        let expected =
            [(control, 0x1d, false), (v, place, false), (-v, place, false), (-control, 0x1d, false)];
        assert_eq!(strokes, expected);
    }

    #[test]
    fn keys_the_user_still_holds_are_let_go() {
        let keys = |held: &[VIRTUAL_KEY]| -> Vec<i32> {
            described(VK_LCONTROL, VK_V, held).into_iter().map(|(key, ..)| key).collect()
        };
        let (control, v) = (code(VK_LCONTROL), code(VK_V));
        let (shift, win) = (code(VK_RSHIFT), code(VK_LWIN));
        assert_eq!(keys(&[VK_RSHIFT, VK_LWIN]), [control, -shift, -win, v, -v, -control]);
        // Control is needed for the paste, so it stays as it is.
        assert_eq!(keys(&[VK_RCONTROL]), [v, -v]);
        assert_eq!(keys(&[VK_LCONTROL, VK_RSHIFT]), [-shift, v, -v]);
        let alt_gr = code(VK_RMENU);
        assert_eq!(keys(&[VK_LCONTROL, VK_RMENU]), [control, -alt_gr, control, v, -v, -control]);
    }

    #[test]
    fn a_key_alone_has_no_modifier() {
        let keys = |held: &[VIRTUAL_KEY]| -> Vec<i32> {
            let layout = unsafe { GetKeyboardLayout(0) };
            let sign = |stroke: &INPUT| {
                let key = unsafe { stroke.Anonymous.ki };
                let up = key.dwFlags.contains(KEYEVENTF_KEYUP);
                if up { -i32::from(key.wVk.0) } else { i32::from(key.wVk.0) }
            };
            strokes_alone(VK_TAB, held, layout).iter().map(sign).collect()
        };
        let (tab, control, shift) = (code(VK_TAB), code(VK_LCONTROL), code(VK_RSHIFT));
        let right = code(VK_RCONTROL);
        assert_eq!(keys(&[]), [tab, -tab]);
        assert_eq!(keys(&[VK_RCONTROL]), [-right, tab, -tab, right], "V may come once more");
        assert_eq!(keys(&[VK_RSHIFT]), [control, -shift, -control, tab, -tab]);
    }

    #[test]
    fn shift_insert_uses_the_real_insert_key() {
        let strokes = described(VK_LSHIFT, VK_INSERT, &[]);
        assert_eq!(strokes[1], (code(VK_INSERT), 0x52, true));
        assert_eq!(strokes[2], (-code(VK_INSERT), 0x52, true));
        assert!(!strokes[0].2 && !strokes[3].2);
    }

    #[test]
    fn the_window_decides_how_to_paste() {
        let control_v = Method::Keys { modifier: VK_LCONTROL, key: VK_V };
        let shift_insert = Method::Keys { modifier: VK_LSHIFT, key: VK_INSERT };
        assert_eq!(Method::of("Chrome_WidgetWin_1", "chrome.exe"), control_v);
        assert_eq!(Method::of("Chrome_WidgetWin_1", "tabby.exe"), shift_insert);
        assert_eq!(Method::of("mintty", "mintty.exe"), shift_insert);
        assert_eq!(Method::of("", ""), control_v);
        assert_eq!(Method::of("ConsoleWindowClass", "cmd.exe"), Method::ConsoleCommand);
    }

    #[test]
    fn left_and_right_are_the_same_modifier() {
        for (left, right) in [(VK_LSHIFT, VK_RSHIFT), (VK_LCONTROL, VK_RCONTROL), (VK_LMENU, VK_RMENU)] {
            assert!(is_same_modifier(left, right) && is_same_modifier(right, left));
        }
        assert!(!is_same_modifier(VK_LSHIFT, VK_LCONTROL));
        assert!(!is_same_modifier(VK_LWIN, VK_LCONTROL));
    }
}
