use std::{
    thread,
    time::{Duration, Instant},
};

use copyard_core::SourceApp;
use windows::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::{
        Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute},
        Gdi::{
            GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTONULL, MONITORINFO, MonitorFromWindow,
        },
    },
    System::SystemInformation::GetTickCount,
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO, VIRTUAL_KEY, VK_LBUTTON, VK_LWIN, VK_MBUTTON,
            VK_MENU, VK_RBUTTON, VK_RWIN,
        },
        Shell::{
            QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
        },
        WindowsAndMessaging::{
            GA_ROOT, GW_HWNDNEXT, GWL_EXSTYLE, GWL_STYLE, GetAncestor, GetClassNameW, GetForegroundWindow,
            GetWindow, GetWindowLongW, GetWindowRect, IsIconic, IsWindow, IsZoomed, SW_RESTORE,
            SetForegroundWindow, ShowWindowAsync, WINDOW_EX_STYLE, WINDOW_STYLE, WS_CAPTION,
            WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_VISIBLE, WindowFromPoint,
        },
    },
};

use super::{
    apps,
    message_window::WindowId,
    process::{self, Process},
};
use crate::window::Native;

/// The taskbar and the flyout with the hidden tray icons. A click there puts them in front.
const TASKBAR: [&str; 4] = [
    "Shell_TrayWnd",
    "Shell_SecondaryTrayWnd",
    "NotifyIconOverflowWindow",
    "TopLevelWindowForOverflowXamlIsland",
];
/// The desktop behind all windows.
const DESKTOP: [&str; 2] = ["Progman", "WorkerW"];

/// How long a window may take to come to the front.
const ACTIVATION: Duration = Duration::from_millis(400);
/// After this time without a key or a movement nobody is in the middle of anything.
const ABSENT: Duration = Duration::from_mins(1);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    window: WindowId,
    /// Windows gives the handles of closed windows to new ones.
    process: u32,
}

impl Target {
    pub fn current() -> Option<Target> {
        let front = unsafe { GetForegroundWindow() };
        let process = process::id_of_window(front)?;
        let is_ours = process == std::process::id();
        if is_ours && is_visible(front) {
            return None;
        }
        // After a click on the tray icon the taskbar is in front, or the hidden window that
        // owns the menu. The user means the window they worked in before.
        if is_ours || TASKBAR.contains(&class_name(front).as_str()) {
            return last_used_window(front, None);
        }
        Some(Target { window: WindowId::new(front), process })
    }

    /// Windows keeps its windows in the order they were used, but not those that float above
    /// the others. Of these only the one counts that is known.
    pub fn behind(window: &Native, known: Option<&Target>) -> Option<Target> {
        last_used_window(window.0.hwnd(), known)
    }

    /// The window at a point of the screen, unless it is part of the desktop or one of ours.
    pub fn at(point: POINT) -> Option<Target> {
        let window = unsafe { GetAncestor(WindowFromPoint(point), GA_ROOT) };
        let process = process::id_of_window(window).filter(|id| *id != std::process::id())?;
        let class = class_name(window);
        let is_desktop = DESKTOP.contains(&class.as_str()) || TASKBAR.contains(&class.as_str());
        (!is_desktop).then(|| Target { window: WindowId::new(window), process })
    }

    pub fn app(&self) -> Option<SourceApp> {
        if self.exists() { apps::of_window(self.hwnd()) } else { None }
    }

    pub fn activate(&self) -> bool {
        if self.is_in_front() {
            return true;
        }
        if !self.exists() {
            return false;
        }
        unsafe {
            if IsIconic(self.hwnd()).as_bool() {
                let _ = ShowWindowAsync(self.hwnd(), SW_RESTORE);
            }
            let _ = SetForegroundWindow(self.hwnd());
        }
        let start = Instant::now();
        while !self.is_in_front() {
            if start.elapsed() > ACTIVATION {
                return false;
            }
            thread::sleep(Duration::from_millis(5));
        }
        true
    }

    pub fn hwnd(&self) -> HWND {
        self.window.hwnd()
    }

    pub fn exists(&self) -> bool {
        let is_window = unsafe { IsWindow(Some(self.hwnd())) }.as_bool();
        is_window && process::id_of_window(self.hwnd()) == Some(self.process)
    }

    pub fn is_in_front(&self) -> bool {
        WindowId::new(unsafe { GetForegroundWindow() }) == self.window && self.exists()
    }

    /// Whether Windows keeps our key presses away from the window.
    pub fn is_out_of_reach(&self) -> bool {
        Process::open(self.process).is_none_or(|process| process.is_above_us())
    }

    pub fn class_name(&self) -> String {
        class_name(self.hwnd())
    }

    /// The file name of the program in lower case. Empty when Windows does not tell it.
    pub fn program(&self) -> String {
        apps::program_of(self.process).unwrap_or_default()
    }
}

