//! Another program that uses the clipboard: this test program, started once more.
//!
//! It takes commands from its standard input, one per line, and answers each with `ok`. The
//! line `asked <format>` says that somebody wanted data it had only promised.

use std::{
    io::{BufRead, BufReader, Write},
    process::{Child, ChildStdin, Command, ExitCode, Stdio},
    sync::mpsc::{Receiver, RecvTimeoutError, channel},
    thread,
    time::Duration,
};

use windows::{
    Win32::{
        Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM},
        Graphics::Gdi::CreateBitmap,
        System::{
            DataExchange::{
                AddClipboardFormatListener, CloseClipboard, EmptyClipboard, OpenClipboard,
                RegisterClipboardFormatW, SetClipboardData,
            },
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
            Ole::{CF_BITMAP, CF_UNICODETEXT},
        },
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, HWND_MESSAGE, MSG, PM_REMOVE,
            PeekMessageW, RegisterClassW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLIPBOARDUPDATE, WM_RENDERFORMAT,
            WNDCLASSW, WS_POPUP, WS_VISIBLE,
        },
    },
    core::{HSTRING, w},
};

use crate::station;

pub const MODE: &str = "--foreign-program";

/// What the program delivers when it promised a text.
pub const PROMISED_TEXT: &str = "promised";

/// The other program as a test sees it. It ends when this is dropped.
pub struct Foreign {
    process: Child,
    commands: Option<ChildStdin>,
    answers: Receiver<String>,
}

impl Foreign {
    pub fn start() -> Foreign {
        let mut process = Command::new(std::env::current_exe().unwrap())
            .args([MODE, &station::expected_name()])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let commands = process.stdin.take();
        let output = BufReader::new(process.stdout.take().unwrap());
        let (sender, answers) = channel();
        thread::spawn(move || output.lines().map_while(Result::ok).all(|line| sender.send(line).is_ok()));
        Foreign { process, commands, answers }
    }

    /// Copies all the given formats at once. A format is a name, or the number of a built-in
    /// one.
    pub fn copy(&mut self, formats: &[(&str, &[u8])]) {
        self.run(&format!("copy {}", list(formats)));
    }

    pub fn copy_text(&mut self, text: &str) {
        self.copy(&[("13", &utf16(text))]);
    }

    /// Copies and opens the clipboard again at once, until the command `close`.
    pub fn copy_and_open(&mut self, formats: &[(&str, &[u8])]) {
        self.run(&format!("copy-and-open {}", list(formats)));
    }

    /// Which promised formats somebody asked for since the last command.
    pub fn asked(&mut self) -> Vec<String> {
        self.run("report")
    }

    pub fn run(&mut self, command: &str) -> Vec<String> {
        writeln!(self.commands.as_mut().unwrap(), "{command}").unwrap();
        let mut asked = Vec::new();
        loop {
            let answer = self.answers.recv_timeout(Duration::from_secs(10)).expect("an answer");
            match answer.strip_prefix("asked ") {
                Some(format) => asked.push(format.to_owned()),
                None => {
                    assert_eq!(answer, "ok");
                    return asked;
                }
            }
        }
    }
}

impl Drop for Foreign {
    fn drop(&mut self) {
        drop(self.commands.take());
        let _ = self.process.wait();
    }
}

