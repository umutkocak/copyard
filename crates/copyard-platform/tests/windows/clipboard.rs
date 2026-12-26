//! What the watcher reports, and what `write` puts on the clipboard.

use std::{
    sync::mpsc::{Receiver, RecvTimeoutError, channel},
    thread,
    time::Duration,
};

use copyard_core::{Capture, Format, Payload, time};
use copyard_platform::{
    Error,
    clipboard::{self, Event, WatchOptions, Watcher},
};
use windows::{
    Win32::{
        Foundation::{HGLOBAL, HWND},
        System::{
            DataExchange::{
                CloseClipboard, EnumClipboardFormats, GetClipboardData, GetClipboardSequenceNumber,
                OpenClipboard, RegisterClipboardFormatW,
            },
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
        },
        UI::{
            Shell::{DragQueryFileW, HDROP},
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, GetWindowTextW, HWND_MESSAGE, SendMessageW, WINDOW_EX_STYLE,
                WINDOW_STYLE, WM_PASTE,
            },
        },
    },
    core::w,
};

use crate::foreign::{Foreign, PROMISED_TEXT, utf16};

pub const TESTS: &[(&str, fn())] = tests![
    text_comes_with_its_source,
    all_formats_come_in_the_order_of_the_source,
    the_page_of_the_browser_comes_along,
    copies_from_password_managers_in_the_browser_are_private,
    own_copies_are_not_reported,
    written_formats_are_what_other_programs_expect,
    marked_copies_are_private,
    copies_of_ignored_apps_are_private,
    nothing_is_read_during_a_pause,
    formats_that_are_off_are_not_requested,
    a_picture_of_text_is_not_requested,
    a_picture_does_not_replace_a_text_that_is_too_long,
    a_text_that_is_too_long_is_not_cut_off,
    an_image_with_its_address_is_kept,
    a_burst_becomes_one_capture,
    a_busy_clipboard_is_read_later,
    a_clipboard_that_is_busy_for_seconds_is_read_later,
    a_plain_text_keeps_what_its_source_asked_for,
    writing_to_a_busy_clipboard_fails,
    a_paste_works_next_to_another_clipboard_manager,
    a_png_is_kept_as_it_is,
    bitmaps_become_png,
    data_above_the_limits_is_left_out,
    zero_means_no_limit,
    empty_copies_are_not_reported,
    a_copy_outlives_its_source,
    nothing_is_reported_after_the_end,
];

/// Built-in formats, as `Foreign::copy` takes them.
const TEXT: &str = "13";
const DIB: &str = "8";
const FILES: &str = "15";

/// Longer than the watcher waits for a source to finish.
const SETTLED: Duration = Duration::from_millis(120);

/// Changes the clipboard. The caller checks that the real one stays as it is.
pub fn probe() {
    let before = unsafe { GetClipboardSequenceNumber() };
    clipboard::write(&[Payload::text("probe")]).unwrap();
    assert_ne!(unsafe { GetClipboardSequenceNumber() }, before);
}

/// A watcher, and another program that copies.
struct Setup {
    foreign: Foreign,
    watcher: Watcher,
    events: Receiver<Event>,
}

impl Setup {
    fn new(options: WatchOptions) -> Setup {
        let (sender, events) = channel();
        let on_event = move |event| {
            let _ = sender.send(event);
        };
        let watcher = Watcher::start(options, on_event).unwrap();
        Setup { foreign: Foreign::start(), watcher, events }
    }

    fn event(&self) -> Event {
        self.events.recv_timeout(Duration::from_secs(10)).expect("an event")
    }

    fn capture(&self) -> Capture {
        match self.event() {
            Event::Copied(capture) => *capture,
            Event::Private => panic!("this copy is not private"),
            Event::TooLarge => panic!("this copy is not too large"),
        }
    }

    /// Fails when anything before this was reported.
    fn expect_silence(&mut self) {
        thread::sleep(SETTLED);
        self.foreign.copy_text("next");
        assert_eq!(text(&self.capture()), "next");
    }
}