/// The first window behind `front` the user could have worked in: visible, not minimised, not
/// one of the small helpers and overlays that float above everything, unless it is `known`.
fn last_used_window(front: HWND, known: Option<&Target>) -> Option<Target> {
    let behind = |window: &HWND| unsafe { GetWindow(*window, GW_HWNDNEXT) }.ok();
    let is_known = |window: HWND| known.is_some_and(|known| known.hwnd() == window);
    std::iter::successors(behind(&front), behind)
        .filter(|window| is_visible(*window) && !unsafe { IsIconic(*window) }.as_bool())
        .find(|window| !is_helper(*window) || is_known(*window))
        .and_then(|window| {
            let process = process::id_of_window(window).filter(|id| *id != std::process::id())?;
            Some(Target { window: WindowId::new(window), process })
        })
}

fn is_helper(window: HWND) -> bool {
    let helper = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let style = WINDOW_EX_STYLE(unsafe { GetWindowLongW(window, GWL_EXSTYLE) } as u32);
    (style & helper).0 != 0
}

/// Whether a window is really shown. Closed packaged apps and windows on other virtual
/// desktops count as visible but are cloaked.
fn is_visible(window: HWND) -> bool {
    let mut cloaked = 0u32;
    unsafe {
        let size = size_of_val(&cloaked) as u32;
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size);
        // `IsWindowVisible` also asks the desktop, and that of the tests is never shown.
        let style = WINDOW_STYLE(GetWindowLongW(window, GWL_STYLE) as u32);
        style.contains(WS_VISIBLE) && cloaked == 0
    }
}

pub fn class_name(window: HWND) -> String {
    let mut name = [0u16; 256];
    let length = unsafe { GetClassNameW(window, &mut name) };
    String::from_utf16_lossy(&name[..usize::try_from(length).unwrap_or(0)])
}

pub fn app_icon(app: &SourceApp) -> Option<Vec<u8>> {
    apps::icon(app)
}

/// A user goes to another window with a mouse button, Alt or the Windows key, and that window can
/// be seen.
pub fn is_stolen() -> bool {
    let front = unsafe { GetForegroundWindow() };
    let is_seen =
        is_visible(front) && !unsafe { MonitorFromWindow(front, MONITOR_DEFAULTTONULL) }.is_invalid();
    let is_held = |key: &VIRTUAL_KEY| unsafe { GetAsyncKeyState(key.0.into()) } < 0;
    let by_hand = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_MENU, VK_LWIN, VK_RWIN].iter().any(is_held);
    !is_seen && !by_hand && since_input().is_some_and(|time| time < ABSENT)
}

fn since_input() -> Option<Duration> {
    let mut last = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let is_known = unsafe { GetLastInputInfo(&mut last) }.as_bool();
    is_known.then(|| Duration::from_millis(unsafe { GetTickCount() }.wrapping_sub(last.dwTime).into()))
}

pub fn is_full_screen() -> bool {
    let state = unsafe { SHQueryUserNotificationState() };
    let is_busy = state.is_ok_and(|state| {
        matches!(state, QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE)
    });
    is_busy || covers_monitor(unsafe { GetForegroundWindow() })
}

/// Whether a window fills its whole monitor without being maximised or the desktop itself.
fn covers_monitor(window: HWND) -> bool {
    let class = class_name(window);
    if class.is_empty() || DESKTOP.contains(&class.as_str()) || TASKBAR.contains(&class.as_str()) {
        return false;
    }
    if process::id_of_window(window) == Some(std::process::id()) {
        return false;
    }
    let mut rect = RECT::default();
    let mut monitor = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        // A maximised window reaches the edges too when the taskbar hides itself.
        let style = WINDOW_STYLE(GetWindowLongW(window, GWL_STYLE) as u32);
        if IsZoomed(window).as_bool() && style.contains(WS_CAPTION) {
            return false;
        }
        if GetWindowRect(window, &mut rect).is_err() {
            return false;
        }
        let handle = MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST);
        if !GetMonitorInfoW(handle, &mut monitor).as_bool() {
            return false;
        }
    }
    contains(&rect, &monitor.rcMonitor)
}

fn contains(outer: &RECT, inner: &RECT) -> bool {
    outer.left <= inner.left
        && outer.top <= inner.top
        && outer.right >= inner.right
        && outer.bottom >= inner.bottom
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_fills_the_monitor_only_when_it_reaches_every_edge() {
        let monitor = RECT { left: -1920, top: 0, right: 0, bottom: 1080 };
        assert!(contains(&monitor, &monitor));
        assert!(contains(&RECT { left: -1928, top: -8, right: 8, bottom: 1088 }, &monitor));
        assert!(!contains(&RECT { bottom: 1040, ..monitor }, &monitor));
        assert!(!contains(&RECT { left: -1919, ..monitor }, &monitor));
    }

    #[test]
    fn a_missing_window_is_no_target() {
        let gone = Target { window: WindowId::new(HWND::default()), process: 0 };
        assert!(!gone.exists() && !gone.is_in_front() && !gone.activate());
        assert!(gone.app().is_none());
        assert!(!covers_monitor(HWND::default()));
        assert_eq!(gone.class_name(), "");
        assert_eq!(gone.program(), "");
    }
}
