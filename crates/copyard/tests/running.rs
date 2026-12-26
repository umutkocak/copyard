//! Commands that a running Copyard has to do. This test plays that Copyard, so the real
//! clipboard is not touched.

mod shared;

use std::{fs, sync::mpsc, thread};

use copyard_core::{ClipId, message::Message, settings::Settings};
use copyard_platform::instance::Instance;
use shared::Folder;

/// The only test in this file, because it changes the environment of the process.
#[test]
fn commands_reach_the_running_copyard() {
    let folder = Folder::filled();
    unsafe { std::env::set_var("COPYARD_DATA_DIR", folder.path()) };
    let (sender, messages) = mpsc::channel();
    let _instance = Instance::acquire("", move |message| sender.send(message).unwrap()).unwrap();

    assert_eq!(folder.run(&["copy", "3"], b""), (0, Vec::new(), String::new()));
    assert_eq!(messages.recv().unwrap(), "copy 3");
    assert_eq!(folder.run(&["copy", "99"], b"").0, 1);

    let notes = folder.path().join("notes");
    fs::create_dir(&notes).unwrap();
    fs::write(notes.join("one.txt"), "a note from elsewhere").unwrap();
    assert_eq!(folder.text(&["import", notes.to_str().unwrap()]), "1 clip came in from notes.\n");
    assert_eq!(messages.recv().unwrap(), "changed");

    let mut store = folder.store();
    let app = thread::spawn(move || {
        let message = messages.recv().unwrap();
        let Some(Message::Add(clip)) = Message::parse(&message) else { panic!("{message}") };
        store.save(&clip, &Settings::default()).unwrap();
        (clip, messages.try_recv().is_err())
    });
    let long = "ğ ".repeat(200_000);
    let (code, output, errors) = folder.run(&["add", "--title", "Long", "--folder", "Work"], long.as_bytes());
    assert_eq!((code, output.as_slice(), errors.as_str()), (0, &b"6\n"[..], ""));
    let (clip, is_last) = app.join().unwrap();
    assert!(clip.text == long && is_last);
    let row = folder.store().row(ClipId(6)).unwrap();
    assert_eq!((row.title.as_deref(), row.group.is_some()), (Some("Long"), true));
}