fn everything() -> WatchOptions {
    WatchOptions {
        paused: false,
        text: true,
        formatting: true,
        images: true,
        files: true,
        max_text: 1 << 20,
        max_pixels: 1 << 20,
        respect_private: true,
        ignored_apps: Vec::new(),
    }
}

fn own_key() -> String {
    std::env::current_exe().unwrap().to_str().unwrap().to_lowercase()
}

fn formats(capture: &Capture) -> Vec<Format> {
    capture.payloads.iter().map(|payload| payload.format.clone()).collect()
}

fn text(capture: &Capture) -> &str {
    capture.payload(&Format::Text).and_then(Payload::as_str).unwrap_or_default()
}

/// The pixels of the image in a capture, as red, green, blue and alpha.
fn pixels(capture: &Capture) -> Vec<[u8; 4]> {
    let png = capture.payload(&Format::Png).expect("an image");
    let image = image::load_from_memory(&png.data).unwrap().to_rgba8();
    image.pixels().map(|pixel| pixel.0).collect()
}

fn text_comes_with_its_source() {
    let mut setup = Setup::new(everything());
    let before = time::now();
    setup.foreign.copy_text("Çiğ köfte\r\nİki satır\r\n🦊");
    let capture = setup.capture();
    assert_eq!(formats(&capture), [Format::Text]);
    assert_eq!(text(&capture), "Çiğ köfte\nİki satır\n🦊");
    assert!((before..=time::now()).contains(&capture.at));
    assert_eq!(capture.source_url, None);
    let source = capture.source.expect("the program that copied");
    assert_eq!(source.key, own_key());
    // This program has no version information, so the name is made from that of its file.
    assert!(source.name.starts_with("Windows"), "{}", source.name);
}

fn all_formats_come_in_the_order_of_the_source() {
    let mut setup = Setup::new(everything());
    let rtf = br"{\rtf1 Merhaba}";
    let html = html_of_a_browser("<b>Merhaba</b> dünya", "https://example.com/a?b=c");
    setup.foreign.copy(&[
        ("Rich Text Format", rtf),
        ("HTML Format", &html),
        (TEXT, &utf16("Merhaba dünya")),
        (FILES, &file_list(&["C:\\Ünlü\\a b.txt", "D:\\ç.png"])),
    ]);
    let capture = setup.capture();
    assert_eq!(formats(&capture), [Format::Rtf, Format::Html, Format::Text, Format::Files]);
    assert_eq!(*capture.payloads[0].data, *rtf);
    assert_eq!(capture.payloads[1].as_str(), Some("<b>Merhaba</b> dünya"));
    assert_eq!(capture.payloads[2].as_str(), Some("Merhaba dünya"));
    assert_eq!(capture.payloads[3].as_str(), Some("C:\\Ünlü\\a b.txt\nD:\\ç.png"));
    assert_eq!(capture.source_url.as_deref(), Some("https://example.com/a?b=c"));
}

fn the_page_of_the_browser_comes_along() {
    let mut setup = Setup::new(everything());
    let page = ("Chromium internal source URL", b"https://example.com/page\0".as_slice());
    setup.foreign.copy(&[(TEXT, &utf16("without html")), page]);
    assert_eq!(setup.capture().source_url.as_deref(), Some("https://example.com/page"));

    // The page is what people see, not a frame in it.
    let html = html_of_a_browser("<b>framed</b>", "https://frame.example.com/inner");
    setup.foreign.copy(&[("HTML Format", &html), (TEXT, &utf16("framed")), page]);
    assert_eq!(setup.capture().source_url.as_deref(), Some("https://example.com/page"));

    // Something else than a page does not hide the frame.
    let blank = (page.0, b"about:blank\0".as_slice());
    setup.foreign.copy(&[("HTML Format", &html), (TEXT, &utf16("framed again")), blank]);
    assert_eq!(setup.capture().source_url.as_deref(), Some("https://frame.example.com/inner"));
}

fn copies_from_password_managers_in_the_browser_are_private() {
    let mut setup = Setup::new(everything());
    let bitwarden = b"chrome-extension://nngceckbapebfimnlniiiahkandclblb/popup.html\0";
    let copied = [(TEXT, &utf16("secret")[..]), ("Chromium internal source URL", bitwarden)];
    setup.foreign.copy(&copied);
    assert!(matches!(setup.event(), Event::Private));

    setup.watcher.set_options(WatchOptions { respect_private: false, ..everything() });
    setup.foreign.copy(&copied);
    assert_eq!(text(&setup.capture()), "secret");
}

