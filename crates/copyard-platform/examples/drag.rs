//! Drags a text into other windows with a real mouse, which no test does (Windows only).
//!
//! It checks itself, on a machine nobody is using, such as a build server. It opens three small
//! windows: the text comes from the first one, the second one takes it, and the third one knows
//! nothing about dragging. The clipboard stays as it is.
//!
//! ```text
//! cargo run -p copyard-platform --example drag
//! ```

#[cfg(not(windows))]
fn main() {
    println!("only the Windows version can check itself");
}

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    match std::env::args().nth(1).as_deref() {
        Some(check::FIELD) => check::show_field(),
        _ => check::run(),
    }
}

#[cfg(windows)]
mod check {
    use std::{
        error::Error,
        io::{BufRead, BufReader},
        process::{Child, Command, Stdio},
        sync::mpsc,
        thread,
        time::{Duration, Instant},
    };

    use copyard_core::Payload;
    use copyard_platform::drag::{self, Colors, Goods, Label, Landing};
    use windows::{
        Win32::{
            Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
            System::{LibraryLoader::LoadLibraryW, Ole::OleInitialize},
            UI::{
                HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
                Input::KeyboardAndMouse::{
                    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT,
                    KEYEVENTF_KEYUP, MOUSE_EVENT_FLAGS, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEINPUT,
                    SendInput, VK_ESCAPE, VK_LBUTTON,
                },
                WindowsAndMessaging::{
                    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos,
                    GetForegroundWindow, GetMessageW, GetWindowRect, MSG, PM_REMOVE, PeekMessageW,
                    RegisterClassW, SendMessageW, SetCursorPos, TranslateMessage, WM_GETTEXT, WM_LBUTTONDOWN,
                    WNDCLASSW, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
                },
            },
        },
        core::{HSTRING, PCWSTR, w},
    };

    type Result<T> = std::result::Result<T, Box<dyn Error>>;

    /// Shows a text field of the given class.
    pub const FIELD: &str = "--field";

    const TEXT: &str = "Dragged by Copyard: ğüşiöç";

    fn window(class: PCWSTR, title: PCWSTR, left: i32) -> Result<HWND> {
        let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
        Ok(unsafe {
            CreateWindowExW(WS_EX_TOPMOST, class, title, style, left, 60, 320, 200, None, None, None, None)?
        })
    }

    pub fn show_field() -> Result<()> {
        let mut arguments = std::env::args().skip(2);
        let class = HSTRING::from(arguments.next().ok_or("no class")?);
        let left = arguments.next().ok_or("no place")?.parse()?;
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
            OleInitialize(None)?;
            // The field with formatting takes what is dropped on it, the simple one does not.
            LoadLibraryW(w!("Msftedit.dll"))?;
            let window = window(PCWSTR(class.as_ptr()), w!(""), left)?;
            println!("{}", window.0 as isize);
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        Ok(())
    }

    /// A text field in another process.
    struct Field {
        process: Child,
        window: HWND,
    }

    impl Field {
        fn open(class: &str, left: i32) -> Result<Field> {
            let mut process = Command::new(std::env::current_exe()?)
                .args([FIELD, class, &left.to_string()])
                .stdout(Stdio::piped())
                .spawn()?;
            let mut line = String::new();
            let output = process.stdout.take().ok_or("no output")?;
            BufReader::new(output).read_line(&mut line)?;
            let window = HWND(line.trim().parse::<isize>()? as *mut _);
            Ok(Field { process, window })
        }

        fn text(&self) -> String {
            let mut text = [0u16; 200];
            let (size, start) = (WPARAM(text.len()), LPARAM(text.as_mut_ptr() as isize));
            let length = unsafe { SendMessageW(self.window, WM_GETTEXT, Some(size), Some(start)) };
            String::from_utf16_lossy(&text[..length.0 as usize])
        }

        /// Whether it is in front, a moment after something happened.
        fn is_in_front(&self) -> bool {
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(1) {
                if unsafe { GetForegroundWindow() } == self.window {
                    return true;
                }
                thread::sleep(Duration::from_millis(20));
            }
            false
        }
    }

    impl Drop for Field {
        fn drop(&mut self) {
            let _ = self.process.kill();
            let _ = self.process.wait();
        }
    }

