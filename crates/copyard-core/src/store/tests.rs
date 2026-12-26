//! Helpers for the tests of every part, and the tests of the store as a whole.

use std::{
    collections::HashSet,
    env, fs,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU32, Ordering},
};

use rusqlite::Connection;

pub(crate) use super::picture::tests::png;
use super::*;
use crate::{
    Capture, GroupColor, Kind, KindSet, Millis, Page, Payload, Query, Scope, SourceApp, search::fold,
    settings,
};

/// A new folder that is removed when the test ends.
pub(crate) struct Folder(PathBuf);

impl Folder {
    pub fn new() -> Folder {
        static LAST: AtomicU32 = AtomicU32::new(0);
        let number = LAST.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!("copyard-test-{}-{number}", process::id()));
        fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The names of the files for large content.
    pub fn blobs(&self) -> HashSet<String> {
        let Ok(entries) = fs::read_dir(self.0.join(BLOBS)) else {
            return HashSet::new();
        };
        entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(super) fn ingest(store: &mut Store, capture: &Capture) -> Ingested {
    store.ingest(capture, &settings::Capture::default()).unwrap()
}

/// Stores a capture and returns the clip, new or not.
pub(super) fn stored(store: &mut Store, capture: &Capture) -> ClipRow {
    match ingest(store, capture) {
        Ingested::Added(row) | Ingested::Bumped(row) => row,
        Ingested::Skipped(reason) => panic!("skipped: {reason:?}"),
    }
}

/// Copies a text a moment after everything else.
pub(super) fn copy(store: &mut Store, text: &str) -> ClipId {
    let last: Millis =
        store.conn.query_row("SELECT ifnull(max(used_at), 0) FROM clips", [], |row| row.get(0)).unwrap();
    stored(store, &Capture::text(text, last + 1)).id
}

pub(super) fn capture(payloads: Vec<Payload>, at: Millis) -> Capture {
    Capture { payloads, source: None, source_url: None, at }
}

pub(super) fn app(key: &str, name: &str) -> SourceApp {
    SourceApp { key: key.to_owned(), name: name.to_owned() }
}

/// A text that is large enough for a file of its own.
pub(super) fn large(seed: &str) -> String {
    let line = format!("{seed} fills a line of a very long text\n");
    line.repeat(blobs::MIN_SIZE / line.len() + 1)
}

pub(super) fn ids(page: &Page) -> Vec<ClipId> {
    page.rows.iter().map(|row| row.id).collect()
}

pub(super) fn list(store: &Store, query: &Query) -> Vec<ClipId> {
    let page = store.page(query, 0, 1_000).unwrap();
    assert_eq!(page.total, page.rows.len());
    ids(&page)
}

pub(super) fn search(store: &Store, text: &str) -> Vec<ClipId> {
    list(store, &Query { text: text.to_owned(), ..Query::default() })
}

pub(super) fn in_scope(scope: Scope) -> Query {
    Query { scope, ..Query::default() }
}

/// Lets another process write to the same database until `conn` waits for it. `last` is what
/// it does before it lets go.
pub(super) fn write_elsewhere(conn: &mut Connection, last: &'static str) {
    let other = Connection::open(conn.path().unwrap()).unwrap();
    other.execute_batch("BEGIN IMMEDIATE").unwrap();
    let mut other = Some(other);
    let let_go = move |_| other.take().is_some_and(|other| other.execute_batch(last).is_ok());
    conn.busy_handler(Some(let_go)).unwrap();
}

/// Compares everything that is stored in two places.
pub(super) fn check(store: &Store) {
    let conn = &store.conn;
    let number = |sql: &str| conn.query_row(sql, [], |row| row.get::<_, i64>(0)).unwrap();
    let problems: String = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0)).unwrap();
    assert_eq!(problems, "ok");
    assert!(!conn.prepare("PRAGMA foreign_key_check").unwrap().exists([]).unwrap());
    conn.execute("INSERT INTO search (search, rank) VALUES ('integrity-check', 1)", []).unwrap();