fn own_copies_are_not_reported() {
    let mut setup = Setup::new(everything());
    clipboard::write(&[Payload::text("own")]).unwrap();
    setup.expect_silence();
}

fn written_formats_are_what_other_programs_expect() {
    let png = png_of(2, 1, &[[255, 0, 0, 255], [0, 0, 0, 0]]);
    clipboard::write(&[
        Payload::new(Format::Html, "<b>Iğdır</b>".as_bytes()),
        Payload::text("Iğdır\nÇorum"),
        Payload::new(Format::Rtf, br"{\rtf1 x}".as_slice()),
        Payload::new(Format::Png, png.clone()),
        Payload::new(Format::Files, "C:\\Ünlü\\a b.txt\nD:\\ç.png".as_bytes()),
        Payload::new(Format::Other("Copyard Test".to_owned()), b"other".as_slice()),
    ])
    .unwrap();

    let raw = Raw::open();
    let [html, rtf, png_format, other] =
        [w!("HTML Format"), w!("Rich Text Format"), w!("PNG"), w!("Copyard Test")]
            .map(|name| unsafe { RegisterClipboardFormatW(name) });
    let offered = raw.formats();
    assert!(offered.starts_with(&[html, 13, rtf, png_format, 17, 15, other]), "{offered:?}");
    assert!(raw.data(13).starts_with(&utf16("Iğdır\r\nÇorum")));
    assert!(raw.data(rtf).starts_with(br"{\rtf1 x}"));
    assert!(raw.data(png_format).starts_with(&png));
    assert!(raw.data(other).starts_with(b"other"));
    assert_eq!(raw.files(), ["C:\\Ünlü\\a b.txt", "D:\\ç.png"]);

    let html = String::from_utf8(raw.data(html)).unwrap();
    let offset = |name: &str| -> usize {
        html.lines().find_map(|line| line.strip_prefix(name)).unwrap().trim().parse().unwrap()
    };
    assert_eq!(&html[offset("StartFragment:")..offset("EndFragment:")], "<b>Iğdır</b>");

    // Red, and a clear pixel that is white for programs without transparency.
    const PIXELS: [u8; 8] = [0, 0, 255, 255, 255, 255, 255, 0];
    let bitmap = raw.data(17);
    assert_eq!(bitmap[..12], [124, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0]);
    assert_eq!(bitmap[124..132], PIXELS);
    // Windows makes this one for programs that know nothing newer. Three masks follow its
    // header.
    let old_bitmap = raw.data(8);
    assert_eq!(old_bitmap[..12], [40, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0]);
    assert_eq!(old_bitmap[52..60], PIXELS);
}

fn marked_copies_are_private() {
    let mut setup = Setup::new(everything());
    let secret = utf16("secret");
    let marks: [(&str, &[u8]); 3] = [
        ("ExcludeClipboardContentFromMonitorProcessing", &[0]),
        ("Clipboard Viewer Ignore", &[0]),
        ("CanIncludeInClipboardHistory", &[0; 4]),
    ];
    for mark in marks {
        setup.foreign.copy(&[(TEXT, &secret), mark]);
        assert!(matches!(setup.event(), Event::Private), "{}", mark.0);
    }
    setup.foreign.copy(&[(TEXT, &secret), ("CanIncludeInClipboardHistory", &[1, 0, 0, 0])]);
    assert_eq!(text(&setup.capture()), "secret");

    setup.watcher.set_options(WatchOptions { respect_private: false, ..everything() });
    setup.foreign.copy(&[(TEXT, &secret), marks[0]]);
    assert_eq!(text(&setup.capture()), "secret");
}

fn copies_of_ignored_apps_are_private() {
    let mut setup = Setup::new(WatchOptions { ignored_apps: vec![own_key()], ..everything() });
    setup.foreign.copy_text("ignored");
    assert!(matches!(setup.event(), Event::Private));
}

