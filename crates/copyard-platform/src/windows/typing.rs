//! Typing a text, for places that refuse a paste.

use std::{
    mem, thread,
    time::{Duration, Instant},
};

use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, HKL, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, MAPVK_VK_TO_VSC, MapVirtualKeyExW, ToUnicodeEx, VIRTUAL_KEY, VK_CAPITAL, VK_CONTROL,
    VK_ESCAPE, VK_LSHIFT, VK_MENU, VK_RETURN, VK_RMENU, VK_SHIFT, VK_SPACE, VK_TAB, VkKeyScanExW,
};

use super::{
    foreground::Target,
    paste::{FOCUS, MODIFIERS, layout_of, not_in_front, send, stroke, wait_for_focus},
};
use crate::{Error, Result};

/// Characters that arrive together. Nothing the user presses gets between them.
const AT_ONCE: usize = 16;

/// What a program gets to take them. Some lose keys that come faster.
const PAUSE: Duration = Duration::from_millis(8);

/// How long the user may hold a key that would change what is typed.
const RELEASE: Duration = Duration::from_secs(2);

/// Programs that show another computer. They pass on which key of the keyboard was pressed,
/// and nothing else. The keyboard of a virtual machine keeps only a few keys in mind, so they
/// get one character at a time.
const KEYS_ONLY: [&str; 18] = [
    "mstsc.exe",
    "msrdc.exe",
    "msrdcw.exe",
    "vmconnect.exe",
    "vmware.exe",
    "vmplayer.exe",
    "vmware-view.exe",
    "horizon-client.exe",
    "virtualbox.exe",
    "virtualboxvm.exe",
    "qemu-system-x86_64.exe",
    "wfica32.exe", // Citrix
    "anydesk.exe",
    "rustdesk.exe",
    "teamviewer.exe",
    "vncviewer.exe",
    "tvnviewer.exe",
    "parsecd.exe",
];

pub const IS_AVAILABLE: bool = true;

pub fn type_into(target: &Target, text: &str) -> Result<()> {
    if !target.exists() {
        return Err(Error::TargetGone);
    }
    if target.is_out_of_reach() {
        return Err(Error::TargetElevated);
    }
    let layout = layout_of(target);
    let keys_only = KEYS_ONLY.contains(&target.program().as_str());
    // All of it before the first press, because half a password helps nobody.
    let strokes = characters(text)
        .map(|character| strokes(character, keys_only, layout))
        .collect::<Result<Vec<_>>>()?;
    if !target.activate() {
        return Err(not_in_front());
    }
    wait_for_focus(FOCUS);

    let start = Instant::now();
    let has_caps_lock = keys_only && is_caps_lock_on();
    if has_caps_lock {
        send(&tap(VK_CAPITAL, layout))?;
    }
    let result = send_all(&strokes, if keys_only { 1 } else { AT_ONCE }, target);
    if has_caps_lock {
        send(&tap(VK_CAPITAL, layout))?;
    }
    log::debug!("typed {} characters in {:?}", strokes.len(), start.elapsed());
    result
}

fn send_all(strokes: &[Vec<INPUT>], at_once: usize, target: &Target) -> Result<()> {
    for some in strokes.chunks(at_once) {
        wait_for_free_keys()?;
        if !target.is_in_front() {
            return Err(Error::Stopped(copyard_core::mark!("another window came to the front")));
        }
        send(&some.concat())?;
        thread::sleep(PAUSE);
    }
    Ok(())
}

/// With Ctrl down an "s" would save the document.
fn wait_for_free_keys() -> Result<()> {
    // The highest bit, which makes the number negative, says that a key is down.
    let is_down = |key: VIRTUAL_KEY| unsafe { GetAsyncKeyState(key.0.into()) } < 0;
    let start = Instant::now();
    loop {
        if is_down(VK_ESCAPE) {
            return Err(Error::Stopped(copyard_core::mark!("you pressed Esc")));
        }
        if !MODIFIERS.into_iter().chain([VK_RETURN]).any(is_down) {
            return Ok(());
        }
        if start.elapsed() > RELEASE {
            return Err(Error::Stopped(copyard_core::mark!("a key was held down")));
        }
        thread::sleep(Duration::from_millis(5));
    }
}