    let wrong_tallies = "SELECT count(*) FROM (
        SELECT group_id, kind, app, pinned, clips, bytes FROM tallies WHERE clips != 0 OR bytes != 0
        EXCEPT
        SELECT ifnull(group_id, 0), kind, ifnull(app, 0), pinned, count(*), sum(size)
        FROM clips WHERE deleted_at IS NULL GROUP BY 1, 2, 3, 4
    )";
    assert_eq!(number(wrong_tallies), 0);
    let live = number("SELECT count(*) FROM clips WHERE deleted_at IS NULL");
    assert_eq!(number("SELECT ifnull(sum(clips), 0) FROM tallies"), live);
    assert_eq!(number("SELECT count(*) FROM clips"), number("SELECT count(*) FROM texts"));
    let wrong_sizes = "SELECT count(*) FROM clips
        WHERE size != (SELECT sum(size) FROM payloads WHERE clip = clips.id)";
    assert_eq!(number(wrong_sizes), 0);
}

#[test]
fn a_store_can_move_to_another_thread() {
    fn moves<T: Send>() {}
    moves::<Store>();
}

#[test]
fn everything_is_there_after_opening_again() {
    let folder = Folder::new();
    let mut store = Store::open(folder.path()).unwrap();
    let (text, long) = ("Günaydın", large("uzun"));
    let small = copy(&mut store, text);
    let big = copy(&mut store, &long);
    let row = store.row(small).unwrap();
    drop(store);

    let store = Store::open(folder.path()).unwrap();
    assert_eq!(store.row(small).unwrap(), row);
    assert_eq!(store.text(small).unwrap(), text);
    assert_eq!(store.text(big).unwrap(), long);
    assert_eq!(folder.blobs().len(), 1);
    check(&store);
}

#[test]
fn the_folder_can_have_any_name() {
    let folder = Folder::new();
    let dir = folder.path().join("Masaüstü %20 'x' #1");
    let mut store = Store::open(&dir).unwrap();
    let clip = copy(&mut store, "found");
    assert_eq!(search(&Store::open_reader(&dir).unwrap(), "found"), [clip]);
}

#[test]
fn deleted_content_is_overwritten_and_space_can_shrink() {
    let folder = Folder::new();
    let store = Store::open(folder.path()).unwrap();
    let pragma = |name: &str| store.conn.pragma_query_value(None, name, |row| row.get::<_, i64>(0)).unwrap();
    assert_eq!(pragma("secure_delete"), 1);
    assert_eq!(pragma("auto_vacuum"), 2);
    assert_eq!(pragma("foreign_keys"), 1);
    assert_eq!(pragma("temp_store"), 2);
}

#[test]
fn a_reader_sees_what_the_writer_wrote_and_writes_nothing() {
    let folder = Folder::new();
    let mut writer = Store::open(folder.path()).unwrap();
    let mut reader = Store::open_reader(folder.path()).unwrap();
    assert_eq!(list(&reader, &Query::default()), []);

    let first = copy(&mut writer, "first note");
    assert_eq!(list(&reader, &Query::default()), [first]);
    assert_eq!(search(&reader, "note"), [first]);
    let second = copy(&mut writer, "second note");
    assert_eq!(search(&reader, "note"), [second, first]);
    writer.delete(&[first], 9).unwrap();
    assert_eq!(search(&reader, "note"), [second]);
    assert_eq!(reader.counts().unwrap().all, 1);

    assert!(reader.touch(second, 10).is_err());
    assert!(matches!(
        reader.ingest(&Capture::text("no", 11), &settings::Capture::default()),
        Err(StoreError::Database(_))
    ));
    assert_eq!(writer.row(second).unwrap().uses, 0);
}

