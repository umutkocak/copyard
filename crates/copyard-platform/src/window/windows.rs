use raw_window_handle::RawWindowHandle;
use windows::{
    UI::ViewManagement::{UIColorType, UISettings},
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DWMWA_BORDER_COLOR, DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_WINDOW_CORNER_PREFERENCE,
                DWMWCP_ROUNDSMALL, DwmSetWindowAttribute,
            },
            Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
        },
        UI::{
            HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
            Input::KeyboardAndMouse::SetFocus,
            Shell::{DefSubclassProc, SetWindowSubclass},
            WindowsAndMessaging::{
                GWL_EXSTYLE, GWL_STYLE, GetCursorPos, GetWindowLongPtrW, GetWindowRect, HWND_NOTOPMOST,
                HWND_TOPMOST, IsWindowVisible, LWA_ALPHA, MA_NOACTIVATE, SW_HIDE, SW_SHOWNOACTIVATE,
                SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SendMessageW,
                SetForegroundWindow, SetLayeredWindowAttributes, SetWindowDisplayAffinity, SetWindowLongPtrW,
                SetWindowPos, ShowWindow, WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WM_LBUTTONUP, WM_MOUSEACTIVATE,
                WM_PAINT, WS_CLIPSIBLINGS, WS_EX_APPWINDOW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
                WS_EX_TOOLWINDOW, WS_POPUP,
            },
        },
    },
    core::BOOL,
};

use super::{Frame, Screen};

#[derive(Clone, Copy)]
pub struct Handle(HWND);

impl Handle {
    pub fn new(handle: RawWindowHandle, _: f32) -> Option<Handle> {
        match handle {
            RawWindowHandle::Win32(handle) => Some(Handle(HWND(handle.hwnd.get() as *mut _))),
            _ => None,
        }
    }

    pub fn hwnd(self) -> HWND {
        self.0
    }

    pub fn make_panel(self) {
        unsafe {
            // Windows would fade the window in on top of our own movement.
            let off = BOOL::from(true);
            let _ = DwmSetWindowAttribute(
                self.0,
                DWMWA_TRANSITIONS_FORCEDISABLED,
                (&raw const off).cast(),
                size_of::<BOOL>() as u32,
            );
            SetWindowLongPtrW(self.0, GWL_STYLE, (WS_POPUP | WS_CLIPSIBLINGS).0 as isize);
            let extended = GetWindowLongPtrW(self.0, GWL_EXSTYLE);
            let extended = extended & !(WS_EX_APPWINDOW.0 as isize) | WS_EX_TOOLWINDOW.0 as isize;
            SetWindowLongPtrW(self.0, GWL_EXSTYLE, extended);
        }
        self.frame_changed();
    }

    pub fn make_passive(self) {
        unsafe {
            let extended = GetWindowLongPtrW(self.0, GWL_EXSTYLE) | WS_EX_NOACTIVATE.0 as isize;
            SetWindowLongPtrW(self.0, GWL_EXSTYLE, extended);
            // GPUI answers every click with "activate me", so this has to be answered first.
            let _ = SetWindowSubclass(self.0, Some(refuse_activation), 1, 0);
        }
        self.frame_changed();
    }

    pub fn make_card(self) {
        self.make_panel();
        self.make_passive();
        // Known since Windows 11. Before that the card has straight corners and no shadow.
        let corners = DWMWCP_ROUNDSMALL;
        let _ = unsafe {
            DwmSetWindowAttribute(
                self.0,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                (&raw const corners).cast(),
                size_of_val(&corners) as u32,
            )
        };
    }

    pub fn set_edge(self, [red, green, blue]: [u8; 3]) {
        let color = COLORREF(u32::from_le_bytes([red, green, blue, 0]));
        // Fails before Windows 11, where the line belongs to the system.
        let _ = unsafe {
            let size = size_of::<COLORREF>() as u32;
            DwmSetWindowAttribute(self.0, DWMWA_BORDER_COLOR, (&raw const color).cast(), size)
        };
    }

    pub fn set_opacity(self, opacity: f32) {
        let layered = WS_EX_LAYERED.0 as isize;
        unsafe {
            let extended = GetWindowLongPtrW(self.0, GWL_EXSTYLE);
            if opacity >= 1. {
                SetWindowLongPtrW(self.0, GWL_EXSTYLE, extended & !layered);
                return;
            }
            SetWindowLongPtrW(self.0, GWL_EXSTYLE, extended | layered);
            let alpha = (opacity.max(0.) * 255.).round() as u8;
            let _ = SetLayeredWindowAttributes(self.0, COLORREF(0), alpha, LWA_ALPHA);
        }
    }

