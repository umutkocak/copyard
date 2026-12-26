//! Tests that need a real Mac. The menu bar and the shortcuts belong to the main thread, and
//! the tests share one clipboard, so they have a `main` of their own that runs them one after
//! the other. That clipboard is not the one of the person at this Mac.

#[cfg(target_os = "macos")]
fn main() -> std::process::ExitCode {
    macos::main()
}

#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
mod macos {
    mod window;

    use std::{
        env,
        io::Cursor,
        panic,
        process::{self, Command, ExitCode},
        sync::mpsc,
        thread,
        time::Duration,
    };

    use copyard_core::{Capture, Format, Payload, SourceApp};
    use copyard_platform::{
        clipboard::{self, Event, WatchOptions, Watcher},
        foreground,
        hotkey::{HotkeyError, Hotkeys, Shortcut},
        memory, ocr, paste,
        tray::{Tray, TrayState},
    };
    use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
    use objc2::{MainThreadMarker, msg_send, rc::Retained, runtime::ProtocolObject};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBitmapImageRep, NSPasteboard, NSPasteboardItem,
        NSPasteboardWriting,
    };
    use objc2_foundation::{NSArray, NSData, NSString};

    const TEXT: &str = "public.utf8-plain-text";
    const HTML: &str = "public.html";
    const RTF: &str = "public.rtf";
    const PNG: &str = "public.png";
    const TIFF: &str = "public.tiff";
    const FILE: &str = "public.file-url";

    const ALL: WatchOptions = WatchOptions {
        paused: false,
        text: true,
        formatting: true,
        images: true,
        files: true,
        max_text: 1 << 20,
        max_pixels: 1 << 20,
        respect_private: true,
        ignored_apps: Vec::new(),
    };
    /// How long to wait for something that has to happen.
    const PATIENCE: Duration = Duration::from_secs(10);
    /// How long to wait for something that must not happen: two looks of the watcher.
    const QUIET: Duration = Duration::from_millis(700);
    /// How long all tests may take. The system may ask for a permission, and on a build server
    /// nobody answers.
    const LIMIT: Duration = Duration::from_secs(180);

    const TESTS: [(&str, fn()); 24] = [
        ("reads_text_with_its_formatting", reads_text_with_its_formatting),
        ("writes_text_with_its_formatting", writes_text_with_its_formatting),
        ("reads_pictures_as_png", reads_pictures_as_png),
        ("writes_pictures", writes_pictures),
        ("reads_files", reads_files),
        ("writes_files", writes_files),
        ("a_plain_text_keeps_what_its_source_asked_for", a_plain_text_keeps_what_its_source_asked_for),
        ("a_private_copy_is_not_reported", a_private_copy_is_not_reported),
        ("own_clips_are_not_reported", own_clips_are_not_reported),
        ("a_pause_ends_with_the_next_options", a_pause_ends_with_the_next_options),
        ("names_the_app_a_copy_comes_from", names_the_app_a_copy_comes_from),
        ("finds_the_icon_of_an_app", finds_the_icon_of_an_app),
        ("registers_shortcuts_once", registers_shortcuts_once),
        ("shows_the_menu_bar_icon", shows_the_menu_bar_icon),
        ("knows_the_screen_with_the_pointer", window::knows_the_screen_with_the_pointer),
        ("places_a_hidden_window", window::places_a_hidden_window),
        ("a_hidden_window_hears_of_another_scale", window::a_hidden_window_hears_of_another_scale),
        ("draws_a_hidden_window", window::draws_a_hidden_window),
        ("only_passive_panels_refuse_the_keyboard", window::only_passive_panels_refuse_the_keyboard),
        ("a_window_hears_that_the_button_came_up", window::a_window_hears_that_the_button_came_up),
        ("lays_glass_below_the_window", window::lays_glass_below_the_window),
        ("a_window_that_is_gone_does_no_harm", window::a_window_that_is_gone_does_no_harm),
        ("counts_and_trims_memory", counts_and_trims_memory),
        ("answers_every_other_question", answers_every_other_question),
    ];

    /// Stands before each item in the arguments of the program that copies.
    const ITEM: &str = "--item";
    /// Tells Copyard which clipboard to use.
    const BOARD: &str = "COPYARD_PASTEBOARD";

    pub fn main() -> ExitCode {
        let arguments: Vec<String> = env::args().skip(1).collect();
        if arguments.first().is_some_and(|first| first == ITEM) {
            be_the_other_program(&arguments);
            return ExitCode::SUCCESS;
        }
        // SAFETY: No other thread runs yet.
        unsafe { env::set_var(BOARD, format!("copyard-tests-{}", process::id())) };
        // The menu bar needs one, and Copyard has it before it does anything else.
        let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        thread::spawn(|| {
            thread::sleep(LIMIT);
            println!("\ntest result: FAILED, the last test does not come to an end");
            process::exit(1);
        });

        let mut failures = 0;
        for (name, test) in TESTS {
            println!("test {name} ...");
            let is_ok = panic::catch_unwind(test).is_ok();
            println!("test {name} ... {}", if is_ok { "ok" } else { "FAILED" });
            failures += u32::from(!is_ok);
        }
        // SAFETY: The method takes nothing and returns nothing. The clipboard is gone after it.
        let _: () = unsafe { msg_send![&*board(), releaseGlobally] };
        println!("\ntest result: {} passed; {failures} failed", TESTS.len() as u32 - failures);
        if failures == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
    }

    /// A watcher and what it reports.
    struct Watched {
        watcher: Watcher,
        events: mpsc::Receiver<Event>,
    }

    impl Watched {
        fn start(options: WatchOptions) -> Watched {
            let (sender, events) = mpsc::channel();
            let watcher = Watcher::start(options, move |event| {
                let _ = sender.send(event);
            });
            Watched { watcher: watcher.unwrap(), events }
        }

        fn next(&self) -> Event {
            self.events.recv_timeout(PATIENCE).expect("nothing was reported")
        }

        fn copied(&self) -> Capture {
            match self.next() {
                Event::Copied(capture) => *capture,
                Event::Private => panic!("the copy was taken for a private one"),
                Event::TooLarge => panic!("the copy was taken for a large one"),
            }
        }

        fn assert_silent(&self) {
            assert!(self.events.recv_timeout(QUIET).is_err(), "something was reported");
        }
    }

    /// Copies in another program: a list of types with their content for each item. The
    /// clipboard object of this one belongs to the watcher.
    fn copy(items: &[&[(&str, &[u8])]]) {
        let mut program = Command::new(env::current_exe().unwrap());
        for types in items {
            program.arg(ITEM);
            for (kind, content) in *types {
                let digits = content.iter().map(|byte| format!("{byte:02x}"));
                program.arg(kind).arg(digits.collect::<String>());
            }
        }
        assert!(program.status().unwrap().success());
    }

    fn be_the_other_program(arguments: &[String]) {
        let items = arguments.split(|word| word == ITEM).skip(1).map(|types| {
            let types = types.as_chunks().0.iter();
            item(types.map(|[kind, digits]| (kind.as_str(), bytes(digits))))
        });
        put(&items.collect::<Vec<_>>());
    }

    fn bytes(digits: &str) -> Vec<u8> {
        let byte = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).unwrap();
        (0..digits.len()).step_by(2).map(byte).collect()
    }

    fn item<'a>(types: impl IntoIterator<Item = (&'a str, Vec<u8>)>) -> Retained<NSPasteboardItem> {
        let item = NSPasteboardItem::new();
        for (kind, content) in types {
            let content = NSData::with_bytes(&content);
            assert!(item.setData_forType(&content, &NSString::from_str(kind)), "{kind}");
        }
        item
    }

    /// The clipboard of these tests, which the other program knows from this one.
    fn board() -> Retained<NSPasteboard> {
        NSPasteboard::pasteboardWithName(&NSString::from_str(&env::var(BOARD).unwrap()))
    }

    fn put(items: &[Retained<NSPasteboardItem>]) {
        let items: Vec<&ProtocolObject<dyn NSPasteboardWriting>> =
            items.iter().map(|item| ProtocolObject::from_ref(&**item)).collect();
        let board = board();
        board.clearContents();
        assert!(board.writeObjects(&NSArray::from_slice(&items)));
    }

    /// What another program finds on the clipboard.
    fn read(kind: &str) -> Option<Vec<u8>> {
        let content = board().dataForType(&NSString::from_str(kind))?;
        Some(content.to_vec())
    }

    fn read_text(kind: &str) -> String {
        String::from_utf8(read(kind).unwrap_or_else(|| panic!("no {kind} on the clipboard"))).unwrap()
    }

    fn picture() -> Vec<u8> {
        let picture =
            RgbaImage::from_fn(4, 2, |x, _| if x < 2 { Rgba([255, 0, 0, 255]) } else { Rgba([0; 4]) });
        let mut png = Cursor::new(Vec::new());
        DynamicImage::from(picture).write_to(&mut png, ImageFormat::Png).unwrap();
        png.into_inner()
    }

    fn formats(capture: &Capture) -> Vec<&str> {
        capture.payloads.iter().map(|payload| payload.format.as_str()).collect()
    }

    fn shortcut(text: &str) -> Option<Shortcut> {
        Some(text.parse().unwrap())
    }

    fn reads_text_with_its_formatting() {
        let watched = Watched::start(ALL);
        copy(&[&[
            (HTML, "<meta charset='utf-8'><b>dış</b> kapı".as_bytes()),
            (TEXT, "dış kapı\r\n🙂".as_bytes()),
            ("org.chromium.source-url", b"https://example.com/a"),
        ]]);
        let capture = watched.copied();
        assert_eq!(formats(&capture), ["text/html", "text/plain"]);
        assert_eq!(capture.payloads[0].as_str(), Some("<b>dış</b> kapı"));
        assert_eq!(capture.payloads[1].as_str(), Some("dış kapı\n🙂"));
        assert_eq!(capture.source_url.as_deref(), Some("https://example.com/a"));
    }

    fn writes_text_with_its_formatting() {
        let clip = [
            Payload::text("dış kapı"),
            Payload::new(Format::Html, "<b>dış</b> kapı".as_bytes()),
            Payload::new(Format::Rtf, *b"{\\rtf1 x}"),
        ];
        clipboard::write(&clip).unwrap();
        assert_eq!(read_text(TEXT), "dış kapı");
        assert!(read_text(HTML).ends_with("<b>dış</b> kapı"));
        assert_eq!(read_text(RTF), "{\\rtf1 x}");
        assert_eq!(read(PNG), None);
    }

    fn reads_pictures_as_png() {
        let bitmap = NSBitmapImageRep::imageRepWithData(&NSData::with_bytes(&picture())).unwrap();
        let tiff = bitmap.TIFFRepresentation().unwrap().to_vec();
        for (kind, content) in [(PNG, picture()), (TIFF, tiff)] {
            let watched = Watched::start(ALL);
            copy(&[&[(kind, &content)]]);
            let capture = watched.copied();
            assert_eq!(formats(&capture), ["image/png"], "{kind}");
            let png = &capture.payloads[0].data;
            let picture = image::load_from_memory_with_format(png, ImageFormat::Png).unwrap().into_rgba8();
            assert_eq!(picture.dimensions(), (4, 2), "{kind}");
            assert_eq!([picture.get_pixel(0, 0)[3], picture.get_pixel(3, 1)[3]], [255, 0], "{kind}");
        }
    }

    fn writes_pictures() {
        clipboard::write(&[Payload::new(Format::Png, picture())]).unwrap();
        assert_eq!(read(PNG), Some(picture()));
        assert_eq!(read(TEXT), None);
    }

    fn reads_files() {
        let watched = Watched::start(ALL);
        copy(&[
            &[(FILE, b"file:///tmp/kap%C4%B1%201.txt"), (TEXT, "kapı 1.txt".as_bytes())],
            &[(FILE, b"file:///tmp/b"), (TEXT, b"b")],
        ]);
        let files = Payload::new(Format::Files, "/tmp/kapı 1.txt\n/tmp/b".as_bytes());
        assert_eq!(watched.copied().payloads, [files]);

        watched.watcher.set_options(WatchOptions { files: false, ..ALL });
        copy(&[&[(FILE, b"file:///tmp/b"), (TEXT, b"b")]]);
        watched.assert_silent();
    }

    fn writes_files() {
        clipboard::write(&[Payload::new(Format::Files, "/tmp/kapı 1.txt\n/tmp/b".as_bytes())]).unwrap();
        let items = board().pasteboardItems().unwrap();
        let read = |kind: &str| -> Vec<String> {
            let kind = NSString::from_str(kind);
            items.iter().map(|item| item.stringForType(&kind).unwrap().to_string()).collect()
        };
        assert_eq!(read(FILE), ["file:///tmp/kap%C4%B1%201.txt", "file:///tmp/b"]);
        assert_eq!(read(TEXT), ["/tmp/kapı 1.txt", "/tmp/b"]);
    }

    fn a_plain_text_keeps_what_its_source_asked_for() {
        const CONCEALED: &str = "org.nspasteboard.ConcealedType";
        copy(&[&[(HTML, b"<b>one</b><br>two"), (TEXT, b"one\r\ntwo"), (CONCEALED, b"")]]);
        let plain = clipboard::plain_text().unwrap().expect("a text");
        assert_eq!(plain[0].as_str(), Some("one\ntwo"));
        clipboard::write(&plain).unwrap();
        assert_eq!(read_text(TEXT), "one\ntwo");
        let types = board().types().unwrap();
        let has = |kind: &str| types.iter().any(|name| name.to_string() == kind);
        assert!(has(CONCEALED) && !has(HTML));

        copy(&[&[(FILE, b"file:///tmp/b"), (TEXT, b"b")]]);
        assert!(clipboard::plain_text().unwrap().is_none());
    }

    fn a_private_copy_is_not_reported() {
        let watched = Watched::start(ALL);
        for mark in ["org.nspasteboard.ConcealedType", "org.nspasteboard.TransientType"] {
            copy(&[&[(TEXT, b"password"), (mark, b"")]]);
            assert!(matches!(watched.next(), Event::Private), "{mark}");
            watched.assert_silent();
        }
    }

    fn own_clips_are_not_reported() {
        let watched = Watched::start(ALL);
        clipboard::write(&[Payload::text("own")]).unwrap();
        watched.assert_silent();
        copy(&[&[(TEXT, b"other")]]);
        assert_eq!(watched.copied().payloads, [Payload::text("other")]);
    }

    fn a_pause_ends_with_the_next_options() {
        let watched = Watched::start(WatchOptions { paused: true, ..ALL });
        copy(&[&[(TEXT, b"paused")]]);
        assert!(matches!(watched.next(), Event::Private));
        watched.watcher.set_options(ALL);
        copy(&[&[(TEXT, b"again")]]);
        assert_eq!(watched.copied().payloads, [Payload::text("again")]);
    }

    fn names_the_app_a_copy_comes_from() {
        let watched = Watched::start(ALL);
        let finder = "com.apple.finder";
        copy(&[&[(TEXT, b"a"), ("org.nspasteboard.source", finder.as_bytes())]]);
        assert_eq!(watched.copied().source.map(|app| app.key).as_deref(), Some(finder));

        watched.watcher.set_options(WatchOptions { ignored_apps: vec![finder.to_owned()], ..ALL });
        copy(&[&[(TEXT, b"b"), ("org.nspasteboard.source", finder.as_bytes())]]);
        assert!(matches!(watched.next(), Event::Private));

        copy(&[&[(TEXT, b"c"), ("com.apple.is-remote-clipboard", b"")]]);
        assert_eq!(watched.copied().source, None);
    }

    fn finds_the_icon_of_an_app() {
        let app = |key: &str| SourceApp { key: key.to_owned(), name: String::new() };
        let icon = foreground::app_icon(&app("com.apple.finder")).unwrap();
        let icon = image::load_from_memory_with_format(&icon, ImageFormat::Png).unwrap();
        assert_eq!((icon.width(), icon.height()), (64, 64));
        assert_eq!(foreground::app_icon(&app("com.example.not-installed")), None);
    }

    fn registers_shortcuts_once() {
        let hotkeys = Hotkeys::new(|_| {}).unwrap();
        hotkeys.set(1, shortcut("ctrl+alt+shift+f7")).unwrap();
        assert_eq!(hotkeys.set(2, shortcut("ctrl+alt+shift+f7")), Err(HotkeyError::Taken));
        hotkeys.set(1, None).unwrap();
        hotkeys.set(2, shortcut("ctrl+alt+shift+f7")).unwrap();
        hotkeys.set(3, shortcut("cmd+shift+v")).unwrap();
        hotkeys.set(3, shortcut("ctrl+alt+9")).unwrap();
        assert!(matches!(hotkeys.set(4, shortcut("f24")), Err(HotkeyError::Unsupported(_))));
    }

    fn shows_the_menu_bar_icon() {
        let state = TrayState { shortcut: "⇧⌘V".to_owned(), ..TrayState::default() };
        let tray = Tray::new(state.clone(), |_| {}).unwrap();
        tray.update(TrayState { paused: true, stack: Some(2), ..state });
    }

    fn counts_and_trims_memory() {
        let usage = memory::usage();
        assert!(usage.private_resident > 1 << 20, "{usage:?}");
        assert!(usage.private_total >= usage.private_resident, "{usage:?}");
        memory::trim();
    }

    /// Without a user there is no right answer to these. They must not crash.
    fn answers_every_other_question() {
        clipboard::is_allowed();
        paste::is_allowed();
        foreground::is_full_screen();
        let app = foreground::Target::current().and_then(|target| target.app());
        println!("  in front: {app:?}");
        // Virtual machines do not always have what the recogniser runs on.
        match ocr::recognize(&picture()) {
            Ok(text) => assert_eq!(text, ""),
            Err(error) => println!("  no text recognition here: {error}"),
        }
    }
}