fn nothing_is_read_during_a_pause() {
    let mut setup = Setup::new(WatchOptions { paused: true, ..everything() });
    setup.foreign.copy_text("during the pause");
    assert!(matches!(setup.event(), Event::Private));
    thread::sleep(SETTLED);
    setup.watcher.set_options(everything());
    setup.expect_silence();
}

fn formats_that_are_off_are_not_requested() {
    let text_only = WatchOptions { formatting: false, images: false, files: false, ..everything() };
    let mut setup = Setup::new(text_only);
    setup.foreign.run("promise Rich Text Format|HTML Format|13|PNG|17|15");
    assert_eq!(text(&setup.capture()), PROMISED_TEXT);
    assert_eq!(setup.foreign.asked(), [TEXT]);
}

/// Spreadsheets offer a picture of the copied cells, which is slow to make.
fn a_picture_of_text_is_not_requested() {
    let mut setup = Setup::new(everything());
    setup.foreign.run("promise 13|17|8");
    assert_eq!(formats(&setup.capture()), [Format::Text]);
    assert_eq!(setup.foreign.asked(), [TEXT]);
}

/// The same spreadsheet with more cells than fit.
fn a_picture_does_not_replace_a_text_that_is_too_long() {
    let mut setup = Setup::new(WatchOptions { max_text: 10, ..everything() });
    let cells = utf16("1\t2\t3\t4\t5\t6");
    setup.foreign.copy(&[(TEXT, &cells), (DIB, &four_pixels())]);
    assert!(matches!(setup.event(), Event::TooLarge));
}

/// Half a table looks like the whole one until somebody pastes it.
fn a_text_that_is_too_long_is_not_cut_off() {
    let mut setup = Setup::new(WatchOptions { max_text: 10, ..everything() });
    setup.foreign.copy_text("1\t2\r\n3\t4\r\n5\t6\r\n7\t8");
    assert!(matches!(setup.event(), Event::TooLarge));
}

/// Browsers copy an image together with its address.
fn an_image_with_its_address_is_kept() {
    let mut setup = Setup::new(everything());
    setup.foreign.copy(&[(TEXT, &utf16("https://example.com/a.png")), (DIB, &four_pixels())]);
    assert_eq!(formats(&setup.capture()), [Format::Text, Format::Png]);
}

fn a_burst_becomes_one_capture() {
    let mut setup = Setup::new(everything());
    setup.foreign.run("burst one|two|three|four");
    assert_eq!(text(&setup.capture()), "four");
    setup.expect_silence();
}

fn a_busy_clipboard_is_read_later() {
    let mut setup = Setup::new(everything());
    setup.foreign.copy_and_open(&[(TEXT, &utf16("patience"))]);
    thread::sleep(Duration::from_millis(300));
    setup.foreign.run("close");
    assert_eq!(text(&setup.capture()), "patience");
}

/// Another clipboard manager can take seconds to read a large table.
fn a_clipboard_that_is_busy_for_seconds_is_read_later() {
    let mut setup = Setup::new(everything());
    setup.foreign.copy_and_open(&[(TEXT, &utf16("patience"))]);
    thread::sleep(Duration::from_millis(2000));
    setup.foreign.run("close");
    assert_eq!(text(&setup.capture()), "patience");
}

fn a_plain_text_keeps_what_its_source_asked_for() {
    let mut foreign = Foreign::start();
    let html = html_of_a_browser("<b>one</b><br>two", "https://example.com");
    let marks: [(&str, &[u8]); 2] =
        [("Clipboard Viewer Ignore", &[0]), ("CanIncludeInClipboardHistory", &[0; 4])];
    foreign.copy(&[(TEXT, &utf16("one\r\ntwo")), ("HTML Format", &html), marks[0], marks[1]]);
    let plain = clipboard::plain_text().unwrap().expect("a text");
    assert_eq!(plain[0].as_str(), Some("one\ntwo"));
    clipboard::write(&plain).unwrap();

    let raw = Raw::open();
    let [html, ignore, include, exclude] = [
        w!("HTML Format"),
        w!("Clipboard Viewer Ignore"),
        w!("CanIncludeInClipboardHistory"),
        w!("ExcludeClipboardContentFromMonitorProcessing"),
    ]
    .map(|name| unsafe { RegisterClipboardFormatW(name) });
    let offered = raw.formats();
    assert!(offered.starts_with(&[13, ignore, include]), "{offered:?}");
    assert!(!offered.contains(&html) && !offered.contains(&exclude));
    assert!(raw.data(include).starts_with(&[0; 4]));
    drop(raw);

    foreign.copy(&[(FILES, &file_list(&["C:\\a.txt"]))]);
    assert!(clipboard::plain_text().unwrap().is_none());
}

