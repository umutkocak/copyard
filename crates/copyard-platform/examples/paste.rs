//! Pastes into another window with real key presses, which no test does.
//!
//! By hand: start it, then click into the window that should get the text.
//!
//! ```text
//! cargo run -p copyard-platform --example paste -- "Some text"
//! ```
//!
//! Worth trying on Windows: Notepad, a browser, Windows Terminal, the classic console, Git
//! Bash, a program that runs as administrator (this must fail with an explanation), and all
//! of them while Ctrl or Shift is held down.
//!
//! On a machine nobody is using, such as a build server, it can check itself. It then opens a
//! text field in a second process and pastes into that (Windows only):
//!
//! ```text
//! cargo run -p copyard-platform --example paste -- --check
//! ```
//!
//! Both replace what is on the clipboard. This one leaves it alone and only looks whether the
//! right keys arrive in the right one of two windows (Windows only):
//!
//! ```text
//! cargo run -p copyard-platform --example paste -- --keys
//! ```

use std::{error::Error, thread, time::Duration};

use copyard_core::Payload;
use copyard_platform::{clipboard, foreground::Target, paste};

/// Shows how long each step of a paste took.
struct Print;

impl log::Log for Print {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        println!("{}", record.args());
    }

    fn flush(&self) {}
}

fn main() -> Result<(), Box<dyn Error>> {
    log::set_logger(&Print).map_err(|error| error.to_string())?;
    log::set_max_level(log::LevelFilter::Debug);
    match std::env::args().nth(1).as_deref() {
        #[cfg(windows)]
        Some("--check") => check::run(),
        #[cfg(windows)]
        Some(check::FIELD) => check::show_field(),
        #[cfg(windows)]
        Some("--keys") => keys::run(),
        #[cfg(windows)]
        Some(keys::WINDOW) => keys::show_window(),
        #[cfg(not(windows))]
        Some("--check" | "--keys") => Err("only the Windows version can check itself".into()),
        text => paste_by_hand(text.unwrap_or("Pasted by Copyard")),
    }
}

fn paste_by_hand(text: &str) -> Result<(), Box<dyn Error>> {
    if !paste::is_allowed() {
        paste::request_permission();
        return Err("the system does not let this program press keys yet".into());
    }
    for seconds in (1..=5).rev() {
        println!("Click into the window that should get the text. {seconds}");
        thread::sleep(Duration::from_secs(1));
    }
    let target = Target::current().ok_or("no window is in front")?;
    let app = target.app().map_or_else(|| "an unknown app".to_owned(), |app| app.name);
    clipboard::write(&[Payload::text(text)])?;
    paste::paste_into(&target)?;
    println!("Pasted into {app}");
    Ok(())
}

#[cfg(windows)]
mod keys {
    use std::{
        error::Error,
        io::{BufRead, BufReader},
        process::{Child, Command, Stdio},
        sync::mpsc::{Receiver, channel},
        thread,
        time::{Duration, Instant},
    };

