//! The tray icon in front of a taskbar that exists only for these tests.
//!
//! Programs find the taskbar by its window class on their own desktop. The one these tests
//! run on has none, so the icon never appears on the screen of the person at the computer.

use std::{
    cell::RefCell,
    sync::mpsc::{Receiver, Sender, channel},
    thread::{self, JoinHandle},
    time::Duration,
};

use copyard_platform::tray::{Tray, TrayEvent, TrayState};
use windows::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        System::DataExchange::COPYDATASTRUCT,
        UI::{
            Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_RETURN},
            Shell::{NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NIN_SELECT, NOTIFY_ICON_MESSAGE},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW,
                GetMenuItemCount, GetMenuState, GetMenuStringW, GetMessageW, HMENU, HWND_BROADCAST,
                MF_BYPOSITION, MF_CHECKED, MF_SEPARATOR, MN_GETHMENU, MSG, PostMessageW, PostQuitMessage,
                RegisterClassW, RegisterWindowMessageW, SendMessageW, WINDOW_EX_STYLE, WM_CLOSE,
                WM_CONTEXTMENU, WM_COPYDATA, WM_DESTROY, WM_KEYDOWN, WNDCLASSW, WS_POPUP,
            },
        },
    },
    core::w,
};

pub const TESTS: &[(&str, fn())] = tests![
    the_icon_comes_with_the_taskbar_and_goes_with_the_app,
    the_tooltip_follows_the_state,
    a_double_click_is_told_from_two_clicks,
    the_menu_shows_the_state_and_reports_the_choice,
];

/// How long anything may take.
const PATIENCE: Duration = Duration::from_secs(10);

/// What a program told the taskbar about its icon.
struct Call {
    message: NOTIFY_ICON_MESSAGE,
    data: Vec<u8>,
}

impl Call {
    /// The taskbar gets a header of two numbers and a `NOTIFYICONDATAW` with handles of 32
    /// bits. That is not documented, but every replacement for the taskbar relies on it.
    fn number(&self, offset: usize) -> u32 {
        u32::from_le_bytes(self.data[offset..offset + 4].try_into().unwrap())
    }

    fn window(&self) -> HWND {
        HWND(self.number(12) as usize as *mut _)
    }

    /// The message the program wants to get when something happens to the icon.
    fn callback(&self) -> u32 {
        self.number(24)
    }

    fn tooltip(&self) -> String {
        let (units, _) = self.data[32..].as_chunks();
        let units = units.iter().map(|unit| u16::from_le_bytes(*unit));
        String::from_utf16(&units.take_while(|unit| *unit != 0).collect::<Vec<_>>()).unwrap()
    }
}

thread_local! {
    static CALLS: RefCell<Option<Sender<Call>>> = const { RefCell::new(None) };
}

struct Taskbar {
    window: isize,
    calls: Receiver<Call>,
    thread: Option<JoinHandle<()>>,
}

impl Taskbar {
    fn start() -> Taskbar {
        let (sender, calls) = channel();
        let (ready, window) = channel();
        let thread = thread::spawn(move || unsafe {
            CALLS.set(Some(sender));
            let class = w!("Shell_TrayWnd");
            let details = WNDCLASSW { lpfnWndProc: Some(answer), lpszClassName: class, ..Default::default() };
            RegisterClassW(&details);
            let style = WINDOW_EX_STYLE::default();
            let window = CreateWindowExW(style, class, None, WS_POPUP, 0, 0, 0, 0, None, None, None, None);
            ready.send(window.unwrap().0 as isize).unwrap();
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                DispatchMessageW(&message);
            }
        });
        let window = window.recv().unwrap();
        Taskbar { window, calls, thread: Some(thread) }
    }

    /// Tells all programs that there is a new taskbar, as Explorer does.
    fn announce(&self) {
        unsafe {
            let message = RegisterWindowMessageW(w!("TaskbarCreated"));
            PostMessageW(Some(HWND_BROADCAST), message, WPARAM(0), LPARAM(0)).unwrap();
        }
    }

    fn expect(&self, message: NOTIFY_ICON_MESSAGE) -> Call {
        let call = self.calls.recv_timeout(PATIENCE).expect("a call");
        assert_eq!(call.message, message);
        call
    }
}

impl Drop for Taskbar {
    fn drop(&mut self) {
        post(HWND(self.window as *mut _), WM_CLOSE, 0, 0);
        let _ = self.thread.take().unwrap().join();
    }
}

