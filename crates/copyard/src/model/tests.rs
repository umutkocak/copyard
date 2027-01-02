//! Changes and undo with a real history and its thread.

use std::{
    cell::RefCell,
    env, fs,
    io::Cursor,
    path::{Path, PathBuf},
    process,
    rc::Rc,
    sync::atomic::{AtomicU32, Ordering},
    thread,
    time::Duration,
};

use copyard_core::{
    Capture, ClipId, ClipRow, Format, Group, GroupColor, Payload, Query, Store, settings::Settings,
    smart::VectorsError, store::Ingested, time,
};
use futures::{FutureExt, executor::block_on};
use gpui::{AppContext, Context, Entity, TestAppContext};

use super::{
    Change, Model,
    job::Job,
    lent::Lent,
    stack::{Entry, Stack},
    words::{Origin, Trouble},
    worker::Worker,
};
use crate::{
    clip::actions::{Act, perform},
    request::Form,
    snapshot::demo::word_list,
};

/// Goes away with the test.
pub struct Folder(pub PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        // The clip thread closes its files a moment after the model is gone.
        for _ in 0..200 {
            if fs::remove_dir_all(&self.0).is_ok() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}

struct Stage {
    model: Entity<Model>,
    cx: TestAppContext,
    folder: Folder,
}

/// What the app does with the history in a folder when it starts.
fn start(folder: &Path, settings: Settings) -> (Entity<Model>, TestAppContext) {
    let store = Store::open(folder).unwrap();
    let reader = Store::open_reader(folder).unwrap();
    let lent = Lent::new(folder.join("lent"));
    let (worker, events) = Worker::start(store, settings.clone(), lent, |_| None).unwrap();
    let mut cx = TestAppContext::single();
    // The answers come from the clip thread.
    cx.executor().allow_parking();
    let kept = Some(folder.to_owned());
    (cx.new(|cx| Model::new(settings, None, kept, reader, worker, events, cx)), cx)
}

impl Stage {
    /// A history with a clip for each of these texts.
    fn new<const N: usize>(texts: [&str; N]) -> (Stage, [ClipId; N]) {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let folder = Folder(env::temp_dir().join(format!("copyard-model-{}-{number}", process::id())));
        let settings = Settings::default();
        let mut store = Store::open(&folder.0).unwrap();
        let clips = texts.map(|text| {
            match store.ingest(&Capture::text(text, time::now()), &settings.capture).unwrap() {
                Ingested::Added(row) => row.id,
                other => panic!("{other:?}"),
            }
        });
        let (model, cx) = start(&folder.0, settings);
        (Stage { model, cx, folder }, clips)
    }

    /// The next run. The one before just stopped, as in a crash.
    fn start_again(&mut self, settings: Settings) {
        (self.model, self.cx) = start(&self.folder.0, settings);
    }

    /// Does something and waits until it is in the history and the model knows about it.
    fn change<R>(&mut self, change: impl FnOnce(&mut Model, &mut Context<Model>) -> R) -> R {
        let result = self.model.update(&mut self.cx, change);
        // An answer can lead to another change.
        for _ in 0..2 {
            let done = self.model.read_with(&self.cx, |model, _| model.worker().run(|_| Ok(())));
            block_on(done).unwrap().unwrap();
            self.cx.run_until_parked();
        }
        result
    }

    /// Waits for something that other threads do.
    fn wait<R>(&mut self, mut look: impl FnMut(&Model) -> Option<R>) -> R {
        for _ in 0..500 {
            self.cx.run_until_parked();
            if let Some(result) = self.model.read_with(&self.cx, |model, _| look(model)) {
                return result;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("it does not come");
    }

    fn copy(&mut self, content: Payload) -> ClipId {
        let copy = Capture { payloads: vec![content], source: None, source_url: None, at: time::now() };
        self.change(|model, _| model.worker().capture(copy));
        self.model.read_with(&self.cx, |model, _| model.reader.page(&Query::default(), 0, 1)).unwrap().rows[0]
            .id
    }

    fn groups(&self) -> Vec<Group> {
        self.model.read_with(&self.cx, |model, _| model.groups().to_vec())
    }

    fn row(&self, clip: ClipId) -> Option<ClipRow> {
        self.model.read_with(&self.cx, |model, _| model.detail(clip)).map(|detail| detail.row)
    }

    fn is_erased(&self, clip: ClipId) -> bool {
        Store::open_reader(&self.folder.0).unwrap().is_erased(clip).unwrap()
    }
}

#[test]
fn a_history_that_goes_on_quit_does_not_survive_a_shutdown() {
    let (mut stage, [pinned, private]) = Stage::new(["pinned", "private"]);
    stage.change(|model, cx| model.set_pinned(vec![pinned], true, cx));
    stage.cx.quit();
    assert_eq!([pinned, private].map(|clip| stage.is_erased(clip)), [false, false]);

    stage.start_again(Settings::default());
    stage.change(|model, cx| {
        model.update_settings(|settings| settings.history.clear_on_quit = true, cx);
    });
    assert_eq!([pinned, private].map(|clip| stage.is_erased(clip)), [false, false]);
    stage.cx.quit();
    assert_eq!([pinned, private].map(|clip| stage.is_erased(clip)), [false, true]);
}

#[test]
fn a_history_that_goes_on_quit_does_not_survive_a_crash() {
    let (mut stage, [pinned, private]) = Stage::new(["pinned", "private"]);
    stage.change(|model, cx| model.set_pinned(vec![pinned], true, cx));
    let mut settings = Settings::default();
    settings.history.clear_on_quit = true;
    stage.start_again(settings);
    // It cannot be seen even before the clip thread does anything.
    assert_eq!([pinned, private].map(|clip| stage.row(clip).is_some()), [true, false]);
    stage.change(|_, _| ());
    assert_eq!([pinned, private].map(|clip| stage.is_erased(clip)), [false, true]);
}

#[test]
fn an_opened_picture_does_not_outlive_its_clip() {
    let (mut stage, []) = Stage::new([]);
    let clips = [40, 90, 140].map(|shade| stage.copy(picture(shade)));
    let folder = stage.folder.0.join("lent");
    let files = clips.map(|clip| folder.join(format!("{clip}.png")));
    let there = || files.each_ref().map(|file| file.exists());
    for clip in clips {
        stage.change(|model, cx| model.open_picture(clip, cx));
    }
    assert_eq!(there(), [true, true, true]);

    stage.change(|model, cx| model.delete(vec![clips[2]], cx));
    stage.change(|model, cx| model.update_settings(|settings| settings.history.max_clips = 1, cx));
    assert_eq!(there(), [false, true, true], "only the first one was erased");
    stage.cx.quit();
    assert_eq!(there(), [false, false, false]);
    assert!(!folder.exists());
}

#[test]
fn a_dragged_file_stays_after_the_end_unless_the_history_is_cleared() {
    for clear_on_quit in [false, true] {
        let (mut stage, []) = Stage::new([]);
        let folder = stage.change(|model, cx| {
            model.update_settings(|settings| settings.history.clear_on_quit = clear_on_quit, cx);
            model.worker().drag_folder()
        });
        assert!(folder.starts_with(&stage.folder.0));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("Notes.txt");
        fs::write(&file, "from a clip").unwrap();
        stage.cx.quit();
        assert_eq!(file.exists(), !clear_on_quit);
    }
}

fn picture(shade: u8) -> Payload {
    let mut png = Cursor::new(Vec::new());
    let picture = image::RgbaImage::from_pixel(8, 8, image::Rgba([shade, 30, 30, 255]));
    picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
    Payload::new(Format::Png, png.into_inner())
}

#[test]
fn pasting_files_that_are_gone_says_so() {
    let (mut stage, [text]) = Stage::new(["text"]);
    let path = stage.folder.0.join("report.pdf");
    let files = stage.copy(Payload::new(Format::Files, path.to_str().unwrap().as_bytes()));

    let said = Rc::new(RefCell::new(Vec::new()));
    let listener = said.clone();
    let _listening = stage.cx.update(|cx| {
        cx.subscribe(&stage.model, move |_, change, _| {
            if let Change::Problem(text) = change {
                listener.borrow_mut().push(text.to_string());
            }
        })
    });
    let paste = |clips: &[ClipId], form| {
        let request = stage.cx.update(|cx| perform(Act::Paste(form), clips.to_vec(), &stage.model, cx));
        assert!(request.is_some());
        stage.cx.run_until_parked();
        said.take()
    };
    assert_eq!(paste(&[files], Form::Original), ["report.pdf was moved or deleted"]);
    // Only a list of files needs the files.
    assert!(paste(&[files], Form::Plain).is_empty());
    assert!(paste(&[files, text], Form::Original).is_empty());
    fs::write(&path, "").unwrap();
    assert!(paste(&[files], Form::Original).is_empty());
}

#[test]
fn a_stack_cannot_wait_for_copies_during_a_pause() {
    let (mut stage, []) = Stage::new([]);
    let pause = |settings: &mut Settings| settings.capture.paused = true;
    let is_paused = |stage: &Stage| stage.model.read_with(&stage.cx, |it, _| it.settings().capture.paused);
    let stack = |stage: &Stage| stage.model.read_with(&stage.cx, |it, _| it.stack().cloned());

    stage.change(|model, cx| model.update_settings(pause, cx));
    stage.change(|model, cx| model.toggle_stack(cx));
    assert_eq!((stack(&stage), is_paused(&stage)), (Some(Stack::after_pause()), false));
    stage.change(|model, cx| model.update_settings(pause, cx));
    assert_eq!((stack(&stage), is_paused(&stage)), (None, true));

    stage.change(|model, cx| model.toggle_stack(cx));
    let clip = stage.copy(Payload::text("collected"));
    stage.change(|model, cx| model.update_settings(pause, cx));
    let left = stack(&stage).unwrap();
    assert_eq!((left.is_collecting(), left.next()), (false, Some(&Entry::Clip(clip))));
}

#[test]
fn undoing_a_pin_leaves_older_pins_alone() {
    let (mut stage, [old, new]) = Stage::new(["pinned long ago", "another"]);
    assert_eq!(stage.change(|model, cx| model.set_pinned(vec![old], true, cx)), 1);
    assert_eq!(stage.change(|model, cx| model.set_pinned(vec![old, new], true, cx)), 1);
    assert_eq!(stage.change(|model, cx| model.set_pinned(vec![old, new], true, cx)), 0);
    let pins = |stage: &Stage| [old, new].map(|clip| stage.row(clip).unwrap().pinned);
    assert_eq!(pins(&stage), [true, true]);

    assert_eq!(stage.change(|model, cx| model.undo(cx)), Some("Unpinned again"));
    assert_eq!(pins(&stage), [true, false]);
    stage.change(|model, cx| model.undo(cx));
    assert_eq!(pins(&stage), [false, false]);
}

#[test]
fn undo_brings_back_only_what_is_still_there() {
    let (mut stage, [first, second]) = Stage::new(["first", "second"]);
    stage.change(|model, cx| model.set_pinned(vec![first], true, cx));
    stage.change(|model, cx| model.file(vec![first], None, cx));
    for clip in [first, second] {
        stage.change(|model, cx| model.delete(vec![clip], cx));
    }
    assert_eq!(stage.change(|model, cx| model.undo(cx)), Some("Brought back"));
    assert_eq!([first, second].map(|clip| stage.row(clip).is_some()), [false, true]);

    // This is what the clip thread does after a while.
    stage.change(|model, _| drop(model.worker().run(|store| store.purge_deleted(time::now() + 1))));
    for _ in ["deleted", "filed", "pinned"] {
        assert_eq!(stage.change(|model, cx| model.undo(cx)), Some("Too late, it was erased for good"));
    }
    assert_eq!(stage.change(|model, cx| model.undo(cx)), None);
}

#[test]
fn a_cleared_history_comes_back_whatever_happened_since() {
    let (mut stage, [pinned, first, second]) = Stage::new(["pinned", "first", "second"]);
    stage.change(|model, cx| model.set_pinned(vec![pinned], true, cx));
    let cleared = stage.change(|model, cx| model.clear_history(cx));
    stage.change(|model, cx| model.delete(vec![pinned], cx));
    let there = |stage: &Stage| [pinned, first, second].map(|clip| stage.row(clip).is_some());
    assert_eq!(there(&stage), [false, false, false]);
    assert!(stage.model.read_with(&stage.cx, |model, _| model.can_restore(&cleared)));

    stage.change(|model, cx| model.restore(cleared.clone(), cx));
    assert_eq!(there(&stage), [false, true, true]);
    assert!(!stage.model.read_with(&stage.cx, |model, _| model.can_restore(&cleared)));
    // That step is done, so undo goes on with the others.
    assert_eq!(stage.change(|model, cx| model.undo(cx)), Some("Brought back"));
    assert_eq!(there(&stage), [true, true, true]);
    assert_eq!(stage.change(|model, cx| model.undo(cx)), Some("Unpinned again"));
}

#[test]
fn a_word_list_finds_what_means_the_same() {
    let (mut stage, [linen, _]) = Stage::new(["linen from the shop", "the last bill"]);
    let search = |stage: &mut Stage, text: &str| {
        let query = Query { text: text.to_owned(), ..Query::default() };
        let mut found = stage.model.update(&mut stage.cx, |model, cx| model.similar(vec![query], cx));
        stage.wait(|_| (&mut found).now_or_never())
    };
    assert_eq!(search(&mut stage, "fabric"), None, "nobody knows what words mean yet");

    let chosen = stage.folder.0.join("chosen.bin");
    fs::write(&chosen, word_list()).unwrap();
    stage.change(|model, cx| model.add_words(Origin::File(chosen), cx));
    stage.wait(|model| model.words().list().map(drop));
    assert!(!stage.model.read_with(&stage.cx, |model, _| model.words().is_arriving()));
    let found = search(&mut stage, "fabric").unwrap();
    assert_eq!((found.only, &*found.text), (vec![linen], "linen"));
    assert_eq!(search(&mut stage, "groceries"), None);
    // What was read before a copy does not count any more.
    let eggs = stage.copy(Payload::text("eggs and bread"));
    assert_eq!(search(&mut stage, "groceries").unwrap().only, [eggs]);

    stage.start_again(Settings::default());
    stage.wait(|model| model.words().list().map(drop));
    stage.change(|model, cx| model.remove_words(cx));
    assert_eq!(search(&mut stage, "fabric"), None);
    stage.start_again(Settings::default());
    stage.change(|_, _| ());
    assert!(stage.model.read_with(&stage.cx, |model, _| model.words().list().is_none()));
}

#[test]
fn something_that_is_no_word_list_is_not_kept() {
    let (mut stage, []) = Stage::new([]);
    let chosen = stage.folder.0.join("holiday.bin");
    for (content, is_there) in [("not a list", true), ("", false)] {
        if is_there { fs::write(&chosen, content) } else { fs::remove_file(&chosen) }.unwrap();
        stage.change(|model, cx| model.add_words(Origin::File(chosen.clone()), cx));
        let was_read = stage.wait(|model| match &model.words().arrival {
            Some(Job::Failed(trouble)) => Some(matches!(trouble, Trouble::List(VectorsError::Format))),
            _ => None,
        });
        assert_eq!(was_read, is_there);
    }
    let left = ["words.bin", "words.part"].map(|name| stage.folder.0.join(name).exists());
    assert_eq!(left, [false, false]);
}

#[test]
fn undo_brings_back_a_folder_with_its_clips() {
    let (mut stage, [clip, _]) = Stage::new(["in the folder", "loose"]);
    stage.change(|model, cx| model.add_group_for("Work".into(), GroupColor::Pink, None, vec![clip], cx));
    let before = stage.groups();
    let folder = before[0].id;
    assert_eq!(stage.row(clip).unwrap().group, Some(folder));

    stage.change(|model, cx| model.delete_group(folder, cx));
    assert_eq!((stage.groups().len(), stage.row(clip).unwrap().group), (0, None));
    assert_eq!(stage.change(|model, cx| model.undo(cx)), Some("Brought back"));
    assert_eq!((stage.groups(), stage.row(clip).unwrap().group), (before.clone(), Some(folder)));

    // Nobody has to wait for the clip thread in between.
    stage.change(|model, cx| {
        model.delete_group(folder, cx);
        model.undo(cx)
    });
    assert_eq!(stage.groups(), before);
}

/// The texts of the newest clips.
fn newest(model: &Model) -> Vec<String> {
    let rows = model.reader.page(&Query::default(), 0, 9).unwrap().rows;
    rows.iter().map(|row| row.preview.to_string()).collect()
}

#[test]
fn what_is_copied_here_is_on_the_other_computer() {
    let (mut desk, [clip]) = Stage::new(["from the desk"]);
    let (mut laptop, _) = Stage::new(["from the laptop"]);
    assert!(!desk.model.read_with(&desk.cx, |model, _| model.settings().devices.on));

    for stage in [&mut desk, &mut laptop] {
        stage.change(|model, cx| model.add_device(true, cx));
    }
    let ticket = desk.wait(|model| {
        model
            .devices()
            .status
            .adding
            .as_ref()
            .map(|adding| adding.ticket.clone())
            .filter(|text| !text.is_empty())
    });
    laptop.change(|model, _| model.with_devices(|devices| devices.use_ticket(ticket)));
    for stage in [&mut desk, &mut laptop] {
        stage.wait(|model| (newest(model).len() == 2).then_some(()));
        stage.change(|model, cx| model.add_device(false, cx));
        assert!(stage.model.read_with(&stage.cx, |model, _| model.settings().devices.on));
    }

    // A change of the interface goes over by itself, and so does a copy.
    desk.change(|model, cx| model.set_pinned(vec![clip], true, cx));
    laptop.wait(|model| (model.counts().pinned == 1).then_some(()));
    laptop.change(|model, _| model.worker().capture(Capture::text("a new copy", time::now())));
    desk.wait(|model| newest(model).contains(&"a new copy".to_owned()).then_some(()));
    let device = desk.wait(|model| {
        let rows = model.reader.page(&Query::default(), 0, 9).unwrap().rows;
        rows.into_iter().find(|row| &*row.preview == "a new copy").and_then(|row| row.device)
    });
    assert!(!device.is_empty());

    // The laptop goes its own way again, and both keep what they have.
    laptop.change(|model, cx| model.leave_devices(cx));
    laptop.wait(|model| (!model.settings().devices.on).then_some(()));
    desk.wait(|model| model.devices().status.devices.is_empty().then_some(()));
    assert_eq!(laptop.model.read_with(&laptop.cx, |model, _| newest(model).len()), 3);
    assert!(!laptop.folder.0.join("device.key").exists());
}