    use copyard_platform::{
        foreground::Target,
        hotkey::{Hotkeys, Key},
        paste,
    };
    use windows::{
        Win32::{
            Foundation::{HWND, LPARAM, LRESULT, WPARAM},
            UI::{
                Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_LCONTROL, VK_V},
                WindowsAndMessaging::{
                    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetForegroundWindow, GetMessageW,
                    GetWindowThreadProcessId, MSG, RegisterClassW, SetForegroundWindow, WM_KEYDOWN, WM_KEYUP,
                    WNDCLASSW, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
                },
            },
        },
        core::w,
    };

    /// Shows a window that tells which keys it gets.
    pub const WINDOW: &str = "--window";

    pub fn show_window() -> Result<(), Box<dyn Error>> {
        unsafe extern "system" fn handle(window: HWND, message: u32, key: WPARAM, more: LPARAM) -> LRESULT {
            if message == WM_KEYDOWN || message == WM_KEYUP {
                let way = if message == WM_KEYDOWN { "down" } else { "up" };
                let control = unsafe { GetKeyState(VK_CONTROL.0.into()) } < 0;
                println!("{way} {}{}", key.0, if control { " with Ctrl" } else { "" });
            }
            unsafe { DefWindowProcW(window, message, key, more) }
        }
        let left = std::env::args().nth(2).ok_or("no place")?.parse()?;
        unsafe {
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(handle),
                lpszClassName: w!("Copyard keys"),
                ..Default::default()
            });
            let window = CreateWindowExW(
                WS_EX_TOPMOST,
                w!("Copyard keys"),
                w!("Copyard looks for keys"),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                left,
                60,
                320,
                120,
                None,
                None,
                None,
                None,
            )?;
            let _ = SetForegroundWindow(window);
            println!("ready");
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                DispatchMessageW(&message);
            }
        }
        Ok(())
    }

    struct Window {
        process: Child,
        lines: Receiver<String>,
        target: Target,
    }

    impl Window {
        fn open(left: &str) -> Result<Window, Box<dyn Error>> {
            let mut process =
                Command::new(std::env::current_exe()?).args([WINDOW, left]).stdout(Stdio::piped()).spawn()?;
            let output = process.stdout.take().ok_or("no output")?;
            let (sender, lines) = channel();
            thread::spawn(move || {
                for line in BufReader::new(output).lines().map_while(Result::ok) {
                    let _ = sender.send(line);
                }
            });
            lines.recv_timeout(Duration::from_secs(5))?;
            let start = Instant::now();
            loop {
                if front_process() == process.id()
                    && let Some(target) = Target::current()
                {
                    return Ok(Window { process, lines, target });
                }
                if start.elapsed() > Duration::from_secs(3) {
                    process.kill()?;
                    return Err("the window did not come to the front".into());
                }
                thread::sleep(Duration::from_millis(20));
            }
        }

        fn heard(&self) -> Vec<String> {
            thread::sleep(Duration::from_millis(150));
            self.lines.try_iter().collect()
        }
    }

    impl Drop for Window {
        fn drop(&mut self) {
            let _ = self.process.kill();
            let _ = self.process.wait();
        }
    }

    fn front_process() -> u32 {
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut process)) };
        process
    }

    /// The first window is behind the second one when it gets the keys, as an app is behind the
    /// panel.
    pub fn run() -> Result<(), Box<dyn Error>> {
        let (behind, front) = (Window::open("60")?, Window::open("420")?);
        behind.heard();
        front.heard();

        let paste = ["down 17 with Ctrl", "down 86 with Ctrl", "up 86 with Ctrl", "up 17"];
        paste::paste_into(&behind.target)?;
        expect(&behind.heard(), &paste)?;
        // Once more, now that it is in front already.
        paste::paste_into(&behind.target)?;
        expect(&behind.heard(), &paste)?;

        paste::press(&behind.target, Key::Tab)?;
        expect(&behind.heard(), &["down 9", "up 9"])?;
        expect(&front.heard(), &[])?;

        paste_with_the_same_keys(&behind)?;
        println!("ok");
        Ok(())
    }

    /// While a stack waits, Copyard has the paste keys. It must not hear those that it presses
    /// for the app itself.
    fn paste_with_the_same_keys(window: &Window) -> Result<(), Box<dyn Error>> {
        let (sender, presses) = channel();
        let hotkeys = Hotkeys::new(move |_| {
            let _ = sender.send(());
        })?;
        let hold = || hotkeys.set(0, "ctrl+v".parse().ok());
        hold()?;
        for (key, down) in [(VK_LCONTROL, true), (VK_V, true), (VK_V, false), (VK_LCONTROL, false)] {
            super::check::press(key, down);
        }
        presses.recv_timeout(Duration::from_secs(1))?;
        // Windows takes only the press of the last key away from the app.
        let rest = ["down 17 with Ctrl", "up 86 with Ctrl", "up 17"];
        expect(&window.heard(), &rest)?;

        hotkeys.set(0, None)?;
        paste::paste_into(&window.target)?;
        hold()?;
        let paste = ["down 17 with Ctrl", "down 86 with Ctrl", "up 86 with Ctrl", "up 17"];
        expect(&window.heard(), &paste)?;
        match presses.try_iter().count() {
            0 => Ok(()),
            count => Err(format!("it heard its own keys {count} times").into()),
        }
    }

    fn expect(heard: &[String], wanted: &[&str]) -> Result<(), Box<dyn Error>> {
        if heard == wanted {
            return Ok(());
        }
        Err(format!("heard {heard:?} instead of {wanted:?}").into())
    }
}

