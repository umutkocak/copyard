//! Finds the window the user worked in before they came to the panel.

use copyard_platform::{foreground::Target, window::Native};
use windows::{
    Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            DestroyWindow, FindWindowW, HWND_TOP, HWND_TOPMOST, SET_WINDOW_POS_FLAGS, SWP_HIDEWINDOW,
            SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowPos, WINDOW_EX_STYLE, WS_EX_TOPMOST,
        },
    },
    core::{HSTRING, w},
};

use crate::{
    foreign::Foreign,
    touch::{Handle, window},
};

pub const TESTS: &[(&str, fn())] =
    tests![the_window_used_last_is_found, a_floating_window_is_found_only_when_it_is_known,];

/// Two windows of another program, and the panel above them.
struct Desk {
    panel: HWND,
    first: HWND,
    second: HWND,
    _other: Foreign,
}

impl Desk {
    fn new() -> Desk {
        let mut other = Foreign::start();
        let [first, second] = ["first", "second"].map(|title| {
            other.run(&format!("window {title}"));
            unsafe { FindWindowW(w!("Foreign"), &HSTRING::from(title)) }.expect("the window")
        });
        Desk { panel: window(WS_EX_TOPMOST, (0, 100)), first, second, _other: other }
    }

    fn come_back(&self, known: Option<&Target>) -> Option<Target> {
        put(self.panel, HWND_TOPMOST);
        Target::behind(&Native::new(&Handle(self.panel), 1.).expect("the panel"), known)
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.panel) };
    }
}

/// Puts a window on top, as using it does.
fn put(window: HWND, place: HWND) {
    change(window, Some(place), SET_WINDOW_POS_FLAGS(0));
}

fn change(window: HWND, place: Option<HWND>, flags: SET_WINDOW_POS_FLAGS) {
    let flags = flags | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE;
    unsafe { SetWindowPos(window, place, 0, 0, 0, 0, flags) }.expect("another place");
}

fn the_window_used_last_is_found() {
    let desk = Desk::new();
    let second = desk.come_back(None);
    put(desk.first, HWND_TOP);
    let first = desk.come_back(second.as_ref());
    assert!(first.is_some() && second.is_some() && first != second);
    put(desk.second, HWND_TOP);
    assert_eq!(desk.come_back(first.as_ref()), second);

    let settings = window(WINDOW_EX_STYLE(0), (0, 100));
    assert_eq!(desk.come_back(second.as_ref()), None, "a window of Copyard was used last");
    let _ = unsafe { DestroyWindow(settings) };
}

fn a_floating_window_is_found_only_when_it_is_known() {
    let desk = Desk::new();
    let second = desk.come_back(None);
    put(desk.second, HWND_TOPMOST);
    let first = desk.come_back(None);
    assert!(first.is_some() && first != second);
    assert_eq!(desk.come_back(second.as_ref()), second);
    change(desk.second, None, SWP_HIDEWINDOW);
    assert_eq!(desk.come_back(second.as_ref()), first, "it was closed");
}
