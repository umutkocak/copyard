//! Clicks beside the panes of a window reach the window below.

use std::time::{Duration, Instant};

use copyard_platform::window::{Pane, TouchArea, take_second_click};
use raw_window_handle::{HandleError, HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{CreateRectRgn, DeleteObject, GetWindowRgn, PtInRegion, RGN_ERROR},
    System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GW_HWNDNEXT, GWL_EXSTYLE,
        GWL_STYLE, GetTopWindow, GetWindow, GetWindowLongPtrW, GetWindowRect, MA_NOACTIVATE, MSG, PM_REMOVE,
        PeekMessageW, RegisterClassW, SW_HIDE, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SendMessageW,
        SetWindowPos, ShowWindow, WINDOW_EX_STYLE, WM_CLOSE, WM_LBUTTONDOWN, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
        WNDCLASSW, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
    },
};
use windows::core::w;

pub const TESTS: &[(&str, fn())] = tests![
    clicks_beside_the_pane_go_through,
    the_window_takes_the_pointer_on_its_pane,
    a_click_without_a_movement_arrives,
    without_panes_everything_goes_through,
    the_pane_follows_the_window,
    the_pane_works_after_every_window_was_told_to_close,
    a_second_click_does_not_go_through,
];

const WM_MOUSELEAVE: u32 = 0x02A3;
/// A pill of 200 × 40 in a window of 400 × 120 at 100, 0.
const PILL: Pane = Pane { x: 100., y: 10., width: 200., height: 40., radius: 20. };
const ON_PILL: (i32, i32) = (300, 30);
const BESIDE: (i32, i32) = (130, 30);
const IN_THE_CORNER: (i32, i32) = (201, 11);

thread_local! {
    /// The mouse messages the window got.
    static SEEN: std::cell::RefCell<Vec<(u32, i32, i32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

struct Island {
    below: HWND,
    window: HWND,
    touch: Option<TouchArea>,
}

pub struct Handle(pub HWND);

impl HasWindowHandle for Handle {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let handle = Win32WindowHandle::new((self.0.0 as isize).try_into().expect("a window"));
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(handle)) })
    }
}

extern "system" fn window_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if matches!(message, WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_MOUSELEAVE) {
        let place = (i32::from(lparam.0 as i16), i32::from((lparam.0 >> 16) as i16));
        SEEN.with_borrow_mut(|seen| seen.push((message, place.0, place.1)));
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

pub fn window(style: WINDOW_EX_STYLE, (x, width): (i32, i32)) -> HWND {
    static REGISTER: std::sync::Once = std::sync::Once::new();
    unsafe {
        let instance = GetModuleHandleW(None).expect("this program");
        REGISTER.call_once(|| {
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance.into(),
                lpszClassName: w!("CopyardTouchTest"),
                ..Default::default()
            };
            RegisterClassW(&class);
        });
        let (class, name) = (w!("CopyardTouchTest"), w!(""));
        let popup = WS_POPUP | WS_VISIBLE;
        CreateWindowExW(style, class, name, popup, x, 0, width, 120, None, None, Some(instance.into()), None)
            .expect("a window")
    }
}

impl Island {
    /// A window that covers another one, as the island covers a browser.
    fn new() -> Island {
        let below = window(WINDOW_EX_STYLE(0), (0, 800));
        let window = window(WS_EX_TOPMOST | WS_EX_NOREDIRECTIONBITMAP, (100, 400));
        let touch = TouchArea::new(&Handle(window)).expect("a touch area");
        touch.set(&[]);
        SEEN.take();
        Island { below, window, touch: Some(touch) }
    }

    fn set(&self, panes: &[Pane]) {
        self.touch.as_ref().expect("a touch area").set(panes);
        pump();
    }
}

impl Drop for Island {
    fn drop(&mut self) {
        self.touch = None;
        unsafe {
            let _ = DestroyWindow(self.window);
            let _ = DestroyWindow(self.below);
        }
    }
}

fn pump() {
    let end = Instant::now() + Duration::from_millis(30);
    let mut message = MSG::default();
    while Instant::now() < end {
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&message) };
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The window a click at this place of the screen goes to: the topmost one that is visible,
/// takes the pointer, and has this place in its shape. `WindowFromPoint` finds nothing on a
/// desktop that is not shown.
fn at((x, y): (i32, i32)) -> HWND {
    let mut found = unsafe { GetTopWindow(None) };
    while let Ok(window) = found {
        // `IsWindowVisible` says no in here, because the desktop itself is not shown.
        let is_visible = unsafe { GetWindowLongPtrW(window, GWL_STYLE) } as u32 & WS_VISIBLE.0 != 0;
        if is_visible && !lets_through(window) && has_place(window, (x, y)) {
            return window;
        }
        found = unsafe { GetWindow(window, GW_HWNDNEXT) };
    }
    HWND::default()
}

fn has_place(window: HWND, (x, y): (i32, i32)) -> bool {
    unsafe {
        let mut place = RECT::default();
        GetWindowRect(window, &mut place).expect("a place");
        let (x, y) = (x - place.left, y - place.top);
        if !(0..place.right - place.left).contains(&x) || !(0..place.bottom - place.top).contains(&y) {
            return false;
        }
        let shape = CreateRectRgn(0, 0, 0, 0);
        // Without a shape of its own, a window is a rectangle.
        let is_inside = GetWindowRgn(window, shape) == RGN_ERROR || PtInRegion(shape, x, y).as_bool();
        let _ = DeleteObject(shape.into());
        is_inside
    }
}

