use std::{
    cell::{Cell, RefCell},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use windows::{
    Wdk::System::SystemServices::RtlGetVersion,
    Win32::{
        Foundation::{HINSTANCE, HMODULE, HWND, LPARAM, LRESULT, WPARAM},
        System::{
            LibraryLoader::{GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
            SystemInformation::OSVERSIONINFOW,
        },
        UI::{
            HiDpi::{GetDpiForSystem, GetDpiForWindow, GetSystemMetricsForDpi},
            Input::KeyboardAndMouse::GetDoubleClickTime,
            Shell::{
                NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
                NIN_SELECT, NINF_KEY, NOTIFY_ICON_MESSAGE, NOTIFYICON_VERSION_4, NOTIFYICONDATAW,
                Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                AppendMenuW, ChangeWindowMessageFilterEx, CreateIconFromResourceEx, CreatePopupMenu,
                FindWindowW, GetSystemMetrics, HICON, HMENU, IMAGE_ICON, KillTimer, LR_DEFAULTCOLOR,
                LoadImageW, MF_CHECKED, MF_SEPARATOR, MF_STRING, MSGFLT_ALLOW, RegisterWindowMessageW,
                SM_CXSMICON, SM_MENUDROPALIGNMENT, SetForegroundWindow, SetMenuDefaultItem, SetTimer,
                TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTALIGN, TPM_RIGHTBUTTON,
                TrackPopupMenuEx, WM_CLOSE, WM_CONTEXTMENU, WM_DESTROY, WM_DISPLAYCHANGE, WM_ENDSESSION,
                WM_NULL, WM_SETTINGCHANGE, WM_TIMER,
            },
        },
    },
    core::{HSTRING, Owned, PCSTR, PCWSTR, w},
};

use super::{
    message_window::{Kind, MessageWindow, WM_OWN, WindowId},
    pixels::{self, Effort},
};
use crate::{
    Result,
    tray::{TrayEvent, TrayState, menu, tooltip},
};

/// What the taskbar sends about the icon.
const WM_ICON: u32 = WM_OWN;
const WM_UPDATE: u32 = WM_OWN + 1;

const ICON_ID: u32 = 1;
const RETRY_TIMER: usize = 1;
/// Wait between attempts to add the icon while the taskbar is not there or too busy.
const RETRY: u32 = 2_000;

pub struct Tray {
    state: Arc<Mutex<TrayState>>,
    window: MessageWindow,
}

impl Tray {
    pub fn new(state: TrayState, on_event: impl Fn(TrayEvent) + Send + 'static) -> Result<Tray> {
        let state = Arc::new(Mutex::new(state));
        let shared = state.clone();
        let window = MessageWindow::spawn("copyard-tray", Kind::TopLevel, move |window| {
            let icon = Icon {
                window,
                state: shared,
                image: RefCell::new(None),
                is_shown: Cell::new(false),
                last_open: Cell::new(None),
                // Explorer sends this to every window when it has started again.
                taskbar_created: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
                on_event: Box::new(on_event),
            };
            unsafe {
                // Needed when Copyard runs as administrator.
                let _ = ChangeWindowMessageFilterEx(window.hwnd(), icon.taskbar_created, MSGFLT_ALLOW, None);
            }
            allow_dark_menus();
            icon.show();
            Ok(move |message, wparam, lparam| icon.handle(message, wparam, lparam))
        })?;
        Ok(Tray { state, window })
    }

    pub fn update(&self, state: TrayState) {
        *self.state.lock().unwrap_or_else(PoisonError::into_inner) = state;
        if let Err(error) = self.window.id().post(WM_UPDATE, 0, 0) {
            log::warn!("could not update the tray icon: {error}");
        }
    }
}

struct Icon {
    window: WindowId,
    state: Arc<Mutex<TrayState>>,
    image: RefCell<Option<Owned<HICON>>>,
    is_shown: Cell<bool>,
    last_open: Cell<Option<Instant>>,
    taskbar_created: u32,
    on_event: Box<dyn Fn(TrayEvent)>,
}

impl Icon {
    fn handle(&self, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        match message {
            // With version 4 the low word says what happened and `wparam` says where.
            WM_ICON => match lparam.0 as u32 & 0xffff {
                NIN_SELECT | KEY_SELECT => self.open(),
                WM_CONTEXTMENU => self.show_menu(wparam.0 as i16, (wparam.0 >> 16) as i16),
                _ => {}
            },
            WM_UPDATE => {
                self.send(NIM_MODIFY);
            }
            WM_TIMER => self.show(),
            WM_DISPLAYCHANGE => self.redraw(),
            WM_SETTINGCHANGE => {
                refresh_menu_colors();
                return None;
            }
            // Setup programs and `taskkill` close an app through its top-level windows.
            WM_CLOSE => (self.on_event)(TrayEvent::Quit),
            WM_ENDSESSION if wparam.0 != 0 => (self.on_event)(TrayEvent::Quit),
            WM_DESTROY => {
                self.send(NIM_DELETE);
            }
            _ if message == self.taskbar_created => {
                self.is_shown.set(false);
                self.redraw();
            }
            _ => return None,
        }
        Some(LRESULT(0))
    }

    /// Adds the icon. At login the taskbar may not be ready, so this tries until it is.
    fn show(&self) {
        let window = Some(self.window.hwnd());
        if self.image.borrow().is_none() {
            *self.image.borrow_mut() = load_image();
        }
        if !self.is_shown.get() {
            // The first call can report a failure although the icon was added, because the
            // taskbar answered too late. Then changing it works.
            self.is_shown.set(self.send(NIM_ADD) || self.send(NIM_MODIFY));
        }
        unsafe {
            if self.is_shown.get() {
                self.send(NIM_SETVERSION);
                let _ = KillTimer(window, RETRY_TIMER);
            } else {
                SetTimer(window, RETRY_TIMER, RETRY, None);
            }
        }
    }

    /// Loads the image again, in the size the taskbar needs now.
    fn redraw(&self) {
        // The taskbar may still use the old image until it has the new one.
        let old = self.image.replace(load_image());
        if self.is_shown.get() {
            self.send(NIM_MODIFY);
        } else {
            self.show();
        }
        drop(old);
    }

    fn send(&self, message: NOTIFY_ICON_MESSAGE) -> bool {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window.hwnd(),
            uID: ICON_ID,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: WM_ICON,
            hIcon: self.image.borrow().as_ref().map(|image| **image).unwrap_or_default(),
            ..Default::default()
        };
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        // The last place stays zero, which ends the text.
        let limit = data.szTip.len() - 1;
        for (target, unit) in data.szTip[..limit].iter_mut().zip(tooltip(&self.state()).encode_utf16()) {
            *target = unit;
        }
        unsafe { Shell_NotifyIconW(message, &data) }.as_bool()
    }

    fn state(&self) -> TrayState {
        self.state.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// A double click and the Enter key report the icon twice.
    fn open(&self) {
        let pause = Duration::from_millis(unsafe { GetDoubleClickTime() }.into());
        let now = Instant::now();
        let is_repeated = self.last_open.get().is_some_and(|last| now.duration_since(last) < pause);
        if is_repeated {
            return (self.on_event)(TrayEvent::OpenAgain);
        }
        self.last_open.set(Some(now));
        (self.on_event)(TrayEvent::Open);
    }

    fn show_menu(&self, x: i16, y: i16) {
        match choose(self.window.hwnd(), &self.state(), x.into(), y.into()) {
            Ok(Some(event)) => (self.on_event)(event),
            Ok(None) => {}
            Err(error) => log::warn!("could not show the tray menu: {error}"),
        }
    }
}

/// `NIN_KEYSELECT`: the icon was chosen with the keyboard.
const KEY_SELECT: u32 = NIN_SELECT | NINF_KEY;

/// Shows the menu and waits until the user has chosen or closed it.
fn choose(owner: HWND, state: &TrayState, x: i32, y: i32) -> windows::core::Result<Option<TrayEvent>> {
    let items = menu(state);
    unsafe {
        let menu: Owned<HMENU> = Owned::new(CreatePopupMenu()?);
        for (index, item) in items.iter().enumerate() {
            if item.starts_section {
                AppendMenuW(*menu, MF_SEPARATOR, 0, None)?;
            }
            // What follows a tab goes to the right edge, where shortcuts belong.
            let label = match item.shortcut {
                "" => item.label.to_owned(),
                shortcut => format!("{}\t{shortcut}", item.label),
            };
            let flags = if item.checked { MF_STRING | MF_CHECKED } else { MF_STRING };
            AppendMenuW(*menu, flags, index + 1, &HSTRING::from(label))?;
        }
        SetMenuDefaultItem(*menu, 1, 0)?;

        // Without being in front, the menu would stay open when the user clicks elsewhere.
        let _ = SetForegroundWindow(owner);
        let side = if GetSystemMetrics(SM_MENUDROPALIGNMENT) != 0 { TPM_RIGHTALIGN } else { TPM_LEFTALIGN };
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | side;
        let chosen = TrackPopupMenuEx(*menu, flags.0, x, y, owner, None);
        // Windows needs one more message to notice that the menu is gone.
        let _ = WindowId::new(owner).post(WM_NULL, 0, 0);
        let index = usize::try_from(chosen.0 - 1).ok();
        Ok(index.and_then(|index| items.get(index)).map(|item| item.event))
    }
}

/// The icon of the program, or a drawn one while it has none.
fn load_image() -> Option<Owned<HICON>> {
    let size = icon_size();
    unsafe {
        let program = GetModuleHandleW(None).ok().map(HINSTANCE::from);
        let first_resource = PCWSTR(std::ptr::without_provenance(1));
        if let Ok(icon) = LoadImageW(program, first_resource, IMAGE_ICON, size, size, LR_DEFAULTCOLOR) {
            return Some(Owned::new(HICON(icon.0)));
        }
        let png =
            pixels::encode_png(size as u32, size as u32, &draw_placeholder(size), Effort::Small).ok()?;
        // 0x00030000 is the only version of the icon format there is.
        CreateIconFromResourceEx(&png, true, 0x0003_0000, size, size, LR_DEFAULTCOLOR)
            .inspect_err(|error| log::warn!("could not make a tray icon: {error}"))
            .ok()
            .map(|icon| Owned::new(icon))
    }
}

/// The size of small icons on the monitor with the taskbar.
fn icon_size() -> i32 {
    unsafe {
        let dpi = match FindWindowW(w!("Shell_TrayWnd"), None) {
            Ok(taskbar) => GetDpiForWindow(taskbar),
            Err(_) => GetDpiForSystem(),
        };
        GetSystemMetricsForDpi(SM_CXSMICON, dpi).max(16)
    }
}

/// Two sheets, one behind the other, on a green tile. Red, green, blue and alpha.
fn draw_placeholder(size: i32) -> Vec<u8> {
    /// Samples per pixel in each direction, for smooth edges.
    const SAMPLES: i32 = 4;
    let mut pixels = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let mut sum = [0u32; 4];
            for sample in 0..SAMPLES * SAMPLES {
                let at = |pixel: i32, part: i32| {
                    (pixel as f32 + (part as f32 + 0.5) / SAMPLES as f32) / size as f32
                };
                if let Some(color) = placeholder_color(at(x, sample % SAMPLES), at(y, sample / SAMPLES)) {
                    sum.iter_mut().zip(color).for_each(|(sum, channel)| *sum += u32::from(channel));
                    sum[3] += 255;
                }
            }
            let covered = (sum[3] / 255).max(1);
            let samples = (SAMPLES * SAMPLES) as u32;
            pixels.extend(sum[..3].iter().map(|sum| (sum / covered) as u8));
            pixels.push((sum[3] / samples) as u8);
        }
    }
    pixels
}