    pub fn hide_in_captures(self, on: bool) {
        let affinity = if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
        if let Err(error) = unsafe { SetWindowDisplayAffinity(self.0, affinity) } {
            log::warn!("a window could not be left out of shared screens: {error}");
        }
    }

    fn frame_changed(self) {
        let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED;
        let _ = unsafe { SetWindowPos(self.0, None, 0, 0, 0, 0, keep) };
    }

    pub fn place(self, frame: Frame) {
        let Frame { x, y, width, height } = frame;
        let flags = SWP_NOZORDER | SWP_NOACTIVATE;
        let _ = unsafe { SetWindowPos(self.0, None, x, y, width, height, flags) };
    }

    pub fn frame(self) -> Frame {
        let mut rect = RECT::default();
        let _ = unsafe { GetWindowRect(self.0, &mut rect) };
        frame_of(rect)
    }

    pub fn show(self, focus: bool) {
        unsafe {
            let _ = ShowWindow(self.0, SW_SHOWNOACTIVATE);
            if focus {
                let _ = SetForegroundWindow(self.0);
                let _ = SetFocus(Some(self.0));
            }
        }
    }

    /// A hidden window gets no message to paint itself, so it is sent one.
    pub fn draw(self) {
        unsafe { SendMessageW(self.0, WM_PAINT, None, None) };
    }

    pub fn hide(self) {
        let _ = unsafe { ShowWindow(self.0, SW_HIDE) };
    }

    pub fn let_go_of_mouse(self) {
        // One pixel left of the window and one above it, so that nothing is clicked.
        let outside = LPARAM(0xffff_ffff);
        unsafe { SendMessageW(self.0, WM_LBUTTONUP, None, Some(outside)) };
    }

    pub fn make_cover(self) {
        self.make_panel();
        self.set_always_on_top(true);
    }

    /// Windows knows who comes next.
    pub fn give_back_keyboard(self) {}

    pub fn is_interrupted(self) -> bool {
        false
    }

    pub fn is_visible(self) -> bool {
        unsafe { IsWindowVisible(self.0) }.as_bool()
    }

    pub fn set_always_on_top(self, on: bool) {
        let place = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        let _ = unsafe { SetWindowPos(self.0, Some(place), 0, 0, 0, 0, flags) };
    }
}

unsafe extern "system" fn refuse_activation(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    if message == WM_MOUSEACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

pub fn pointer_screen() -> Option<Screen> {
    let mut pointer = POINT::default();
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    let (mut dpi, mut unused) = (96, 0);
    unsafe {
        GetCursorPos(&mut pointer).ok()?;
        let monitor = MonitorFromPoint(pointer, MONITOR_DEFAULTTONEAREST);
        GetMonitorInfoW(monitor, &mut info).ok().ok()?;
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut unused);
    }
    Some(Screen {
        pointer: Some((pointer.x, pointer.y)),
        bounds: frame_of(info.rcMonitor),
        work_area: frame_of(info.rcWork),
        scale: dpi as f32 / 96.0,
        notch: None,
    })
}

fn frame_of(rect: RECT) -> Frame {
    Frame { x: rect.left, y: rect.top, width: rect.right - rect.left, height: rect.bottom - rect.top }
}

pub fn accent_color() -> Option<[u8; 3]> {
    let color = UISettings::new().ok()?.GetColorValue(UIColorType::Accent).ok()?;
    Some([color.R, color.G, color.B])
}

#[cfg(test)]
mod tests {
    use windows::{
        Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WINDOW_EX_STYLE},
        core::w,
    };

    use super::*;

    #[test]
    fn a_window_that_is_not_in_a_picture_cannot_be_chosen_there() {
        let (none, class) = (WINDOW_EX_STYLE(0), w!("Static"));
        // Nobody ever sees it.
        let window =
            unsafe { CreateWindowExW(none, class, None, WS_POPUP, 0, 0, 50, 50, None, None, None, None) }
                .unwrap();
        for on in [true, false] {
            Handle(window).hide_in_captures(on);
            assert_eq!(crate::windows::screen::is_left_out(window), on);
        }
        unsafe { DestroyWindow(window) }.unwrap();
    }
}