    pub fn run() -> Result<()> {
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
            OleInitialize(None)?;
        }
        let mut before = POINT::default();
        unsafe { GetCursorPos(&mut before) }?;
        let result = check();
        send(MOUSEEVENTF_LEFTUP);
        unsafe { SetCursorPos(before.x, before.y) }?;
        result
    }

    fn check() -> Result<()> {
        let source = source()?;
        let takes = Field::open("RICHEDIT50W", 420)?;
        let refuses = Field::open("EDIT", 780)?;

        let landing = drag(source, middle(takes.window)?, false)?;
        expect(matches!(landing, Landing::Taken(Some(_))), "it is taken", &landing)?;
        expect(takes.text().trim_end() == TEXT, "the text arrives", &takes.text())?;

        let landing = drag(source, middle(refuses.window)?, false)?;
        expect(matches!(landing, Landing::Refused(_)), "it is refused", &landing)?;
        expect(refuses.is_in_front(), "the cursor is in the other field", &())?;
        expect(refuses.text().is_empty(), "nothing was pasted yet", &refuses.text())?;

        let landing = drag(source, middle(takes.window)?, true)?;
        expect(matches!(landing, Landing::Nowhere), "Escape ends it", &landing)?;
        expect(takes.text().trim_end() == TEXT, "nothing arrives then", &takes.text())?;

        unsafe { DestroyWindow(source) }?;
        println!("ok");
        Ok(())
    }

    fn expect(is_so: bool, what: &str, found: &dyn std::fmt::Debug) -> Result<()> {
        if !is_so {
            return Err(format!("not so: {what}, but {found:?}").into());
        }
        println!("{what}");
        Ok(())
    }

    /// The window the text is dragged from.
    fn source() -> Result<HWND> {
        unsafe extern "system" fn handle(
            window: HWND,
            message: u32,
            wparam: WPARAM,
            lparam: LPARAM,
        ) -> LRESULT {
            unsafe { DefWindowProcW(window, message, wparam, lparam) }
        }
        unsafe {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(handle),
                lpszClassName: w!("Copyard drags"),
                ..Default::default()
            })
        };
        window(w!("Copyard drags"), w!("Copyard drags"), 60)
    }

    fn middle(window: HWND) -> Result<POINT> {
        let mut frame = RECT::default();
        unsafe { GetWindowRect(window, &mut frame) }?;
        let (x, y) = ((frame.left + frame.right) / 2, (frame.top + frame.bottom) / 2);
        Ok(POINT { x, y })
    }

    /// Drags the text from the window to a place, as a hand would.
    fn drag(source: HWND, to: POINT, escape: bool) -> Result<Landing> {
        let from = middle(source)?;
        let (sender, hand) = mpsc::channel();
        let moving = thread::spawn(move || {
            let result = move_hand(from, to, escape, || hand.recv_timeout(Duration::from_secs(3)).is_ok());
            send(MOUSEEVENTF_LEFTUP);
            result
        });
        wait_for_button(source)?;
        sender.send(())?;
        let goods = Goods { payloads: vec![Payload::text(TEXT)], ..Goods::default() };
        let label = Label {
            text: TEXT.to_owned(),
            picture: None,
            count: 1,
            colors: Colors {
                ground: [0x2B, 0x5F, 0xD4],
                ink: [0xFF; 3],
                seam: [0xFF, 0xC0, 0x4D],
                on_seam: [0x1A, 0x1D, 0x22],
            },
            scale: 1.5,
        };
        let landing = drag::carry(goods, &label)?;
        moving.join().map_err(|_| "the hand failed")??;
        handle_messages(Duration::from_millis(200));
        if unsafe { GetAsyncKeyState(VK_LBUTTON.0.into()) } < 0 {
            return Err("the mouse button is still down".into());
        }
        Ok(landing)
    }

    fn move_hand(
        from: POINT,
        to: POINT,
        escape: bool,
        is_picked_up: impl Fn() -> bool,
    ) -> std::result::Result<(), String> {
        const STEPS: i32 = 30;
        unsafe { SetCursorPos(from.x, from.y) }.map_err(|error| error.to_string())?;
        thread::sleep(Duration::from_millis(60));
        send(MOUSEEVENTF_LEFTDOWN);
        if !is_picked_up() {
            return Err("the button never came down".to_owned());
        }
        let mut last = from;
        for step in 1..=STEPS {
            let mut now = POINT::default();
            unsafe { GetCursorPos(&mut now) }.map_err(|error| error.to_string())?;
            if (now.x - last.x).abs() + (now.y - last.y).abs() > 2 {
                return Err("somebody else moves the mouse".to_owned());
            }
            let at = |from: i32, to: i32| from + (to - from) * step / STEPS;
            last = POINT { x: at(from.x, to.x), y: at(from.y, to.y) };
            unsafe { SetCursorPos(last.x, last.y) }.map_err(|error| error.to_string())?;
            thread::sleep(Duration::from_millis(12));
        }
        thread::sleep(Duration::from_millis(120));
        if escape {
            press_escape();
            thread::sleep(Duration::from_millis(80));
        }
        Ok(())
    }

    /// Handles messages until the mouse button goes down in the window.
    fn wait_for_button(window: HWND) -> Result<()> {
        let start = Instant::now();
        let mut message = MSG::default();
        while start.elapsed() < Duration::from_secs(3) {
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                if message.message == WM_LBUTTONDOWN && message.hwnd == window {
                    return Ok(());
                }
                unsafe { DispatchMessageW(&message) };
            }
            thread::sleep(Duration::from_millis(5));
        }
        Err("the window got no click".into())
    }

    fn handle_messages(time: Duration) {
        let start = Instant::now();
        let mut message = MSG::default();
        while start.elapsed() < time {
            while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
                unsafe { DispatchMessageW(&message) };
            }
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn send(flags: MOUSE_EVENT_FLAGS) {
        let mouse = MOUSEINPUT { dwFlags: flags, ..Default::default() };
        let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: mouse } };
        unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
    }

    fn press_escape() {
        for flags in [Default::default(), KEYEVENTF_KEYUP] {
            let key = KEYBDINPUT { wVk: VK_ESCAPE, dwFlags: flags, ..Default::default() };
            let input = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: key } };
            unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
        }
    }
}