/// The colour at a place between 0 and 1. `None` outside the tile.
fn placeholder_color(x: f32, y: f32) -> Option<[u8; 3]> {
    if is_in_sheet(x, y, [0.22, 0.34, 0.66, 0.82], 0.08) {
        return Some([255, 255, 255]);
    }
    if is_in_sheet(x, y, [0.36, 0.18, 0.80, 0.66], 0.08) {
        return Some([176, 222, 200]);
    }
    is_in_sheet(x, y, [0.0, 0.0, 1.0, 1.0], 0.22).then_some([24, 121, 78])
}

/// Whether a point lies in a rectangle (left, top, right, bottom) with round corners.
fn is_in_sheet(x: f32, y: f32, [left, top, right, bottom]: [f32; 4], radius: f32) -> bool {
    let beyond = |value: f32, low: f32, high: f32| (low + radius - value).max(value - high + radius).max(0.0);
    beyond(x, left, right).hypot(beyond(y, top, bottom)) <= radius
}

/// Two functions of uxtheme.dll that have a number but no name. Explorer, Notepad and most
/// browsers use them; Windows offers no other way to a dark menu.
const SET_PREFERRED_APP_MODE: usize = 135;
const FLUSH_MENU_THEMES: usize = 136;
/// Follow the dark mode of the system.
const ALLOW_DARK: i32 = 1;
/// The first Windows 10 where both have this meaning, version 1903.
const FIRST_BUILD_WITH_DARK_MENUS: u32 = 18_362;