fn writing_to_a_busy_clipboard_fails() {
    let mut foreign = Foreign::start();
    foreign.run("open");
    let result = clipboard::write(&[Payload::text("too early")]);
    assert!(matches!(result, Err(Error::ClipboardBusy)), "{result:?}");
    foreign.run("close");
    clipboard::write(&[Payload::text("now")]).unwrap();
}

/// The other manager reads what Copyard writes at the moment when the app in front is told to
/// paste. An ordinary text field asks for the clipboard only once.
fn a_paste_works_next_to_another_clipboard_manager() {
    let mut manager = Foreign::start();
    manager.run("manage 20");
    for clip in ["one", "two", "three", "four", "five"] {
        clipboard::write(&[Payload::text(clip)]).unwrap();
        clipboard::wait_for_readers();
        assert_eq!(Field::new().paste(), clip);
    }
}

fn a_png_is_kept_as_it_is() {
    let mut setup = Setup::new(everything());
    let png = png_of(1, 1, &[[1, 2, 3, 77]]);
    setup.foreign.copy(&[(DIB, &four_pixels()), ("PNG", &png)]);
    let capture = setup.capture();
    assert_eq!(formats(&capture), [Format::Png]);
    assert_eq!(*capture.payloads[0].data, *png);
}

fn bitmaps_become_png() {
    let mut setup = Setup::new(everything());
    setup.foreign.copy(&[(DIB, &four_pixels())]);
    let expected = [[10, 20, 30, 255], [40, 50, 60, 255], [70, 80, 90, 255], [100, 110, 120, 255]];
    assert_eq!(pixels(&setup.capture()), expected);

    setup.foreign.run("bitmap");
    assert_eq!(pixels(&setup.capture()), [[255, 0, 0, 255], [0, 0, 255, 255]]);
}

fn data_above_the_limits_is_left_out() {
    let mut setup = Setup::new(WatchOptions { max_text: 10, max_pixels: 15, ..everything() });
    let copies: [&[(&str, &[u8])]; 3] = [
        &[(TEXT, &utf16("12345678901"))],
        &[(FILES, &file_list(&["C:\\a.txt", "C:\\b.txt"]))],
        &[(DIB, &four_pixels()), ("PNG", &png_of(2, 2, &[[9; 4]; 4]))],
    ];
    for copy in copies {
        setup.foreign.copy(copy);
        assert!(matches!(setup.event(), Event::TooLarge), "{}", copy[0].0);
    }
    // The part that fits is worth more than a message.
    let html = html_of_a_browser("<b>short</b>", "https://example.com");
    setup.foreign.copy(&[(TEXT, &utf16("short")), ("HTML Format", &html)]);
    assert_eq!(formats(&setup.capture()), [Format::Text]);
    setup.expect_silence();
}

fn zero_means_no_limit() {
    let unlimited = WatchOptions { max_text: 0, max_pixels: 0, ..everything() };
    let mut setup = Setup::new(unlimited.clone());
    setup.foreign.copy_text("as long as you like");
    assert_eq!(text(&setup.capture()), "as long as you like");
    setup.watcher.set_options(unlimited);
    setup.foreign.copy(&[(DIB, &four_pixels())]);
    assert_eq!(pixels(&setup.capture()).len(), 4);
}

fn empty_copies_are_not_reported() {
    let mut setup = Setup::new(everything());
    setup.foreign.copy_text("");
    setup.expect_silence();
    setup.foreign.run("empty");
    setup.expect_silence();
}