fn send(window: HWND, message: u32, (x, y): (i32, i32)) {
    let lparam = LPARAM(((y as u16 as isize) << 16) | x as u16 as isize);
    unsafe { SendMessageW(window, message, Some(WPARAM(0)), Some(lparam)) };
    pump();
}

/// The same place, counted from the window at 100, 0.
fn inside((x, y): (i32, i32)) -> (i32, i32) {
    (x - 100, y)
}

fn lets_through(window: HWND) -> bool {
    let style = unsafe { GetWindowLongPtrW(window, GWL_EXSTYLE) };
    style as u32 & WS_EX_TRANSPARENT.0 != 0
}

fn clicks_beside_the_pane_go_through() {
    let island = Island::new();
    island.set(&[PILL]);
    assert_eq!(at(BESIDE), island.below);
    assert_eq!(at(IN_THE_CORNER), island.below, "the round corner belongs to the window below");
    let sensor = at(ON_PILL);
    assert!(sensor != island.below && sensor != island.window && !sensor.is_invalid());
    assert!(lets_through(island.window));
}

fn the_window_takes_the_pointer_on_its_pane() {
    let island = Island::new();
    island.set(&[PILL]);
    send(at(ON_PILL), WM_MOUSEMOVE, inside(ON_PILL));
    assert_eq!(at(ON_PILL), island.window);
    assert!(!lets_through(island.window));
    let (x, y) = inside(ON_PILL);
    assert_eq!(SEEN.take(), [(WM_MOUSEMOVE, x, y)]);

    // Moving off the pane, the window hears of it once and is out of the way again.
    send(island.window, WM_MOUSEMOVE, inside(BESIDE));
    assert!(lets_through(island.window));
    assert_eq!(at(BESIDE), island.below);
    let (x, y) = inside(BESIDE);
    assert_eq!(SEEN.take(), [(WM_MOUSEMOVE, x, y)]);

    // Out of the window in one leap, it is told of a place outside before the end.
    send(at(ON_PILL), WM_MOUSEMOVE, inside(ON_PILL));
    SEEN.take();
    send(island.window, WM_MOUSELEAVE, (0, 0));
    assert_eq!(SEEN.take(), [(WM_MOUSEMOVE, -1, -1), (WM_MOUSELEAVE, 0, 0)]);
    assert!(lets_through(island.window));
}

fn a_click_without_a_movement_arrives() {
    let island = Island::new();
    island.set(&[PILL]);
    send(at(ON_PILL), WM_LBUTTONDOWN, inside(ON_PILL));
    let (x, y) = inside(ON_PILL);
    assert_eq!(SEEN.take(), [(WM_LBUTTONDOWN, x, y)]);
    assert_eq!(at(ON_PILL), island.window);
}

fn without_panes_everything_goes_through() {
    let island = Island::new();
    assert_eq!(at(ON_PILL), island.below);
    island.set(&[PILL]);
    assert_ne!(at(ON_PILL), island.below);
    island.set(&[]);
    assert_eq!(at(ON_PILL), island.below);
    // Also while the window has the pointer.
    island.set(&[PILL]);
    send(at(ON_PILL), WM_MOUSEMOVE, inside(ON_PILL));
    island.set(&[]);
    assert_eq!(at(ON_PILL), island.below);
}

fn the_pane_follows_the_window() {
    let island = Island::new();
    island.set(&[PILL]);
    let flags = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
    unsafe { SetWindowPos(island.window, None, 300, 0, 0, 0, flags) }.expect("the window moves");
    island.set(&[PILL]);
    assert_eq!(at((250, 30)), island.below);
    assert_ne!(at((500, 30)), island.below);
    // Nothing is left when the window is hidden and the area is empty.
    island.set(&[]);
    let _ = unsafe { ShowWindow(island.window, SW_HIDE) };
    assert_eq!(at((500, 30)), island.below);
}

fn the_pane_works_after_every_window_was_told_to_close() {
    let island = Island::new();
    island.set(&[PILL]);
    send(at(ON_PILL), WM_CLOSE, (0, 0));
    send(at(ON_PILL), WM_MOUSEMOVE, inside(ON_PILL));
    assert_eq!(at(ON_PILL), island.window);
}

fn a_second_click_does_not_go_through() {
    let island = Island::new();
    take_second_click(ON_PILL);
    let sensor = at(ON_PILL);
    assert!(sensor != island.below && !sensor.is_invalid());
    assert_eq!(at(BESIDE), island.below);
    let answer = unsafe { SendMessageW(sensor, WM_MOUSEACTIVATE, None, None) };
    assert_eq!(answer, LRESULT(MA_NOACTIVATE as isize), "the app in front keeps the keyboard");
    send(sensor, WM_LBUTTONDOWN, (0, 0));

    // Later clicks at the same place are meant for the app.
    let end = Instant::now() + Duration::from_secs(10);
    while at(ON_PILL) != island.below {
        assert!(Instant::now() < end, "nothing takes the sensor away");
        pump();
    }
}
