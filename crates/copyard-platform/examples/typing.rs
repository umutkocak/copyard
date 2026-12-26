//! Types into a window of its own with real key presses, which no test does (Windows only).
//!
//! ```text
//! cargo run -p copyard-platform --example typing
//! ```
//!
//! Do this on a machine nobody is using, such as a build server: two small windows come to the
//! front for a few seconds. The clipboard stays as it is.

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    match std::env::args().nth(1).as_deref() {
        Some(check::FIELD) => check::show_field(),
        _ => check::run(),
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("Copyard types only on Windows");
}

#[cfg(windows)]
mod check {
    use std::{
        error::Error,
        fs,
        io::{BufRead, BufReader},
        path::Path,
        process::{Child, Command, Stdio},
        thread,
        time::{Duration, Instant},
    };

    use copyard_platform::{self as platform, foreground::Target, hotkey::Key, paste, typing};
    use windows::{
        Win32::{
            Foundation::{HWND, LPARAM, WPARAM},
            UI::{
                Input::KeyboardAndMouse::{
                    GetKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput,
                    VIRTUAL_KEY, VK_CAPITAL, VK_ESCAPE,
                },
                WindowsAndMessaging::{
                    CreateWindowExW, DispatchMessageW, ES_AUTOVSCROLL, ES_MULTILINE, GetForegroundWindow,
                    GetMessageW, MSG, SendMessageW, SetForegroundWindow, TranslateMessage, WINDOW_STYLE,
                    WM_GETTEXT, WM_GETTEXTLENGTH, WM_SETTEXT, WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
                },
            },
        },
        core::w,
    };

    type Outcome<T = ()> = Result<T, Box<dyn Error>>;

    /// Shows the text field. That takes another process, because Copyard never types into its
    /// own windows.
    pub const FIELD: &str = "--field";