#[test]
fn a_reader_reads_on_while_another_thread_writes() {
    let folder = Folder::new();
    let mut writer = Store::open(folder.path()).unwrap();
    let reader = Store::open_reader(folder.path()).unwrap();
    let everything = Query { text: "number".to_owned(), ..Query::default() };
    std::thread::scope(|scope| {
        let writing = scope.spawn(move || {
            for number in 0..150 {
                let id = copy(&mut writer, &format!("number {number}"));
                if number % 3 == 0 {
                    writer.delete(&[id], number).unwrap();
                    writer.purge_deleted(number + 1).unwrap();
                }
            }
        });
        while !writing.is_finished() {
            for query in [&Query::default(), &everything] {
                let page = reader.page(query, 0, 1_000).unwrap();
                assert_eq!(page.rows.len(), page.total);
            }
        }
        writing.join().unwrap();
    });
    assert_eq!(reader.page(&everything, 0, 10).unwrap().total, 100);
}

#[test]
fn changes_wait_for_another_process() {
    let folder = Folder::new();
    let mut store = Store::open(folder.path()).unwrap();
    let mut copied = Capture::text("copied", 1);
    copied.source = Some(app("mail", "Mail"));
    write_elsewhere(&mut store.conn, "COMMIT");
    let copied = stored(&mut store, &copied).id;

    let import = store.start_import("Ditto", &[], 2).unwrap();
    let preparer = store.preparer(&settings::Capture::default());
    let imported = preparer.prepare(Newcomer::new(Capture::text("imported", 1))).unwrap().unwrap();
    write_elsewhere(&mut store.conn, "COMMIT");
    store.take_over(import, &[imported]).unwrap();

    store.delete(&[copied], 3).unwrap();
    write_elsewhere(&mut store.conn, "COMMIT");
    store.purge_deleted(4).unwrap();
    assert_eq!(list(&store, &Query::default()), search(&store, "imported"));
    check(&store);
}

#[test]
fn a_reader_needs_a_database() {
    let folder = Folder::new();
    assert!(Store::open_reader(folder.path()).is_err());
    assert!(!folder.path().join(DATABASE).exists());

    drop(Connection::open(folder.path().join(DATABASE)).unwrap());
    assert!(Store::open_reader(folder.path()).is_err());
}

#[test]
fn a_newer_database_is_left_alone() {
    let folder = Folder::new();
    let path = folder.path().join(DATABASE);
    let mut store = Store::open(folder.path()).unwrap();
    copy(&mut store, "from the future");
    store.conn.pragma_update(None, "user_version", 999).unwrap();
    drop(store);
    let before = fs::read(&path).unwrap();

    assert!(matches!(Store::open(folder.path()), Err(StoreError::TooNew)));
    assert!(matches!(Store::open_reader(folder.path()), Err(StoreError::TooNew)));
    assert!(fs::read(&path).unwrap() == before);
    assert!(!StoreError::TooNew.is_corrupt());
}

#[test]
fn a_newer_database_that_was_not_closed_is_left_alone() {
    let folder = Folder::new();
    let source = folder.path().join("source");
    let mut store = Store::open(&source).unwrap();
    copy(&mut store, "from the future");
    store.conn.pragma_update(None, "user_version", 999).unwrap();
    // As if the app had crashed: the newest changes are only in the log.
    let dir = folder.path().join("crashed");
    fs::create_dir(&dir).unwrap();
    for name in ["clips.db", "clips.db-wal"] {
        fs::copy(source.join(name), dir.join(name)).unwrap();
    }
    let read = |name: &str| fs::read(dir.join(name)).unwrap();
    let before = (read("clips.db"), read("clips.db-wal"));

    assert!(matches!(Store::open(&dir), Err(StoreError::TooNew)));
    assert!(before == (read("clips.db"), read("clips.db-wal")));
}