fn allow_dark_menus() {
    if let Some(set_mode) = theme_function(SET_PREFERRED_APP_MODE) {
        let set_mode: extern "system" fn(i32) -> i32 = unsafe { std::mem::transmute(set_mode) };
        set_mode(ALLOW_DARK);
        refresh_menu_colors();
    }
}

fn refresh_menu_colors() {
    if let Some(flush) = theme_function(FLUSH_MENU_THEMES) {
        let flush: extern "system" fn() = unsafe { std::mem::transmute(flush) };
        flush();
    }
}

fn theme_function(number: usize) -> Option<unsafe extern "system" fn() -> isize> {
    if windows_build() < FIRST_BUILD_WITH_DARK_MENUS {
        return None;
    }
    unsafe {
        // Stays loaded; the interface needs it anyway.
        let library: HMODULE = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        GetProcAddress(library, PCSTR(std::ptr::without_provenance(number)))
    }
}

fn windows_build() -> u32 {
    let mut version =
        OSVERSIONINFOW { dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32, ..Default::default() };
    let _ = unsafe { RtlGetVersion(&mut version) };
    version.dwBuildNumber
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholder_is_a_tile_with_clear_corners() {
        for size in [16, 20, 24, 32] {
            let pixels = draw_placeholder(size);
            assert_eq!(pixels.len(), (size * size * 4) as usize);
            assert!(pixels[3] < 128, "the corner is clear");
            let middle = ((size / 2 * size + size / 2) * 4) as usize;
            assert_eq!(pixels[middle..middle + 4], [255, 255, 255, 255]);
        }
    }

    #[test]
    fn there_is_always_an_image() {
        assert!(load_image().is_some());
    }

    #[test]
    fn dark_menus_are_known_to_this_windows() {
        assert!(windows_build() > 10_000);
        if windows_build() >= FIRST_BUILD_WITH_DARK_MENUS {
            assert!(theme_function(SET_PREFERRED_APP_MODE).is_some());
            assert!(theme_function(FLUSH_MENU_THEMES).is_some());
        }
    }
}