#[cfg(windows)]
mod check {
    use std::{
        error::Error,
        io::{BufRead, BufReader},
        process::{Child, Command, Stdio},
        thread,
        time::{Duration, Instant},
    };

    use copyard_core::Payload;
    use copyard_platform::{clipboard, foreground::Target, paste};
    use windows::{
        Win32::{
            Foundation::{HWND, LPARAM, WPARAM},
            UI::{
                Input::KeyboardAndMouse::{
                    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
                    VK_LCONTROL, VK_LSHIFT,
                },
                WindowsAndMessaging::{
                    CreateWindowExW, DispatchMessageW, GetMessageW, MSG, SendMessageW, SetForegroundWindow,
                    TranslateMessage, WM_GETTEXT, WM_SETTEXT, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
                },
            },
        },
        core::w,
    };

    /// Shows the text field. That takes another process, because Copyard never pastes into
    /// its own windows.
    pub const FIELD: &str = "--field";

    const TEXT: &str = "Çok güzel: 1 + 1 = 2";

    pub fn show_field() -> Result<(), Box<dyn Error>> {
        unsafe {
            let style = WS_OVERLAPPEDWINDOW | WS_VISIBLE;
            let title = w!("Copyard pastes in here");
            let window = CreateWindowExW(
                WS_EX_TOPMOST,
                w!("EDIT"),
                title,
                style,
                100,
                100,
                500,
                200,
                None,
                None,
                None,
                None,
            )?;
            let _ = SetForegroundWindow(window);
            println!("{}", window.0 as isize);
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
        Ok(())
    }

    pub fn run() -> Result<(), Box<dyn Error>> {
        let program = std::env::current_exe()?;
        let mut field = Command::new(program).arg(FIELD).stdout(Stdio::piped()).spawn()?;
        let result = paste_into(&mut field);
        field.kill()?;
        field.wait()?;
        result
    }

    fn paste_into(field: &mut Child) -> Result<(), Box<dyn Error>> {
        let mut line = String::new();
        BufReader::new(field.stdout.take().ok_or("no output")?).read_line(&mut line)?;
        let window = HWND(line.trim().parse::<isize>()? as *mut _);
        let target = wait_for(|| Target::current().filter(is_this_program))
            .ok_or("the text field did not come to the front")?;

        for held in [None, Some(VK_LCONTROL), Some(VK_LSHIFT)] {
            unsafe { SendMessageW(window, WM_SETTEXT, None, Some(LPARAM(w!("").as_ptr() as isize))) };
            clipboard::write(&[Payload::text(TEXT)])?;
            if let Some(key) = held {
                press(key, true);
            }
            let result = paste::paste_into(&target);
            if let Some(key) = held {
                press(key, false);
            }
            result?;
            let text = wait_for(|| Some(text_of(window)).filter(|text| !text.is_empty()));
            if text.as_deref() != Some(TEXT) {
                return Err(format!("with {held:?} held down the field got {text:?}").into());
            }
            println!("with {held:?} held down: ok");
        }
        Ok(())
    }

    fn is_this_program(target: &Target) -> bool {
        let file = std::env::current_exe().ok().and_then(|path| path.file_name().map(|name| name.to_owned()));
        let name = file.map(|name| name.to_string_lossy().to_lowercase());
        target.app().zip(name).is_some_and(|(app, name)| app.key.ends_with(&name))
    }

    fn wait_for<T>(mut find: impl FnMut() -> Option<T>) -> Option<T> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            if let Some(found) = find() {
                return Some(found);
            }
            thread::sleep(Duration::from_millis(20));
        }
        None
    }

    fn text_of(window: HWND) -> String {
        let mut text = [0u16; 200];
        let (size, start) = (WPARAM(text.len()), LPARAM(text.as_mut_ptr() as isize));
        let length = unsafe { SendMessageW(window, WM_GETTEXT, Some(size), Some(start)) };
        String::from_utf16_lossy(&text[..length.0 as usize])
    }

    pub fn press(key: VIRTUAL_KEY, down: bool) {
        let flags = if down { Default::default() } else { KEYEVENTF_KEYUP };
        let key = KEYBDINPUT { wVk: key, dwFlags: flags, ..Default::default() };
        let input = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: key } };
        unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
    }
}