extern "system" fn answer(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_COPYDATA => {
            let data = unsafe { &*(lparam.0 as *const COPYDATASTRUCT) };
            let bytes = unsafe { std::slice::from_raw_parts(data.lpData.cast(), data.cbData as usize) };
            let mut call = Call { message: NIM_ADD, data: bytes.to_vec() };
            call.message = NOTIFY_ICON_MESSAGE(call.number(4));
            CALLS.with_borrow(|calls| calls.as_ref().unwrap().send(call).unwrap());
            LRESULT(1)
        }
        WM_CLOSE => {
            unsafe { DestroyWindow(window) }.unwrap();
            LRESULT(0)
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

fn post(window: HWND, message: u32, wparam: usize, lparam: isize) {
    unsafe { PostMessageW(Some(window), message, WPARAM(wparam), LPARAM(lparam)) }.unwrap();
}

fn start(state: TrayState) -> (Tray, Receiver<TrayEvent>) {
    let (sender, events) = channel();
    let on_event = move |event| {
        let _ = sender.send(event);
    };
    (Tray::new(state, on_event).unwrap(), events)
}

fn the_icon_comes_with_the_taskbar_and_goes_with_the_app() {
    let (tray, _events) = start(TrayState::default());
    let taskbar = Taskbar::start();
    // The second time is a restart of Explorer.
    for _ in 0..2 {
        taskbar.announce();
        let call = taskbar.expect(NIM_ADD);
        assert_ne!(call.number(28), 0, "there is an image");
        taskbar.expect(NIM_SETVERSION);
    }
    drop(tray);
    taskbar.expect(NIM_DELETE);
}

fn the_tooltip_follows_the_state() {
    let taskbar = Taskbar::start();
    let (tray, _events) = start(TrayState::default());
    assert_eq!(taskbar.expect(NIM_ADD).tooltip(), "Copyard");
    taskbar.expect(NIM_SETVERSION);
    tray.update(TrayState { paused: true, stack: Some(3), ..Default::default() });
    assert_eq!(taskbar.expect(NIM_MODIFY).tooltip(), "Copyard: 3 clips in the stack, paused");
}

fn a_double_click_is_told_from_two_clicks() {
    let taskbar = Taskbar::start();
    let (_tray, events) = start(TrayState::default());
    let icon = taskbar.expect(NIM_ADD);
    post(icon.window(), icon.callback(), 0, NIN_SELECT as isize);
    post(icon.window(), icon.callback(), 0, NIN_SELECT as isize);
    // Ends the app, so nothing can come after it.
    post(icon.window(), WM_CLOSE, 0, 0);
    let events = [(); 3].map(|()| events.recv_timeout(PATIENCE).unwrap());
    assert_eq!(events, [TrayEvent::Open, TrayEvent::OpenAgain, TrayEvent::Quit]);
}

fn the_menu_shows_the_state_and_reports_the_choice() {
    let taskbar = Taskbar::start();
    let state = TrayState {
        paused: true,
        stack: None,
        shortcut: "Ctrl+Shift+V".to_owned(),
        screenshot_shortcut: Some("Ctrl+PrtSc".to_owned()),
        has_cards: true,
        has_update: true,
    };
    let (_tray, events) = start(state);
    let icon = taskbar.expect(NIM_ADD);

    let open_menu = || {
        post(icon.window(), icon.callback(), 0, WM_CONTEXTMENU as isize);
        // The class of every open menu.
        let find = || unsafe { FindWindowW(w!("#32768"), None) }.ok();
        let start = std::time::Instant::now();
        while start.elapsed() < PATIENCE {
            if let Some(menu) = find() {
                return menu;
            }
            thread::sleep(Duration::from_millis(2));
        }
        panic!("no menu");
    };
    let press = |key: VIRTUAL_KEY| post(icon.window(), WM_KEYDOWN, key.0.into(), 1);

    let lines = lines(open_menu());
    let expected = [
        ("Open Copyard\tCtrl+Shift+V", false),
        ("Take a screenshot\tCtrl+PrtSc", false),
        ("Put away what is on the screen", false),
        ("Collect a stack", false),
        ("Pause recording", true),
        ("Settings", false),
        ("A new version is out", false),
        ("Quit Copyard", false),
    ];
    assert_eq!(lines, expected.map(|(label, checked)| (label.to_owned(), checked)));
    (0..5).for_each(|_| press(VK_DOWN));
    press(VK_RETURN);
    assert_eq!(events.recv_timeout(PATIENCE), Ok(TrayEvent::TogglePause));

    open_menu();
    press(VK_ESCAPE);
    post(icon.window(), WM_CLOSE, 0, 0);
    assert_eq!(events.recv_timeout(PATIENCE), Ok(TrayEvent::Quit));
}

/// The text of each line in an open menu, and whether it has a check mark.
fn lines(menu: HWND) -> Vec<(String, bool)> {
    unsafe {
        let menu = HMENU(SendMessageW(menu, MN_GETHMENU, None, None).0 as *mut _);
        (0..GetMenuItemCount(Some(menu)) as u32)
            .filter_map(|line| {
                let state = GetMenuState(menu, line, MF_BYPOSITION);
                let mut text = [0; 100];
                let length = GetMenuStringW(menu, line, Some(&mut text), MF_BYPOSITION);
                let text = String::from_utf16(&text[..length as usize]).unwrap();
                (state & MF_SEPARATOR.0 == 0).then_some((text, state & MF_CHECKED.0 != 0))
            })
            .collect()
    }
}