#[test]
fn an_error_says_what_is_in_the_way() {
    let folder = Folder::new();
    let mut store = Store::open(folder.path()).unwrap();
    // It does not get smaller than it is, but it cannot grow either.
    store.conn.pragma_update(None, "max_page_count", 1).unwrap();
    let text = "no room ".repeat(10_000);
    let full = store.ingest(&Capture::text(&text, 1), &settings::Capture::default()).unwrap_err();
    drop(store);
    // Nobody can open a folder as a database.
    let taken = folder.path().join("taken");
    fs::create_dir_all(taken.join(DATABASE)).unwrap();
    let denied = Store::open(&taken).err().unwrap();
    let file = |kind: io::ErrorKind| StoreError::File(kind.into());
    let no_shared_file = rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_IOERR_SHMSIZE);

    for (error, is_full, is_denied) in [
        (full, true, false),
        (rusqlite::Error::SqliteFailure(no_shared_file, None).into(), true, false),
        (file(io::ErrorKind::StorageFull), true, false),
        (denied, false, true),
        (file(io::ErrorKind::PermissionDenied), false, true),
        (file(io::ErrorKind::NotFound), false, false),
        (StoreError::TooNew, false, false),
    ] {
        assert_eq!((error.is_disk_full(), error.is_denied()), (is_full, is_denied), "{error}");
        assert!(!error.is_corrupt());
    }
}

#[test]
fn a_damaged_database_says_so() {
    let folder = Folder::new();
    fs::write(folder.path().join(DATABASE), "this is not a database, but long enough".repeat(99)).unwrap();
    assert!(Store::open(folder.path()).err().unwrap().is_corrupt());
}

#[test]
fn unknown_clips_are_missing() {
    let mut store = Store::in_memory().unwrap();
    let unknown = ClipId(7);
    let deleted = copy(&mut store, "deleted");
    store.delete(&[deleted], 5).unwrap();
    for id in [unknown, deleted] {
        assert!(matches!(store.row(id), Err(StoreError::Missing)));
        assert!(matches!(store.detail(id), Err(StoreError::Missing)));
        assert!(matches!(store.text(id), Err(StoreError::Missing)));
        assert!(matches!(store.payloads(id), Err(StoreError::Missing)));
        assert!(matches!(store.touch(id, 9), Err(StoreError::Missing)));
        assert!(matches!(store.set_title(id, "x"), Err(StoreError::Missing)));
        assert!(matches!(store.set_note(id, "x"), Err(StoreError::Missing)));
        assert!(matches!(store.set_text(id, "x"), Err(StoreError::Missing)));
        assert!(matches!(store.set_image_text(id, "x"), Err(StoreError::Missing)));
        assert!(matches!(store.merge(&[id], "", 9), Err(StoreError::Missing)));
    }
    assert_eq!(store.thumbnail(unknown).unwrap(), None);
    store.set_pinned(&[unknown], true).unwrap();
    store.delete(&[unknown], 9).unwrap();
    store.restore(&[unknown]).unwrap();
    check(&store);
}

/// A clip as it should be, for comparing lists with the plainest way to make them.
#[derive(Clone)]
struct Expected {
    id: ClipId,
    text: String,
    title: String,
    group: Option<usize>,
    pinned: bool,
    used_at: Millis,
    deleted: bool,
}

/// The same numbers in every run.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % sides
    }

    fn words(&mut self) -> String {
        const WORDS: [&str; 12] = [
            "İstanbul",
            "ISPARTA",
            "ışık",
            "şeker",
            "Gül",
            "a",
            "of",
            "the",
            "theory",
            "50%",
            "under_score",
            "\"quoted\"",
        ];
        let count = 1 + self.roll(4);
        let words: Vec<&str> = (0..count).map(|_| WORDS[self.roll(WORDS.len())]).collect();
        words.join([" ", "\n", ", "][self.roll(3)])
    }
}

