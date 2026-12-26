//! The message box for when Copyard has no window. It opens on the desktop of these tests,
//! where nobody sees it.

use std::{
    thread,
    time::{Duration, Instant},
};

use copyard_platform::alert;
use windows::{
    Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::WindowsAndMessaging::{FindWindowW, GetDlgItem, GetWindowTextW, PostMessageW, WM_CLOSE},
    },
    core::{HSTRING, PCWSTR},
};

pub const TESTS: &[(&str, fn())] = tests![it_stays_until_somebody_closes_it,];

/// The number of the text in a message box.
const TEXT: i32 = 0xffff;

fn it_stays_until_somebody_closes_it() {
    const TITLE: &str = "A message of the tests";
    const WORDS: &str = "What happened.\n\nWhere to look: C:\\Büro";
    let message = thread::spawn(|| alert::show(TITLE, WORDS));

    let begin = Instant::now();
    let window = loop {
        let window = unsafe { FindWindowW(PCWSTR::null(), &HSTRING::from(TITLE)) };
        let mut words = [0; 200];
        let length = window.as_ref().map_or(0, |window| unsafe {
            GetDlgItem(Some(*window), TEXT).map_or(0, |text| GetWindowTextW(text, &mut words))
        });
        if length > 0 {
            assert_eq!(String::from_utf16_lossy(&words[..length as usize]), WORDS);
            break window.unwrap();
        }
        assert!(begin.elapsed() < Duration::from_secs(10), "no message came");
        thread::sleep(Duration::from_millis(10));
    };
    assert!(!message.is_finished());
    unsafe { PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)) }.unwrap();
    message.join().unwrap();
}