    pub fn show_field() -> Outcome {
        let left = std::env::args().nth(2).ok_or("no place")?.parse()?;
        let lines = WINDOW_STYLE((ES_MULTILINE | ES_AUTOVSCROLL) as u32);
        unsafe {
            let window = CreateWindowExW(
                WS_EX_TOPMOST,
                w!("EDIT"),
                w!(""),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE | lines,
                left,
                60,
                420,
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

    struct Field {
        process: Child,
        window: HWND,
        target: Target,
    }

    impl Field {
        fn open(program: &Path, left: &str) -> Outcome<Field> {
            let mut process = Command::new(program).args([FIELD, left]).stdout(Stdio::piped()).spawn()?;
            let mut line = String::new();
            BufReader::new(process.stdout.take().ok_or("no output")?).read_line(&mut line)?;
            let window = HWND(line.trim().parse::<isize>()? as *mut _);
            let start = Instant::now();
            loop {
                if unsafe { GetForegroundWindow() } == window
                    && let Some(target) = Target::current()
                {
                    return Ok(Field { process, window, target });
                }
                if start.elapsed() > Duration::from_secs(3) {
                    process.kill()?;
                    return Err("the text field did not come to the front".into());
                }
                thread::sleep(Duration::from_millis(20));
            }
        }

        /// The text in the field, which is empty afterwards.
        fn take(&self) -> String {
            // The field is slower than the keys. It is done when nothing new comes.
            let mut last = usize::MAX;
            while last != self.length() {
                last = self.length();
                thread::sleep(Duration::from_millis(250));
            }
            let mut text = vec![0u16; 20_000];
            unsafe {
                let length = SendMessageW(
                    self.window,
                    WM_GETTEXT,
                    Some(WPARAM(text.len())),
                    Some(LPARAM(text.as_mut_ptr() as isize)),
                );
                let empty = LPARAM(w!("").as_ptr() as isize);
                SendMessageW(self.window, WM_SETTEXT, None, Some(empty));
                String::from_utf16_lossy(&text[..length.0 as usize])
            }
        }

        fn length(&self) -> usize {
            unsafe { SendMessageW(self.window, WM_GETTEXTLENGTH, None, None) }.0 as usize
        }

        fn gets(&self, text: &str, arrives: &str) -> Outcome {
            let start = Instant::now();
            typing::type_into(&self.target, text)?;
            let time = start.elapsed();
            let arrived = self.take();
            if arrived != arrives {
                let same = arrived.chars().zip(arrives.chars());
                let same = same.take_while(|(one, other)| one == other).count();
                let [arrived, wanted] =
                    [&arrived, arrives].map(|text| text.chars().skip(same).take(40).collect::<String>());
                return Err(format!("{arrived:?} came instead of {wanted:?} at {same}").into());
            }
            println!("{} characters in {time:.0?}: ok", text.chars().count());
            Ok(())
        }
    }

    impl Drop for Field {
        fn drop(&mut self) {
            let _ = self.process.kill();
            let _ = self.process.wait();
        }
    }

    pub fn run() -> Outcome {
        let program = std::env::current_exe()?;
        characters(&program)?;

        // A program with this name shows another computer and gets real keys.
        let folder = std::env::temp_dir().join(format!("copyard-typing-{}", std::process::id()));
        fs::create_dir_all(&folder)?;
        let remote = folder.join("mstsc.exe");
        fs::copy(&program, &remote)?;
        let result = keys(&remote);
        fs::remove_dir_all(folder)?;
        result?;
        println!("ok");
        Ok(())
    }

    fn characters(program: &Path) -> Outcome {
        let (other, field) = (Field::open(program, "500")?, Field::open(program, "60")?);
        field
            .gets("Çok güzel 😀\n1 + 1 = 2\t{^~@€}\r\nlast\n", "Çok güzel 😀\r\n1 + 1 = 2\t{^~@€}\r\nlast")?;
        let long = "All of these words have to be there. ".repeat(80);
        field.gets(&long, &long)?;

        for (reason, interrupt) in [
            ("you pressed Esc", &(|| tap(VK_ESCAPE)) as &(dyn Fn() + Sync)),
            ("another window came to the front", &|| {
                let _ = paste::press(&other.target, Key::Tab);
            }),
        ] {
            let typed = thread::scope(|scope| {
                scope.spawn(|| {
                    thread::sleep(Duration::from_millis(300));
                    interrupt();
                });
                typing::type_into(&field.target, &long)
            });
            let arrived = field.take();
            match typed {
                Err(platform::Error::Stopped(told)) if told == reason => {}
                other => return Err(format!("{other:?} instead of {reason:?}").into()),
            }
            if arrived.is_empty() || !long.starts_with(&arrived) || arrived == long {
                return Err(format!("{} characters arrived", arrived.len()).into());
            }
            println!("stopped after {} characters: ok", arrived.len());
        }
        Ok(())
    }

    fn keys(program: &Path) -> Outcome {
        let field = Field::open(program, "60")?;
        let text = "Secret-123 {[(^~`\"'@#)]} aA zZ\nline 2";
        let arrives = text.replace('\n', "\r\n");
        field.gets(text, &arrives)?;
        match typing::type_into(&field.target, "abc 語") {
            Err(platform::Error::NoKeyFor('語')) => {}
            other => return Err(format!("{other:?} for a character without a key").into()),
        }
        if !field.take().is_empty() {
            return Err("it began to type what it could not finish".into());
        }
        if is_caps_lock_on() {
            println!("Caps Lock is on already");
            return Ok(());
        }
        tap(VK_CAPITAL);
        let result = field.gets(text, &arrives);
        let stays_on = is_caps_lock_on();
        tap(VK_CAPITAL);
        if !stays_on {
            return Err("Caps Lock is not as it was".into());
        }
        result
    }

    /// A new thread knows how the key is now.
    fn is_caps_lock_on() -> bool {
        let state = thread::spawn(|| unsafe { GetKeyState(VK_CAPITAL.0.into()) });
        state.join().is_ok_and(|state| state & 1 != 0)
    }

    fn tap(key: VIRTUAL_KEY) {
        for flags in [Default::default(), KEYEVENTF_KEYUP] {
            let input = KEYBDINPUT { wVk: key, dwFlags: flags, ..Default::default() };
            let input = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: input } };
            unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
            thread::sleep(Duration::from_millis(30));
        }
    }
}