#[test]
fn a_long_session_leaves_every_list_right() {
    let mut dice = Dice(7);
    let mut store = Store::in_memory().unwrap();
    let groups = ["a", "b"].map(|name| store.add_group(name, GroupColor::Red, None).unwrap());
    let inner = store.add_group("c", GroupColor::Blue, Some(groups[0])).unwrap();
    let groups = [groups[0], groups[1], inner];
    let mut clips: Vec<Expected> = Vec::new();

    for step in 1..=1_200 {
        let now = step as Millis;
        let chosen = dice.roll(clips.len().max(1));
        match dice.roll(12) {
            0..5 => {
                let text = dice.words();
                let row = stored(&mut store, &Capture::text(&text, now));
                match clips.iter_mut().find(|clip| clip.id == row.id) {
                    Some(clip) => {
                        assert_eq!(clip.text, text);
                        clip.used_at = now;
                    }
                    None => clips.push(Expected {
                        id: row.id,
                        text,
                        title: String::new(),
                        group: None,
                        pinned: false,
                        used_at: now,
                        deleted: false,
                    }),
                }
            }
            _ if clips.is_empty() => {}
            5 => {
                store.delete(&[clips[chosen].id], now).unwrap();
                clips[chosen].deleted = true;
            }
            6 => {
                store.restore(&[clips[chosen].id]).unwrap();
                clips[chosen].deleted = false;
            }
            7 => {
                clips[chosen].pinned ^= true;
                store.set_pinned(&[clips[chosen].id], clips[chosen].pinned).unwrap();
            }
            8 => {
                let group = Some(dice.roll(4)).filter(|group| *group < 3);
                clips[chosen].group = group;
                store.set_group(&[clips[chosen].id], group.map(|group| groups[group])).unwrap();
            }
            9 if !clips[chosen].deleted => {
                clips[chosen].title = if dice.roll(3) == 0 { String::new() } else { dice.words() };
                store.set_title(clips[chosen].id, &clips[chosen].title).unwrap();
            }
            10 if !clips[chosen].deleted => {
                clips[chosen].text = dice.words();
                store.set_text(clips[chosen].id, &clips[chosen].text).unwrap();
            }
            11 if step % 5 == 0 => {
                store.purge_deleted(now).unwrap();
                clips.retain(|clip| !clip.deleted);
            }
            _ => {}
        }

        let text = if dice.roll(3) == 0 { String::new() } else { dice.words() };
        let scope = dice.roll(6);
        let query = Query {
            text: text.clone(),
            scope: match scope {
                0..=2 => Scope::Group(groups[scope]),
                3 => Scope::Ungrouped,
                4 => Scope::Pinned,
                _ => Scope::All,
            },
            kinds: if dice.roll(2) == 0 { KindSet::EMPTY } else { KindSet::of(&[Kind::Text]) },
            since: (dice.roll(3) == 0).then_some(now - 300),
            until: (dice.roll(3) == 0).then_some(now - 50),
            ..Query::default()
        };
        let is_shown = |clip: &&Expected| {
            let (body, title) = (fold(&clip.text), fold(&clip.title));
            let in_scope = match scope {
                0 => clip.group == Some(0) || clip.group == Some(2),
                1 | 2 => clip.group == Some(scope),
                3 => clip.group.is_none(),
                4 => clip.pinned,
                _ => true,
            };
            !clip.deleted
                && in_scope
                && query.since.is_none_or(|since| clip.used_at >= since)
                && query.until.is_none_or(|until| clip.used_at < until)
                && fold(&text).split_whitespace().all(|w| body.contains(w) || title.contains(w))
        };
        let mut expected: Vec<&Expected> = clips.iter().filter(is_shown).collect();
        expected.sort_by_key(|clip| std::cmp::Reverse((clip.used_at, clip.id)));
        let expected: Vec<ClipId> = expected.iter().map(|clip| clip.id).collect();
        assert_eq!(list(&store, &query), expected, "step {step}, {query:?}");
        if step % 100 == 0 {
            check(&store);
        }
    }
    assert!(clips.len() > 100);
}
