//! Windows can let the pointer through a whole window or not at all. So the window lets it
//! through, and a second one without any content, cut to the shape of the panes, waits for
//! the pointer. When it comes, the two change places until the pointer has left the panes.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Once,
};

use raw_window_handle::RawWindowHandle;
use windows::{
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, RGN_OR, SetWindowRgn},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::GetDoubleClickTime,
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, GWL_EXSTYLE, GWLP_USERDATA, GetCursorPos,
                GetWindowLongPtrW, GetWindowRect, HWND_TOPMOST, IDC_ARROW, LWA_ALPHA, LoadCursorW,
                MA_NOACTIVATE, PostMessageW, RegisterClassExW, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW,
                SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_CLOSE,
                WM_LBUTTONDOWN, WM_MOUSEACTIVATE, WM_MOUSEFIRST, WM_MOUSELAST, WM_MOUSEMOVE, WNDCLASSEXW,
                WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
                WS_EX_TRANSPARENT, WS_POPUP,
            },
        },
    },
    core::{PCWSTR, w},
};

use super::Pane;

const WM_MOUSELEAVE: u32 = 0x02A3;
/// The mouse buttons in the first parameter of a mouse message.
const BUTTONS: usize = 0x0001 | 0x0002 | 0x0010 | 0x0020 | 0x0040;
/// A place outside of the window, for one that has to know that the pointer is gone.
const OUTSIDE: LPARAM = LPARAM(0xFFFF_FFFF);
const SENSOR: PCWSTR = w!("CopyardSensor");
/// Tells this subclass from others of the same window.
const SUBCLASS: usize = 2;
/// How many pixels a second click may be away from the first one. A hand that clicks fast does
/// not hold quite still.
const REACH: i32 = 16;

pub fn knows(window: &RawWindowHandle) -> bool {
    matches!(window, RawWindowHandle::Win32(_))
}

pub struct Touch(Rc<State>);

struct State {
    window: HWND,
    /// Waits for the pointer. Nobody can see it.
    sensor: HWND,
    panes: RefCell<Vec<Pane>>,
    /// Whether the window takes the pointer itself at the moment.
    takes: Cell<bool>,
    /// Where the pointer was in the window when the sensor appeared. Windows reports a
    /// movement when a window appears below the pointer, though the pointer did not move.
    pointer: Cell<(i32, i32)>,
}

impl Touch {
    pub fn new(handle: RawWindowHandle) -> Option<Touch> {
        let RawWindowHandle::Win32(handle) = handle else { return None };
        let window = HWND(handle.hwnd.get() as *mut _);
        let sensor =
            create_sensor().inspect_err(|error| log::error!("no sensor for the pointer: {error}")).ok()?;
        let state = Rc::new(State {
            window,
            sensor,
            panes: RefCell::default(),
            takes: Cell::new(false),
            pointer: Cell::default(),
        });
        unsafe {
            SetWindowLongPtrW(sensor, GWLP_USERDATA, Rc::as_ptr(&state) as isize);
            let _ = SetWindowSubclass(window, Some(window_proc), SUBCLASS, Rc::as_ptr(&state) as usize);
            // Only a layered window can let the pointer through to other apps, and Windows
            // ignores the wish for that until the window is layered.
            let style = GetWindowLongPtrW(window, GWL_EXSTYLE) | WS_EX_LAYERED.0 as isize;
            SetWindowLongPtrW(window, GWL_EXSTYLE, style);
            // It stays invisible until it is told how opaque it is.
            let _ = SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA);
        }
        state.let_through(true);
        Some(Touch(state))
    }

    pub fn set(&self, panes: &[Pane]) {
        self.0.panes.replace(panes.to_vec());
        let had_pointer = self.0.takes.get();
        if had_pointer && self.0.is_on_pane(pointer_in(self.0.window)) {
            return;
        }
        self.0.wait_for_pointer();
        if had_pointer {
            let _ = unsafe { PostMessageW(Some(self.0.window), WM_MOUSEMOVE, WPARAM(0), OUTSIDE) };
        }
    }
}

impl Drop for Touch {
    fn drop(&mut self) {
        unsafe {
            let _ = RemoveWindowSubclass(self.0.window, Some(window_proc), SUBCLASS);
            SetWindowLongPtrW(self.0.sensor, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.0.sensor);
        }
    }
}

impl State {
    fn is_on_pane(&self, (x, y): (i32, i32)) -> bool {
        // The middle of the pixel the pointer is on.
        self.panes.borrow().iter().any(|pane| pane.contains(x as f32 + 0.5, y as f32 + 0.5))
    }

    fn let_through(&self, on: bool) {
        unsafe {
            let style = GetWindowLongPtrW(self.window, GWL_EXSTYLE) as u32;
            let style = if on { style | WS_EX_TRANSPARENT.0 } else { style & !WS_EX_TRANSPARENT.0 };
            SetWindowLongPtrW(self.window, GWL_EXSTYLE, style as isize);
        }
    }