/// What is typed of a text. A line break at its end would send the message or run the command
/// before the user has looked at it.
fn characters(text: &str) -> impl Iterator<Item = char> {
    let mut last = ' ';
    text.trim_end_matches(['\r', '\n']).chars().filter_map(move |character| {
        let before = mem::replace(&mut last, character);
        match character {
            '\n' if before == '\r' => None,
            '\r' | '\n' => Some('\n'),
            '\t' => Some('\t'),
            _ => Some(character).filter(|character| !character.is_control()),
        }
    })
}

/// What has to be pressed for one character.
fn strokes(character: char, keys_only: bool, layout: HKL) -> Result<Vec<INPUT>> {
    match character {
        // Most chats send the message with Enter alone.
        '\n' => Ok(with_modifiers(VK_RETURN, true, false, layout)),
        '\t' => Ok(tap(VK_TAB, layout)),
        _ if keys_only => on_keyboard(character, layout).ok_or(Error::NoKeyFor(character)),
        _ => Ok(without_key(character)),
    }
}

/// Programs take this like a character that was typed, whether the keyboard has it or not.
fn without_key(character: char) -> Vec<INPUT> {
    let input = |unit, up| {
        let key = KEYBDINPUT {
            wScan: unit,
            dwFlags: match up {
                true => KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                false => KEYEVENTF_UNICODE,
            },
            ..Default::default()
        };
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: key } }
    };
    let mut units = [0; 2];
    let units = character.encode_utf16(&mut units);
    units.iter().flat_map(|unit| [input(*unit, false), input(*unit, true)]).collect()
}

/// The keys for a character, if this keyboard has them.
fn on_keyboard(character: char, layout: HKL) -> Option<Vec<INPUT>> {
    let mut units = [0; 2];
    let [unit] = *character.encode_utf16(&mut units) else {
        return None;
    };
    let [key, modifiers] = unsafe { VkKeyScanExW(unit, layout) }.to_le_bytes();
    // 1 stands for Shift, 2 for Ctrl and 4 for Alt. The last two together are AltGr.
    let (shift, alt_gr) = match modifiers {
        0 => (false, false),
        1 => (true, false),
        6 => (false, true),
        7 => (true, true),
        _ => return None,
    };
    let key = VIRTUAL_KEY(key.into());
    let mut strokes = with_modifiers(key, shift, alt_gr, layout);
    if is_dead(key, shift, alt_gr, layout) {
        // An accent waits for the letter it belongs to. After a space it stands alone.
        strokes.extend(tap(VK_SPACE, layout));
    }
    Some(strokes)
}

fn is_dead(key: VIRTUAL_KEY, shift: bool, alt_gr: bool, layout: HKL) -> bool {
    let mut held = [0; 256];
    for (modifier, is_held) in [(VK_SHIFT, shift), (VK_CONTROL, alt_gr), (VK_MENU, alt_gr)] {
        held[modifier.0 as usize] = if is_held { 0x80 } else { 0 };
    }
    let mut text = [0; 8];
    let code = key.0.into();
    // Bit 2 keeps the accent from waiting in our own keyboard state.
    let length = unsafe {
        let scan = MapVirtualKeyExW(code, MAPVK_VK_TO_VSC, Some(layout));
        ToUnicodeEx(code, scan, &held, &mut text, 1 << 2, Some(layout))
    };
    length < 0
}

fn tap(key: VIRTUAL_KEY, layout: HKL) -> Vec<INPUT> {
    with_modifiers(key, false, false, layout)
}

fn with_modifiers(key: VIRTUAL_KEY, shift: bool, alt_gr: bool, layout: HKL) -> Vec<INPUT> {
    let modifiers = [(VK_LSHIFT, shift), (VK_RMENU, alt_gr)];
    let held = modifiers.into_iter().filter_map(|(modifier, is_held)| is_held.then_some(modifier));
    let press = held.clone().chain([key]);
    let release = [key].into_iter().chain(held.rev());
    press.map(|key| stroke(key, false, layout)).chain(release.map(|key| stroke(key, true, layout))).collect()
}

