//! A history with invented clips, for tests of everything that reads one.

use std::{
    fs,
    path::Path,
    sync::{
        Once,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use copyard_core::{Capture, ClipId, Store, settings::Settings, store::Ingested, time};
use gpui::{AppContext, Entity, TestAppContext};

use crate::{
    model::{Model, lent::Lent, worker::Worker},
    start_interface, theme,
};

pub const MINUTE: i64 = 60_000;

/// The beginning of the names of the folders that tests keep their histories in.
const FOLDER: &str = "copyard-tests-";

/// A model with what `fill` puts into its history, and an interface that can show it.
pub fn model(settings: Settings, fill: impl FnOnce(&mut Store), cx: &mut TestAppContext) -> Entity<Model> {
    static NUMBER: AtomicUsize = AtomicUsize::new(0);
    static PREPARED: Once = Once::new();
    let temp = std::env::temp_dir();
    PREPARED.call_once(|| {
        remove_old_folders(&temp);
        #[cfg(target_os = "macos")]
        allow_more_files();
    });
    let number = NUMBER.fetch_add(1, Ordering::Relaxed);
    let dir = temp.join(format!("{FOLDER}{}", std::process::id())).join(number.to_string());
    let _ = fs::remove_dir_all(&dir);

    let mut store = Store::open(&dir).unwrap();
    fill(&mut store);
    let reader = Store::open_reader(&dir).unwrap();
    // The clip thread is a real one, and tests wait for it.
    cx.executor().allow_parking();
    cx.update(|cx| {
        start_interface(cx);
        cx.set_reduce_motion(true);
        theme::apply(&settings.appearance, cx.window_appearance(), true, cx);
        let lent = Lent::new(dir.join("lent"));
        let (worker, events) = Worker::start(store, settings.clone(), lent, |_| None).unwrap();
        cx.new(|cx| Model::new(settings, None, None, reader, worker, events, cx))
    })
}

/// Puts these texts into a history, a minute after each other. The last one is the newest.
pub fn copy_all(texts: &[&str], store: &mut Store) {
    let start = time::now() - texts.len() as i64 * MINUTE;
    for (index, text) in texts.iter().enumerate() {
        copy(Capture::text(text, start + index as i64 * MINUTE), store);
    }
}

/// Puts something new into a history.
pub fn copy(capture: Capture, store: &mut Store) -> ClipId {
    match store.ingest(&capture, &Settings::default().capture).unwrap() {
        Ingested::Added(row) => row.id,
        other => panic!("{other:?} instead of a new clip"),
    }
}

/// macOS lets a program open 256 files at first. The histories of all tests have more.
#[cfg(target_os = "macos")]
fn allow_more_files() {
    let mut limit = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    // SAFETY: Both calls only use the limit while they run.
    let is_done = unsafe {
        libc::getrlimit(libc::RLIMIT_NOFILE, &raw mut limit);
        limit.rlim_cur = limit.rlim_max.min(4096);
        libc::setrlimit(libc::RLIMIT_NOFILE, &raw const limit) == 0
    };
    assert!(is_done, "the tests cannot open enough files");
}

/// Removes what earlier runs have left. No run can do it for itself, because its files are
/// open until the end.
fn remove_old_folders(temp: &Path) {
    for entry in fs::read_dir(temp).into_iter().flatten().flatten() {
        let is_ours = entry.file_name().to_string_lossy().starts_with(FOLDER);
        let age = || entry.metadata().ok()?.modified().ok()?.elapsed().ok();
        if is_ours && age().is_some_and(|age| age > Duration::from_hours(1)) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}