/// Command line tools copy and are gone before the watcher looks.
fn a_copy_outlives_its_source() {
    let setup = Setup::new(everything());
    let mut tool = Foreign::start();
    tool.copy_text("bye");
    drop(tool);
    assert_eq!(text(&setup.capture()), "bye");
}

fn nothing_is_reported_after_the_end() {
    let Setup { mut foreign, watcher, events } = Setup::new(everything());
    drop(watcher);
    foreign.copy_text("too late");
    let event = events.recv_timeout(Duration::from_secs(10));
    assert!(matches!(event, Err(RecvTimeoutError::Disconnected)));
}

fn html_of_a_browser(fragment: &str, page: &str) -> Vec<u8> {
    let head = |start: usize, end: usize| {
        format!(
            "Version:0.9\r\nStartHTML:{start:010}\r\nEndHTML:{end:010}\r\n\
             StartFragment:{start:010}\r\nEndFragment:{end:010}\r\nSourceURL:{page}\r\n"
        )
    };
    let start = head(0, 0).len();
    (head(start, start + fragment.len()) + fragment).into_bytes()
}

/// What Explorer copies, a `DROPFILES`.
fn file_list(paths: &[&str]) -> Vec<u8> {
    let mut data = vec![0; 20];
    data[0] = 20;
    data[16] = 1;
    paths.iter().for_each(|path| data.extend(utf16(path)));
    data.extend([0, 0]);
    data
}

fn png_of(width: u32, height: u32, pixels: &[[u8; 4]]) -> Vec<u8> {
    let image = image::RgbaImage::from_raw(width, height, pixels.concat()).unwrap();
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).unwrap();
    png.into_inner()
}

/// A bitmap of two by two pixels with 24 bits each, the top row first. A row takes a
/// multiple of four bytes.
fn four_pixels() -> Vec<u8> {
    let header: [i32; 10] = [40, 2, -2, 24 << 16 | 1, 0, 0, 0, 0, 0, 0];
    let rows = [30, 20, 10, 60, 50, 40, 0, 0, 90, 80, 70, 120, 110, 100, 0, 0];
    header.into_iter().flat_map(i32::to_le_bytes).chain(rows).collect()
}

/// The text field of Windows, as dialogs and many programs use it.
struct Field(HWND);

impl Field {
    fn new() -> Field {
        let field = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("EDIT"),
                None,
                WINDOW_STYLE::default(),
                0,
                0,
                200,
                20,
                Some(HWND_MESSAGE),
                None,
                None,
                None,
            )
        };
        Field(field.unwrap())
    }

    /// Pastes like Ctrl+V does, and returns what arrived.
    fn paste(&self) -> String {
        let mut text = [0; 256];
        let length = unsafe {
            SendMessageW(self.0, WM_PASTE, None, None);
            GetWindowTextW(self.0, &mut text)
        };
        String::from_utf16(&text[..length as usize]).unwrap()
    }
}

impl Drop for Field {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.0) };
    }
}

/// The clipboard as every other program sees it.
struct Raw;

impl Raw {
    fn open() -> Raw {
        while unsafe { OpenClipboard(None) }.is_err() {
            thread::sleep(Duration::from_millis(1));
        }
        Raw
    }

    fn formats(&self) -> Vec<u32> {
        let next = |format: &u32| Some(unsafe { EnumClipboardFormats(*format) }).filter(|next| *next != 0);
        std::iter::successors(next(&0), next).collect()
    }

    fn data(&self, format: u32) -> Vec<u8> {
        unsafe {
            let memory = HGLOBAL(GetClipboardData(format).unwrap().0);
            let start = GlobalLock(memory).cast::<u8>();
            let data = std::slice::from_raw_parts(start, GlobalSize(memory)).to_vec();
            let _ = GlobalUnlock(memory);
            data
        }
    }

    fn files(&self) -> Vec<String> {
        let list = HDROP(unsafe { GetClipboardData(15) }.unwrap().0);
        let count = unsafe { DragQueryFileW(list, u32::MAX, None) };
        let path = |index| {
            let mut path = [0; 260];
            let length = unsafe { DragQueryFileW(list, index, Some(&mut path)) };
            String::from_utf16(&path[..length as usize]).unwrap()
        };
        (0..count).map(path).collect()
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}