pub fn utf16(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

fn list(formats: &[(&str, &[u8])]) -> String {
    let hex = |data: &[u8]| data.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    let formats: Vec<String> = formats.iter().map(|(name, data)| format!("{name}={}", hex(data))).collect();
    formats.join("|")
}

fn from_hex(text: &str) -> Vec<u8> {
    let digit = |byte: u8| (byte as char).to_digit(16).unwrap() as u8;
    let (pairs, _) = text.as_bytes().as_chunks();
    pairs.iter().map(|[high, low]| digit(*high) << 4 | digit(*low)).collect()
}

/// The other program itself.
pub fn main() -> ExitCode {
    station::assert_isolated();
    let window = create_window();
    let (sender, commands) = channel();
    thread::spawn(move || {
        std::io::stdin().lines().map_while(Result::ok).all(|line| sender.send(line).is_ok())
    });
    loop {
        let mut message = MSG::default();
        while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
            unsafe { DispatchMessageW(&message) };
        }
        match commands.recv_timeout(Duration::from_millis(1)) {
            Ok(command) => {
                obey(window, &command);
                println!("ok");
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return ExitCode::SUCCESS,
        }
    }
}

fn obey(window: HWND, command: &str) {
    let (name, rest) = command.split_once(' ').unwrap_or((command, ""));
    let put_all = || {
        for format in rest.split('|') {
            let (name, data) = format.split_once('=').unwrap();
            put(format_number(name), &from_hex(data));
        }
    };
    match name {
        "copy" => change(window, put_all),
        "copy-and-open" => {
            change(window, put_all);
            open(window);
        }
        "open" => open(window),
        "close" => unsafe { CloseClipboard() }.unwrap(),
        "burst" => {
            rest.split('|').for_each(|text| change(window, || put(CF_UNICODETEXT.0.into(), &utf16(text))))
        }
        "promise" => change(window, || rest.split('|').for_each(|name| promise(format_number(name)))),
        "bitmap" => change(window, put_red_and_blue_bitmap),
        "empty" => change(window, || {}),
        "manage" => manage(Duration::from_millis(rest.parse().unwrap())),
        "window" => show_window(rest),
        "report" => {}
        _ => panic!("unknown command {name}"),
    }
}

/// Acts as another clipboard manager from now on: opens the clipboard as soon as Windows
/// announces a change, and keeps it open for as long as reading all formats takes.
fn manage(reading: Duration) {
    let (ready, is_ready) = channel();
    thread::spawn(move || {
        let window = create_window();
        unsafe { AddClipboardFormatListener(window) }.unwrap();
        ready.send(()).unwrap();
        let mut message = MSG::default();
        while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
            if message.message == WM_CLIPBOARDUPDATE {
                open(window);
                thread::sleep(reading);
                unsafe { CloseClipboard() }.unwrap();
            }
        }
    });
    is_ready.recv().unwrap();
}

/// Opens a window on the desktop of the tests, which nobody sees.
fn show_window(title: &str) {
    let (extended, style) = (WINDOW_EX_STYLE(0), WS_POPUP | WS_VISIBLE);
    let (class, title) = (w!("Foreign"), HSTRING::from(title));
    unsafe { CreateWindowExW(extended, class, &title, style, 0, 0, 100, 100, None, None, None, None) }
        .unwrap();
}

fn format_number(name: &str) -> u32 {
    name.parse().unwrap_or_else(|_| unsafe { RegisterClipboardFormatW(&HSTRING::from(name)) })
}

fn open(window: HWND) {
    while unsafe { OpenClipboard(Some(window)) }.is_err() {
        thread::sleep(Duration::from_millis(1));
    }
}

fn change(window: HWND, put_formats: impl FnOnce()) {
    open(window);
    unsafe { EmptyClipboard() }.unwrap();
    put_formats();
    unsafe { CloseClipboard() }.unwrap();
}

fn put(format: u32, data: &[u8]) {
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, data.len()).unwrap();
        GlobalLock(memory).cast::<u8>().copy_from_nonoverlapping(data.as_ptr(), data.len());
        let _ = GlobalUnlock(memory);
        SetClipboardData(format, Some(HANDLE(memory.0))).unwrap();
    }
}

/// Offers a format without its data, which Windows asks for when somebody wants it.
fn promise(format: u32) {
    // The answer has no handle, which looks like an error here.
    let _ = unsafe { SetClipboardData(format, None) };
}

/// A bitmap handle. Windows makes the other image formats out of it.
fn put_red_and_blue_bitmap() {
    const PIXELS: [u8; 8] = [0, 0, 255, 0, 255, 0, 0, 0];
    unsafe {
        let bitmap = CreateBitmap(2, 1, 1, 32, Some(PIXELS.as_ptr().cast()));
        SetClipboardData(CF_BITMAP.0.into(), Some(HANDLE(bitmap.0))).unwrap();
    }
}

fn create_window() -> HWND {
    extern "system" fn handle(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if message != WM_RENDERFORMAT {
            return unsafe { DefWindowProcW(window, message, wparam, lparam) };
        }
        println!("asked {}", wparam.0);
        let is_text = wparam.0 == usize::from(CF_UNICODETEXT.0);
        put(wparam.0 as u32, &if is_text { utf16(PROMISED_TEXT) } else { vec![0; 8] });
        LRESULT(0)
    }
    let class = w!("Foreign");
    unsafe {
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(handle), lpszClassName: class, ..Default::default() });
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            None,
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )
        .unwrap()
    }
}