/// Windows tells a thread how the key was when the thread got its last key press. A new thread
/// starts with how it is.
fn is_caps_lock_on() -> bool {
    let state = thread::spawn(|| unsafe { GetKeyState(VK_CAPITAL.0.into()) });
    state.join().is_ok_and(|state| state & 1 != 0)
}

#[cfg(test)]
mod tests {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayout, MAPVK_VK_TO_CHAR};

    use super::*;

    fn typed(text: &str) -> String {
        characters(text).collect()
    }

    /// The keys and whether they go up. A character without a key is there as itself.
    fn described(strokes: &[INPUT]) -> Vec<(u16, bool)> {
        let keys = strokes.iter().map(|input| unsafe { input.Anonymous.ki });
        keys.map(|key| {
            let up = key.dwFlags.contains(KEYEVENTF_KEYUP);
            match key.dwFlags.contains(KEYEVENTF_UNICODE) {
                true => (key.wScan, up),
                false => (key.wVk.0, up),
            }
        })
        .collect()
    }

    #[test]
    fn only_what_can_be_typed_is_typed() {
        assert_eq!(typed("one\r\ntwo\rthree\n\nfour"), "one\ntwo\nthree\n\nfour");
        assert_eq!(typed("a\tb\u{1b}[0m\u{7f}"), "a\tb[0m");
        assert_eq!(typed("git push\r\n\n"), "git push", "nothing runs by itself");
        assert_eq!(typed("\n\n"), "");
    }

    #[test]
    fn every_character_arrives_with_or_without_a_key() {
        let layout = unsafe { GetKeyboardLayout(0) };
        let strokes = |character| described(&strokes(character, false, layout).unwrap());
        assert_eq!(strokes('ş'), [(0x15f, false), (0x15f, true)]);
        assert_eq!(strokes('😀'), [(0xd83d, false), (0xd83d, true), (0xde00, false), (0xde00, true)]);
        let (shift, enter, tab) = (VK_LSHIFT.0, VK_RETURN.0, VK_TAB.0);
        assert_eq!(strokes('\n'), [(shift, false), (enter, false), (enter, true), (shift, true)]);
        assert_eq!(strokes('\t'), [(tab, false), (tab, true)]);
    }

    #[test]
    fn another_computer_gets_the_keys_of_this_keyboard() {
        let layout = unsafe { GetKeyboardLayout(0) };
        let strokes = |character| strokes(character, true, layout).map(|keys| described(&keys));
        let shift = VK_LSHIFT.0;
        let key = u16::from(b'E');
        assert_eq!(strokes('e').unwrap(), [(key, false), (key, true)]);
        assert_eq!(strokes('E').unwrap(), [(shift, false), (key, false), (key, true), (shift, true)]);
        assert!(matches!(strokes('語'), Err(Error::NoKeyFor('語'))));
        assert!(matches!(strokes('😀'), Err(Error::NoKeyFor('😀'))));
    }

    /// It depends on the keyboard which characters are accents, so Windows is asked in another
    /// way too. That one knows only what a key does without Shift.
    #[test]
    fn an_accent_gets_a_space() {
        let layout = unsafe { GetKeyboardLayout(0) };
        let space = [(VK_SPACE.0, false), (VK_SPACE.0, true)];
        for character in ('!'..='~').chain("^`´¨°éüßçğ€".chars()) {
            let mut unit = [0];
            character.encode_utf16(&mut unit);
            let [key, modifiers] = unsafe { VkKeyScanExW(unit[0], layout) }.to_le_bytes();
            if modifiers != 0 {
                continue;
            }
            let alone = unsafe { MapVirtualKeyExW(key.into(), MAPVK_VK_TO_CHAR, Some(layout)) };
            let strokes = described(&on_keyboard(character, layout).unwrap());
            assert_eq!(strokes.ends_with(&space), alone >> 31 == 1, "{character}");
        }
    }
}