    /// The window lets everything through, and the sensor lies where its panes are.
    fn wait_for_pointer(&self) {
        self.takes.set(false);
        self.let_through(true);
        let panes = self.panes.borrow();
        if panes.is_empty() {
            let _ = unsafe { ShowWindow(self.sensor, SW_HIDE) };
            return;
        }
        unsafe {
            let shape = CreateRectRgn(0, 0, 0, 0);
            for pane in panes.iter() {
                let (left, top) = (pane.x.round() as i32, pane.y.round() as i32);
                let (right, bottom) =
                    ((pane.x + pane.width).round() as i32, (pane.y + pane.height).round() as i32);
                let round = (pane.radius * 2.).round() as i32;
                // The region leaves out its last row and column.
                let part = CreateRoundRectRgn(left, top, right + 1, bottom + 1, round, round);
                CombineRgn(Some(shape), Some(shape), Some(part), RGN_OR);
                let _ = DeleteObject(part.into());
            }
            // The region belongs to the window from here on.
            SetWindowRgn(self.sensor, Some(shape), false);
            self.pointer.set(pointer_in(self.window));
            let mut place = RECT::default();
            let _ = GetWindowRect(self.window, &mut place);
            let (width, height) = (place.right - place.left, place.bottom - place.top);
            let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
            let _ =
                SetWindowPos(self.sensor, Some(HWND_TOPMOST), place.left, place.top, width, height, flags);
        }
    }

    /// The pointer came: the window takes it from here on, beginning with this message.
    fn take_pointer(&self, message: u32, wparam: WPARAM, lparam: LPARAM) {
        self.takes.set(true);
        self.let_through(false);
        unsafe {
            let _ = ShowWindow(self.sensor, SW_HIDE);
            let _ = PostMessageW(Some(self.window), message, wparam, lparam);
        }
    }

    fn sensor_message(&self, message: u32, wparam: WPARAM, lparam: LPARAM) {
        // The sensor lies exactly on the window, so places are the same in both.
        if message != WM_MOUSEMOVE || place_in(lparam) != self.pointer.get() {
            self.take_pointer(message, wparam, lparam);
        }
    }
}

fn create_sensor() -> windows::core::Result<HWND> {
    static REGISTER: Once = Once::new();
    unsafe {
        let instance = GetModuleHandleW(None)?;
        REGISTER.call_once(|| {
            let class = WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(sensor_proc),
                hInstance: instance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
                lpszClassName: SENSOR,
                ..Default::default()
            };
            RegisterClassExW(&class);
        });
        let style = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP;
        CreateWindowExW(
            style,
            SENSOR,
            PCWSTR::null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
}

pub fn take_second_click(place: (i32, i32)) {
    if let Err(error) = cover(place) {
        log::warn!("a second click would reach the app behind: {error}");
    }
}

/// A sensor that belongs to no window takes every click and does nothing with it. This one is
/// gone when the time for a double click is over.
fn cover((x, y): (i32, i32)) -> windows::core::Result<()> {
    unsafe {
        let sensor = create_sensor()?;
        // Without the timer it would stay there for good.
        if SetTimer(Some(sensor), 1, GetDoubleClickTime(), Some(remove)) == 0 {
            return DestroyWindow(sensor);
        }
        let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
        SetWindowPos(sensor, Some(HWND_TOPMOST), x - REACH, y - REACH, 2 * REACH, 2 * REACH, flags)
    }
}

extern "system" fn remove(sensor: HWND, _: u32, _: usize, _: u32) {
    let _ = unsafe { DestroyWindow(sensor) };
}

fn place_in(lparam: LPARAM) -> (i32, i32) {
    (i32::from(lparam.0 as u16 as i16), i32::from((lparam.0 >> 16) as u16 as i16))
}

/// The pointer relative to the window, which has no frame.
fn pointer_in(window: HWND) -> (i32, i32) {
    let (mut pointer, mut place) = (POINT::default(), RECT::default());
    unsafe {
        let _ = GetCursorPos(&mut pointer);
        let _ = GetWindowRect(window, &mut place);
    }
    (pointer.x - place.left, pointer.y - place.top)
}

extern "system" fn sensor_proc(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        // It ends together with the window it belongs to, and not when a program closes
        // everything it finds.
        WM_CLOSE => return LRESULT(0),
        _ => {}
    }
    let state = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } as *const State;
    if (WM_MOUSEFIRST..=WM_MOUSELAST).contains(&message)
        && let Some(state) = unsafe { state.as_ref() }
    {
        state.sensor_message(message, wparam, lparam);
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    state: usize,
) -> LRESULT {
    let next = |message, wparam, lparam| unsafe { DefSubclassProc(window, message, wparam, lparam) };
    let Some(state) = (unsafe { (state as *const State).as_ref() }) else {
        return next(message, wparam, lparam);
    };
    match message {
        // While a button is held, the pointer may go anywhere and come back.
        WM_MOUSEMOVE
            if state.takes.get() && wparam.0 & BUTTONS == 0 && !state.is_on_pane(place_in(lparam)) =>
        {
            // The window sees this one too, so nothing on it stays highlighted.
            let result = next(message, wparam, lparam);
            state.wait_for_pointer();
            result
        }
        WM_MOUSELEAVE if state.takes.get() => {
            state.wait_for_pointer();
            // The last place it knows is on a pane, so it is told of one outside.
            next(WM_MOUSEMOVE, WPARAM(0), OUTSIDE);
            next(message, wparam, lparam)
        }
        // Next to the panes there is nothing to click.
        WM_LBUTTONDOWN if state.takes.get() && !state.is_on_pane(place_in(lparam)) => {
            state.wait_for_pointer();
            LRESULT(0)
        }
        _ => next(message, wparam, lparam),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sensor_is_never_offered_for_a_screenshot() {
        let sensor = create_sensor().unwrap();
        assert!(crate::windows::screen::is_helper(sensor));
        unsafe { DestroyWindow(sensor) }.unwrap();
    }
}
