//! Whole imports and exports, from invented databases with the tables of the real ones.

use std::{
    fs,
    path::Path,
    sync::atomic::AtomicBool,
    time::{Duration, SystemTime},
};

use rusqlite::{Connection, params};

use super::{
    copyq::tests::Writer,
    formats::tests::{bitmap, hdrop, wide},
    *,
};
use crate::{
    AppId, Capture, ClipDetail, ClipId, Condition, Format, GroupColor, GroupId, Kind, Payload, Query, Scope,
    SourceApp, Store, settings, store::tests::Folder, time, transform::Transform,
};

const NOW: Millis = 1_798_200_000_000;
const TOKEN: &str = concat!("ghp_", "16C7e42F292c6912E7710c838347Ae178B4a");

fn bring(store: &mut Store, source: &mut dyn Source) -> Outcome {
    let preparer = store.preparer(&settings::Capture::default());
    run(source, &mut (store, NOW), &preparer, NOW, &AtomicBool::new(false), &mut |_| {}).unwrap()
}

fn png(width: u32, height: u32) -> Vec<u8> {
    formats::png(Picture::Bitmap(bitmap(width, height))).unwrap()
}

/// Every clip, the newest first, with its folders.
fn everything(store: &Store) -> Vec<(ClipDetail, String)> {
    let rows = store.page(&Query::default(), 0, 1_000).unwrap().rows;
    rows.iter().map(|row| (store.detail(row.id).unwrap(), path(store, row.group))).collect()
}

fn path(store: &Store, group: Option<GroupId>) -> String {
    let groups = store.groups().unwrap();
    let mut path = Vec::new();
    let mut next = group;
    while let Some(group) = next.and_then(|id| groups.iter().find(|group| group.id == id)) {
        path.insert(0, group.name.to_string());
        next = group.parent;
    }
    path.join("/")
}

fn find_text(store: &Store, text: &str) -> (ClipDetail, String) {
    everything(store).into_iter().find(|(clip, _)| &*clip.text == text).unwrap()
}

/// A Ditto database with the tables of version 3.25.
struct DittoDb(Connection);

impl DittoDb {
    fn new(path: &Path) -> DittoDb {
        let conn = Connection::open(path).unwrap();
        conn.execute_batch(
            "CREATE TABLE Main (lID INTEGER PRIMARY KEY AUTOINCREMENT, lDate INTEGER, mText TEXT,
                 lShortCut INTEGER, lDontAutoDelete INTEGER, CRC INTEGER, bIsGroup INTEGER,
                 lParentID INTEGER, QuickPasteText TEXT, clipOrder REAL, clipGroupOrder REAL,
                 globalShortCut INTEGER, lastPasteDate INTEGER, stickyClipOrder REAL,
                 stickyClipGroupOrder REAL, MoveToGroupShortCut INTEGER,
                 GlobalMoveToGroupShortCut INTEGER);
             CREATE TABLE Data (lID INTEGER PRIMARY KEY AUTOINCREMENT, lParentID INTEGER,
                 strClipBoardFormat TEXT, ooData BLOB);",
        )
        .unwrap();
        DittoDb(conn)
    }

    fn folder(&self, name: &str, parent: i64) -> i64 {
        self.0
            .execute(
                "INSERT INTO Main (lDate, mText, bIsGroup, lParentID) VALUES (1, ?, 1, ?)",
                (name, parent),
            )
            .unwrap();
        self.0.last_insert_rowid()
    }

    /// `at` is in seconds.
    fn clip(&self, at: i64, folder: i64, formats: &[(&str, &[u8])]) -> i64 {
        self.0
            .prepare_cached(
                "INSERT INTO Main (lDate, mText, lDontAutoDelete, bIsGroup, lParentID, QuickPasteText,
                     lastPasteDate, stickyClipOrder, stickyClipGroupOrder)
                 VALUES (?, 'what the list shows', 0, 0, ?, '', 0, -2147483647, -2147483647)",
            )
            .unwrap()
            .execute((at, folder))
            .unwrap();
        let clip = self.0.last_insert_rowid();
        let mut data = self
            .0
            .prepare_cached("INSERT INTO Data (lParentID, strClipBoardFormat, ooData) VALUES (?, ?, ?)")
            .unwrap();
        for (format, bytes) in formats {
            data.execute(params![clip, format, bytes]).unwrap();
        }
        clip
    }
}

#[test]
fn ditto_hands_over_everything() {
    let folder = Folder::new();
    let place = folder.path().join("Ditto").join("Ditto.db");
    fs::create_dir(folder.path().join("Ditto")).unwrap();
    let db = DittoDb::new(&place);
    let work = db.folder("Work", -1);
    let letters = db.folder("Letters  to all", work);
    db.folder("Empty", -1);
    let html = "Version:0.9\r\nSourceURL:https://example.com/a\r\n<html><!--StartFragment--><b>çay</b><!--EndFragment-->";
    db.clip(
        1_700_000_000,
        letters,
        &[("CF_TEXT", b"cay\0"), ("CF_UNICODETEXT", &wide("çay\r\n")), ("HTML Format", html.as_bytes())],
    );
    let pasted =
        db.clip(1_700_000_100, -1, &[("CF_TEXT", b"old caf\xe9\0"), ("Rich Text Format", b"{\\rtf1 old}\0")]);
    db.0.execute("UPDATE Main SET lastPasteDate = 1700009000, QuickPasteText = 'My name', stickyClipOrder = 2 WHERE lID = ?", [pasted])
        .unwrap();
    db.clip(1_700_000_200, 0, &[("CF_DIB", &bitmap(20, 10))]);
    db.clip(1_700_000_300, 0, &[("CF_HDROP", &hdrop(&["C:\\a.txt", "C:\\b.txt"]))]);
    db.clip(1_700_000_400, 0, &[("Rich Text Format", b"{\\rtf1 only rich}")]);
    db.clip(1_700_000_500, 0, &[("CF_UNICODETEXT", &wide(TOKEN))]);
    db.clip(9_900_000_000, 0, &[("CF_UNICODETEXT", &wide("from the future"))]);
    // What cannot come along.
    db.clip(1, 0, &[("CF_DIB", b"damaged")]);
    db.clip(1, 0, &[("Some Program", b"secret stuff")]);
    db.clip(1, 0, &[]);
    db.clip(1, 0, &[("CF_UNICODETEXT", &wide("  "))]);

    let homes = Homes { roaming: Some(folder.path().to_owned()), ..Homes::default() };
    let found = find(&homes);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].app, found[0].clips, found[0].folders), (App::Ditto, 11, 3));
    assert_eq!(found[0].path, place);
    assert!(found[0].bytes > 0);

    let mut store = Store::in_memory().unwrap();
    let outcome = bring(&mut store, &mut *open(App::Ditto, &place).unwrap());
    assert!(matches!(outcome.end, End::Finished));
    assert_eq!((outcome.added, outcome.known), (7, 0));
    assert_eq!(outcome.skipped, Skipped { empty: 1, broken: 3, ..Skipped::default() });

    let (tea, in_folder) = find_text(&store, "çay\n");
    assert_eq!((&*in_folder, tea.row.copied_at), ("Work/Letters to all", 1_700_000_000_000));
    assert_eq!(tea.source_url.as_deref(), Some("https://example.com/a"));
    assert_eq!(store.payload(tea.row.id, &Format::Html).unwrap().unwrap(), "<b>çay</b>".as_bytes());
    let (old, _) = find_text(&store, "old café");
    assert_eq!((old.row.title.as_deref(), old.row.pinned), (Some("My name"), true));
    assert_eq!((old.row.copied_at, old.row.used_at), (1_700_000_100_000, 1_700_009_000_000));
    assert_eq!(store.payload(old.row.id, &Format::Rtf).unwrap().unwrap(), b"{\\rtf1 old}");
    assert_eq!(find_text(&store, "C:\\a.txt\nC:\\b.txt").0.row.kind, Kind::Files);
    assert!(find_text(&store, "only rich").0.row.rich);
    assert!(find_text(&store, TOKEN).0.row.sensitive);
    assert_eq!(find_text(&store, "from the future").0.row.used_at, NOW);
    let image = everything(&store).into_iter().find(|(clip, _)| clip.row.kind == Kind::Image).unwrap().0;
    assert_eq!(image.row.image, Some((20, 10)));
    assert_eq!(store.groups().unwrap().len(), 3, "an empty folder comes along too");

    // A second time there is nothing new, and taking the first one back leaves nothing.
    let again = bring(&mut store, &mut *recognise(&place).unwrap());
    assert_eq!((again.added, again.known), (0, 7));
    assert_eq!(store.remove_import(outcome.import, NOW).unwrap(), 7);
    assert_eq!((everything(&store).len(), store.groups().unwrap().len()), (0, 0));
}

#[test]
fn ditto_folders_in_circles_do_not_hang() {
    let folder = Folder::new();
    let path = folder.path().join("d.db");
    let db = DittoDb::new(&path);
    db.0.execute_batch(
        "INSERT INTO Main (lID, mText, bIsGroup, lParentID) VALUES (1, 'a', 1, 2), (2, 'b', 1, 1);",
    )
    .unwrap();
    db.clip(5, 1, &[("CF_UNICODETEXT", &wide("x"))]);
    let outcome = bring(&mut Store::in_memory().unwrap(), &mut *recognise(&path).unwrap());
    assert_eq!(outcome.added, 1);
}

#[test]
fn ecopaste_and_its_relative_hand_over_everything() {
    for (app, name, platform) in [
        (App::EcoPaste, "com.ayangweb.eco-paste", ""),
        (App::KwikPaste, "com.fastthree.kwikpaste", "platform TEXT NOT NULL DEFAULT 'windows',"),
    ] {
        let folder = Folder::new();
        let root = folder.path().join(name).join("prod");
        let images = root.join("resources/clipboard-images/origin/ab");
        fs::create_dir_all(root.join("db")).unwrap();
        fs::create_dir_all(&images).unwrap();
        fs::write(images.join("abc.png"), png(30, 20)).unwrap();
        let path = root.join("db").join("clipboard.db");
        let db = Connection::open(&path).unwrap();
        db.pragma_update(None, "journal_mode", "WAL").unwrap();
        db.execute_batch(&format!(
            "CREATE TABLE clipboard_groups (id TEXT PRIMARY KEY, name TEXT NOT NULL);
             CREATE TABLE clipboard_apps (id TEXT PRIMARY KEY, name TEXT NOT NULL);
             CREATE TABLE clipboard_items (id TEXT PRIMARY KEY, kind TEXT NOT NULL, sub_kind TEXT,
                 group_id TEXT, source_app_id TEXT, content TEXT NOT NULL, content_hash TEXT NOT NULL DEFAULT '',
                 search_text TEXT, use_count INTEGER NOT NULL DEFAULT 1, is_favorite INTEGER NOT NULL DEFAULT 0,
                 is_pinned INTEGER NOT NULL DEFAULT 0, {platform} note TEXT, created_at TEXT NOT NULL,
                 updated_at TEXT NOT NULL);
             INSERT INTO clipboard_groups VALUES ('g1', 'İş');
             INSERT INTO clipboard_apps VALUES ('C:\\Program Files\\Word.EXE', 'Word');"
        ))
        .unwrap();
        let add = |id: i32, kind: &str, sub: Option<&str>, content: &str, search: Option<&str>| {
            db.execute(
                "INSERT INTO clipboard_items (id, kind, sub_kind, content, search_text, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                params![id.to_string(), kind, sub, content, search, format!("2025-01-02T03:04:{id:02}.500000000Z")],
            )
            .unwrap();
        };
        add(1, "text", None, "plain", Some("plain"));
        add(2, "text", Some("html"), "<b>bold</b>", Some("bold"));
        add(3, "text", Some("rtf"), "{\\rtf1 rich}", None);
        add(4, "image", None, "abc.png", None);
        add(5, "files", None, "C:\\a\nC:\\b", None);
        add(6, "image", None, "../../../db/clipboard.db", None);
        add(7, "image", None, "gone.png", None);
        db.execute_batch(
            "UPDATE clipboard_items SET group_id = 'g1', source_app_id = 'C:\\Program Files\\Word.EXE',
                 note = 'a note', is_favorite = 1, updated_at = '2025-02-02T00:00:00.000000000Z' WHERE id = '1'",
        )
        .unwrap();

        let homes = Homes { local: Some(folder.path().to_owned()), ..Homes::default() };
        let found = find(&homes);
        assert_eq!(found.len(), 1, "{app}");
        assert_eq!((found[0].app, found[0].clips, found[0].folders), (app, 7, 1));
        assert_eq!(found[0].newest, time::parse_stamp("2025-01-02T03:04:07.5Z"));

        let mut store = Store::in_memory().unwrap();
        let outcome = bring(&mut store, &mut *recognise(&found[0].path).unwrap());
        assert_eq!((outcome.added, outcome.skipped.broken), (5, 2));
        let (plain, in_folder) = find_text(&store, "plain");
        assert_eq!((&*in_folder, plain.note.as_deref(), plain.row.pinned), ("İş", Some("a note"), true));
        assert_eq!(plain.row.copied_at, time::parse_stamp("2025-01-02T03:04:01.5Z").unwrap());
        assert_eq!(plain.row.used_at, time::parse_stamp("2025-02-02T00:00:00Z").unwrap());
        assert_eq!(&*store.apps().unwrap()[0].key, "c:\\program files\\word.exe");
        assert!(find_text(&store, "bold").0.row.rich && find_text(&store, "rich").0.row.rich);
        assert_eq!(store.counts().unwrap().kinds[Kind::Image as usize], 1);

        // The data can be somewhere else, and the first place then holds only a note.
        let moved = folder.path().join("moved");
        drop(db);
        fs::rename(&root, &moved).unwrap();
        assert!(find(&homes).is_empty());
        fs::create_dir(&root).unwrap();
        let note = serde_json::json!({ "version": 1, "environment": "prod", "dataDir": moved });
        fs::write(root.join("storage.json"), note.to_string()).unwrap();
        assert_eq!(find(&homes)[0].path, moved.join("db").join("clipboard.db"));
    }
}

#[test]
fn copyq_hands_over_everything() {
    let folder = Folder::new();
    let (config, local) = (folder.path().join("config"), folder.path().join("local"));
    let tabs = config.join("copyq");
    let hash = "0123456789abcdef";
    let items = local.join("copyq/copyq/items").join(hash).join(hash).join(hash);
    fs::create_dir_all(&tabs).unwrap();
    fs::create_dir_all(&items).unwrap();
    let large = items.join(format!("{hash}.dat"));
    fs::write(&large, png(30, 20)).unwrap();
    fs::write(tabs.join("copyq.conf"), "[General]").unwrap();
    let write = |name: &str, tab: Writer| {
        let name = Transform::Base64Encode.apply(name).unwrap().replace('/', "-");
        let mut file = fs::File::create(tabs.join(format!("copyq_tab_{name}.dat"))).unwrap();
        std::io::Write::write_all(&mut file, &tab.0).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)).unwrap();
        tabs.join(format!("copyq_tab_{name}.dat"))
    };

    let main = Writer::tab(7)
        .item(&[
            ("4", false, b"cay"),
            ("4;charset=utf-8", false, "çay\r\n".as_bytes()),
            ("5", false, "<html><body><!--StartFragment--><b>çay</b><!--EndFragment--></body>".as_bytes()),
            ("1", false, b"A window"),
        ])
        .item(&[("4", true, copyq::tests::PACKED), ("2", false, b"a note"), ("3item-pinned", false, b"")])
        .item(&[
            ("0FILE:image/png", false, large.to_str().unwrap().as_bytes()),
            ("4", false, b"https://example.com/cat.png"),
        ])
        .item(&[("6", false, b"file:///home/a%20b\r\nfile:///home/c\r\n"), ("4", false, b"a b")])
        // What cannot come along: encrypted, unknown, gone.
        .item(&[("3encrypted", false, b"-----BEGIN PGP MESSAGE-----")])
        .item(&[("9x-some-program", false, b"stuff")])
        .item(&[("0FILE:4", false, b"/gone")]);
    let main = write("&clipboard", main);
    write(
        "&Work/Letters",
        Writer::tab(1).old_item(&[("text/plain", copyq::tests::PACKED), ("text/rtf", b"")]),
    );
    write("Old", Writer::tab(1).old_item(&[("text/html", copyq::tests::PACKED)]));
    write("Empty", Writer::tab(0));
    let plugin = |header: &str| Writer(Vec::new()).text(header).data(b"locked");
    write("Synchronized", plugin("CopyQ_itemsync_tab"));
    write("Encrypted", plugin("CopyQ_encrypted_tab v2"));
    write("Locked", Writer::tab(1).number(-3).number(6).data(b"locked"));

    let homes = Homes { config: Some(config), local: Some(local), ..Homes::default() };
    let found = find(&homes);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].app, found[0].clips, found[0].folders), (App::CopyQ, 9, 3));
    assert_eq!((&found[0].path, found[0].newest), (&tabs, Some(1_700_000_000_000)));

    let mut store = Store::in_memory().unwrap();
    let outcome = bring(&mut store, &mut *recognise(&tabs).unwrap());
    assert!(matches!(outcome.end, End::Finished));
    // The same text is in three tabs and stays one clip.
    assert_eq!((outcome.added, outcome.known, outcome.skipped.broken), (4, 2, 3));
    let (tea, in_folder) = find_text(&store, "çay\n");
    assert_eq!((&*in_folder, tea.row.copied_at, tea.row.pinned), ("", 1_700_000_000_000, false));
    assert_eq!(store.payload(tea.row.id, &Format::Html).unwrap().unwrap(), "<b>çay</b>".as_bytes());
    let (long, _) = find_text(&store, &"Çay ve simit. ".repeat(30));
    assert_eq!((long.row.pinned, long.note.as_deref()), (true, Some("a note")));
    let files = find_text(&store, "/home/a b\n/home/c").0;
    assert_eq!((files.row.kind, files.row.copied_at), (Kind::Files, 1_699_999_999_997));
    let image = everything(&store).into_iter().find(|(clip, _)| clip.row.kind == Kind::Image).unwrap().0;
    assert_eq!(image.row.image, Some((30, 20)));
    let groups = store.groups().unwrap();
    let mut names: Vec<String> = groups.iter().map(|group| path(&store, Some(group.id))).collect();
    names.sort();
    assert_eq!(names, ["Empty", "Old", "Work", "Work/Letters"]);

    // One tab alone, and the command.
    let mut store = Store::in_memory().unwrap();
    assert_eq!(bring(&mut store, &mut *recognise(&main).unwrap()).added, 4);
    let mut store = Store::in_memory().unwrap();
    let settings = settings::Capture::default();
    let outcome = command::import(&mut store, "copyq", &homes, &settings, &mut |_| {}).unwrap();
    assert_eq!(outcome.added, 4);
}

/// A database with the tables Core Data makes for Maccy 2.
struct MaccyDb(Connection);

impl MaccyDb {
    fn new(path: &Path) -> MaccyDb {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let conn = Connection::open(path).unwrap();
        conn.pragma_update(None, "journal_mode", "WAL").unwrap();
        conn.execute_batch(
            "CREATE TABLE Z_PRIMARYKEY (Z_ENT INTEGER PRIMARY KEY, Z_NAME VARCHAR, Z_SUPER INTEGER,
                 Z_MAX INTEGER);
             CREATE TABLE Z_METADATA (Z_VERSION INTEGER PRIMARY KEY, Z_UUID VARCHAR(255), Z_PLIST BLOB);
             CREATE TABLE ZHISTORYITEM (Z_PK INTEGER PRIMARY KEY, Z_ENT INTEGER, Z_OPT INTEGER,
                 ZNUMBEROFCOPIES INTEGER, ZFIRSTCOPIEDAT TIMESTAMP, ZLASTCOPIEDAT TIMESTAMP,
                 ZAPPLICATION VARCHAR, ZPIN VARCHAR, ZTITLE VARCHAR);
             CREATE TABLE ZHISTORYITEMCONTENT (Z_PK INTEGER PRIMARY KEY, Z_ENT INTEGER, Z_OPT INTEGER,
                 ZITEM INTEGER, ZTYPE VARCHAR, ZVALUE BLOB);
             CREATE INDEX ZHISTORYITEMCONTENT_ZITEM_INDEX ON ZHISTORYITEMCONTENT (ZITEM);",
        )
        .unwrap();
        MaccyDb(conn)
    }

    /// `at` is in seconds since 2001.
    fn clip(&self, at: f64, pin: Option<&str>, title: &str, formats: &[(&str, &[u8])]) -> i64 {
        self.0
            .execute(
                "INSERT INTO ZHISTORYITEM (Z_ENT, Z_OPT, ZNUMBEROFCOPIES, ZFIRSTCOPIEDAT, ZLASTCOPIEDAT,
                     ZAPPLICATION, ZPIN, ZTITLE)
                 VALUES (1, 1, 1, ?1, ?1 + 60, 'com.apple.Safari', ?2, ?3)",
                params![at, pin, title],
            )
            .unwrap();
        let clip = self.0.last_insert_rowid();
        for (kind, data) in formats {
            self.0
                .execute(
                    "INSERT INTO ZHISTORYITEMCONTENT (Z_ENT, Z_OPT, ZITEM, ZTYPE, ZVALUE)
                     VALUES (2, 1, ?, ?, ?)",
                    params![clip, kind, data],
                )
                .unwrap();
        }
        clip
    }
}

#[test]
fn maccy_hands_over_everything() {
    const TEXT: &str = "public.utf8-plain-text";
    const FILE: &str = "public.file-url";
    let folder = Folder::new();
    let sandbox = "Library/Containers/org.p0deje.Maccy/Data/Library/Application Support/Maccy/Storage.sqlite";
    let place = folder.path().join(sandbox);
    let db = MaccyDb::new(&place);
    let html = "<meta charset='utf-8'><b>çay</b>";
    db.clip(
        700_000_000.5,
        None,
        "çay",
        &[(TEXT, "çay".as_bytes()), ("public.html", html.as_bytes()), ("public.rtf", b"{\\rtf1 cay}")],
    );
    db.clip(700_000_100.0, Some("b"), "My name", &[(TEXT, b"Jane Doe")]);
    // Only what the text begins with, and a pin without a key.
    db.clip(700_000_200.0, Some(""), "Dear all,\u{23ce}this", &[(TEXT, b"Dear all,\nthis is it")]);
    db.clip(
        700_000_300.0,
        None,
        "",
        &[("public.tiff", b"II*\0"), ("public.png", &png(20, 10)), (TEXT, b"https://example.com/a.png")],
    );
    let files: [(&str, &[u8]); 3] =
        [(FILE, b"file:///Users/a%20b"), (FILE, b"file:///Users/c"), (TEXT, b"a b")];
    db.clip(700_000_400.0, None, "file:///Users/a b", &files);
    let phone: [(&str, &[u8]); 3] =
        [("com.apple.is-remote-clipboard", b""), (FILE, b"file:///tmp/x.txt"), (TEXT, b"from the phone")];
    db.clip(700_000_500.0, None, "from the phone", &phone);
    db.clip(700_000_600.0, None, "", &[("public.rtf", b"{\\rtf1 only rich}")]);
    // What cannot come along.
    db.clip(1.0, None, "", &[("public.png", b"damaged")]);
    db.clip(1.0, None, "", &[("com.example.other", b"stuff"), (FILE, b"file:///.file/id=1.2")]);
    let empty = db.clip(1.0, None, "", &[]);
    db.0.execute("INSERT INTO ZHISTORYITEMCONTENT (ZITEM, ZTYPE, ZVALUE) VALUES (?, ?, NULL)", (empty, TEXT))
        .unwrap();
    // Left over from a clip that is gone.
    db.0.execute("INSERT INTO ZHISTORYITEMCONTENT (ZTYPE, ZVALUE) VALUES (?, x'61')", [TEXT]).unwrap();

    let homes = Homes { home: Some(folder.path().to_owned()), ..Homes::default() };
    let found = find(&homes);
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].app, found[0].clips, found[0].folders), (App::Maccy, 10, 0));
    assert_eq!((&found[0].path, found[0].newest), (&place, Some(1_678_307_860_000)));

    let mut store = Store::in_memory().unwrap();
    let outcome = bring(&mut store, &mut *recognise(&place).unwrap());
    assert!(matches!(outcome.end, End::Finished));
    assert_eq!((outcome.added, outcome.skipped), (7, Skipped { broken: 3, ..Skipped::default() }));
    let tea = find_text(&store, "çay").0;
    assert_eq!((tea.row.copied_at, tea.row.used_at), (1_678_307_200_500, 1_678_307_260_500));
    assert_eq!((tea.row.pinned, tea.row.title.as_deref()), (false, None));
    assert_eq!(store.payload(tea.row.id, &Format::Html).unwrap().unwrap(), html.as_bytes());
    assert_eq!(store.payload(tea.row.id, &Format::Rtf).unwrap().unwrap(), b"{\\rtf1 cay}");
    let app = &store.apps().unwrap()[0];
    assert_eq!((&*app.key, &*app.name), ("com.apple.Safari", "Safari"));
    let jane = find_text(&store, "Jane Doe").0;
    assert_eq!((jane.row.pinned, jane.row.title.as_deref()), (true, Some("My name")));
    let letter = find_text(&store, "Dear all,\nthis is it").0;
    assert_eq!((letter.row.pinned, letter.row.title.as_deref()), (true, None));
    assert_eq!(find_text(&store, "/Users/a b\n/Users/c").0.row.kind, Kind::Files);
    assert_eq!(find_text(&store, "from the phone").0.row.kind, Kind::Text);
    assert!(find_text(&store, "only rich").0.row.rich);
    let image = everything(&store).into_iter().find(|(clip, _)| clip.row.kind == Kind::Image).unwrap().0;
    assert_eq!(image.row.image, Some((20, 10)));
}

#[test]
fn a_folder_with_files_becomes_folders_with_clips() {
    let folder = Folder::new();
    let write = |name: &str, data: &[u8]| {
        let path = folder.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut file = fs::File::create(&path).unwrap();
        std::io::Write::write_all(&mut file, data).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)).unwrap();
    };
    write("Hello world.txt", b"Hello, world! And more.");
    write("Recipe.md", "\u{feff}# Çay\r\n".as_bytes());
    write("Work/Mail/greeting.html", b"<p>Dear <b>all</b></p>");
    write("Work/letter.RTF", b"{\\rtf1 Yours}");
    write("Pictures/cat.jpg", &{
        let mut jpg = std::io::Cursor::new(Vec::new());
        image::load_from_memory(&png(16, 8))
            .unwrap()
            .into_rgb8()
            .write_to(&mut jpg, image::ImageFormat::Jpeg)
            .unwrap();
        jpg.into_inner()
    });
    write("Site.url", b"[InternetShortcut]\r\nURL=https://example.com/a\r\n");
    write("Pictures/broken.png", b"no picture");
    write("program.exe", b"MZ");
    write(".hidden/secret.txt", b"no");

    let mut source = recognise(folder.path()).unwrap();
    let found = source.found().unwrap();
    assert_eq!((found.app, found.clips, found.folders), (App::Folder, 7, 3));
    assert_eq!(found.newest, Some(1_700_000_000_000));

    let mut store = Store::in_memory().unwrap();
    let outcome = bring(&mut store, &mut *source);
    assert_eq!((outcome.added, outcome.skipped.broken), (6, 1));
    assert_eq!(find_text(&store, "Hello, world! And more.").0.row.title, None);
    assert_eq!(find_text(&store, "# Çay\n").0.row.title.as_deref(), Some("Recipe"));
    let (greeting, in_folder) = find_text(&store, "Dear all");
    assert_eq!(
        (&*in_folder, greeting.row.title.as_deref(), greeting.row.rich),
        ("Work/Mail", Some("greeting"), true)
    );
    assert_eq!(find_text(&store, "Yours").1, "Work");
    assert_eq!(find_text(&store, "https://example.com/a").0.row.kind, Kind::Link);
    let cat = everything(&store).into_iter().find(|(clip, _)| clip.row.kind == Kind::Image).unwrap();
    assert_eq!(
        (&*cat.1, cat.0.row.title.as_deref(), cat.0.row.image),
        ("Pictures", Some("cat"), Some((16, 8)))
    );
    assert_eq!(cat.0.row.copied_at, 1_700_000_000_000);
}

#[test]
fn what_is_not_known_is_refused() {
    let folder = Folder::new();
    let path = folder.path().join("x");
    fs::write(&path, "nothing").unwrap();
    assert!(matches!(recognise(&path), Err(Error::Unknown(_))));
    fs::write(&path, b"PK\x03\x04 broken").unwrap();
    assert!(recognise(&path).is_err());
    let other = folder.path().join("other.db");
    Connection::open(&other).unwrap().execute_batch("CREATE TABLE a (x)").unwrap();
    assert!(matches!(recognise(&other), Err(Error::Unknown(_))));
    let empty = folder.path().join("empty");
    fs::create_dir(&empty).unwrap();
    assert!(matches!(recognise(&empty), Err(Error::Unknown(_))));
    assert!(recognise(&folder.path().join("missing")).is_err());
}

/// A store with something of everything Copyard can keep.
fn full(folder: &Path) -> Store {
    let mut store = Store::open(folder).unwrap();
    let mut add = |payloads: Vec<Payload>, at: Millis| {
        let source = Some(SourceApp { key: "c:\\word.exe".into(), name: "Word".into() });
        let source_url = (at % 2 == 0).then(|| format!("https://example.com/{at}"));
        let capture = Capture { payloads, source, source_url, at };
        match store.ingest(&capture, &settings::Capture::default()).unwrap() {
            crate::store::Ingested::Added(row) => row.id,
            other => panic!("{other:?}"),
        }
    };
    let html = |text: &str| Payload::new(Format::Html, text.as_bytes());
    let clips: Vec<ClipId> = vec![
        add(vec![Payload::text("Çay, simit\n\"quoted\"\t\u{1}")], 1_000),
        add(
            vec![
                html("<b>rich</b>"),
                Payload::text("rich"),
                Payload::new(Format::Rtf, &b"{\\rtf1 rich}"[..]),
            ],
            2_001,
        ),
        add(vec![Payload::new(Format::Png, png(300, 200))], 3_000),
        add(vec![Payload::new(Format::Png, png(310, 200))], 3_500),
        add(vec![Payload::new(Format::Files, &b"C:\\a.txt\nC:\\con"[..]), Payload::text("a.txt")], 4_000),
        add(vec![Payload::text(TOKEN)], 5_000),
        add(vec![Payload::text(&"a very long text ".repeat(20_000))], 6_000),
        add(
            vec![
                Payload::text("odd"),
                Payload::new(Format::Other("application/x-odd".into()), vec![0, 255, 7]),
            ],
            7_000,
        ),
        add(
            vec![
                Payload::text("html that looks wrapped"),
                html("<!doctype html><meta charset=\"utf-8\">\n<i>x</i>"),
            ],
            8_000,
        ),
    ];
    let work = store.add_group("Work: a/b?", GroupColor::Pink, None).unwrap();
    let inner = store.add_group("İç", GroupColor::Teal, Some(work)).unwrap();
    store.add_group("Empty", GroupColor::Red, None).unwrap();
    store.set_group_auto(inner, true).unwrap();
    store.add_rule(inner, &Condition::Site("example.com".into())).unwrap();
    store.add_rule(work, &Condition::Kind(Kind::Image)).unwrap();
    store.set_group(&clips[1..3], Some(inner)).unwrap();
    store.set_group(&clips[4..5], Some(work)).unwrap();
    store.set_title(clips[2], "CON").unwrap();
    store.set_title(clips[1], "Same name").unwrap();
    store.set_title(clips[7], "Same name").unwrap();
    store.set_note(clips[0], "why\nit is here").unwrap();
    store.set_pinned(&clips[..2], true).unwrap();
    store.set_image_text(clips[2], "words in the picture").unwrap();
    store.set_image_text(clips[3], "").unwrap();
    store.touch(clips[0], 90_000).unwrap();
    store
}

/// Compares everything but the numbers of clips, folders and apps.
fn assert_same(left: &Store, right: &Store) {
    let (one, other) = (everything(left), everything(right));
    assert_eq!(one.len(), other.len());
    let app = |store: &Store, id: Option<AppId>| {
        store.apps().unwrap().into_iter().find(|app| Some(app.id) == id).map(|app| (app.key, app.name))
    };
    for ((a, a_folder), (b, b_folder)) in one.iter().zip(&other) {
        let mut row = b.row.clone();
        (row.id, row.group, row.app) = (a.row.id, a.row.group, a.row.app);
        assert_eq!((&a.row, a_folder), (&row, b_folder));
        assert_eq!((&a.text, &a.note, &a.source_url), (&b.text, &b.note, &b.source_url));
        assert_eq!(app(left, a.row.app), app(right, b.row.app));
        assert!(left.payloads(a.row.id).unwrap() == right.payloads(b.row.id).unwrap(), "{:?}", a.formats);
        assert_eq!(left.thumbnail(a.row.id).unwrap(), right.thumbnail(b.row.id).unwrap());
    }
    let folders = |store: &Store| {
        let rules = store.rules().unwrap();
        let of = |id: GroupId| {
            rules.iter().filter(|rule| rule.group == id).map(|rule| rule.when.clone()).collect::<Vec<_>>()
        };
        let groups = store.groups().unwrap();
        groups
            .iter()
            .map(|group| (path(store, Some(group.id)), group.color, group.auto, of(group.id)))
            .collect::<Vec<_>>()
    };
    assert_eq!(folders(left), folders(right));
}

const ALL: Export = Export { scope: Scope::All, secrets: true, offset_minutes: 180 };

fn save(store: &Store, path: &Path, options: &Export) -> Exported {
    export(store, path, options, &AtomicBool::new(false), &mut |_| {}).unwrap()
}

#[test]
fn an_export_comes_back_without_a_loss() {
    let folder = Folder::new();
    let store = full(&folder.path().join("a"));
    let zip = folder.path().join("Everything çay.zip");
    let exported = save(&store, &zip, &ALL);
    assert_eq!(
        exported,
        Exported { clips: 9, folders: 3, secrets: 0, broken: 0, bytes: zip.metadata().unwrap().len() }
    );

    let mut back = Store::open(&folder.path().join("b")).unwrap();
    let mut source = recognise(&zip).unwrap();
    let found = source.found().unwrap();
    assert_eq!((found.app, found.clips, found.folders, found.newest), (App::Copyard, 9, 3, Some(90_000)));
    let outcome = bring(&mut back, &mut *source);
    assert!(matches!(outcome.end, End::Finished));
    assert_eq!((outcome.added, outcome.known, outcome.skipped), (9, 0, Skipped::default()));
    assert_same(&store, &back);

    // The same after someone unpacked it.
    let dir = folder.path().join("unpacked");
    zip::ZipArchive::new(fs::File::open(&zip).unwrap()).unwrap().extract(&dir).unwrap();
    let mut back = Store::in_memory().unwrap();
    bring(&mut back, &mut *recognise(&dir).unwrap());
    assert_same(&store, &back);
}

#[test]
fn an_export_keeps_the_text_of_a_clip_that_lost_another_format() {
    let folder = Folder::new();
    let dir = folder.path().join("a");
    let mut store = Store::open(&dir).unwrap();
    let html = Payload::new(Format::Html, "<b>left</b>".repeat(20_000).into_bytes());
    let copied = Capture { payloads: vec![Payload::text("left"), html], ..Capture::text("", 1_000) };
    store.ingest(&copied, &settings::Capture::default()).unwrap();
    fs::remove_dir_all(dir.join("blobs")).unwrap();

    let zip = folder.path().join("a.zip");
    let exported = save(&store, &zip, &ALL);
    assert_eq!((exported.clips, exported.broken), (1, 0));
    let mut back = Store::in_memory().unwrap();
    let outcome = bring(&mut back, &mut *recognise(&zip).unwrap());
    assert_eq!((outcome.added, outcome.skipped.broken), (1, 0));
    find_text(&back, "left");
}

/// The files are written first and the list after them. In between, someone copies a text
/// again that has other formats now.
#[test]
fn an_export_knows_its_files_when_a_clip_changes_meanwhile() {
    let folder = Folder::new();
    let dir = folder.path().join("a");
    let mut store = Store::open(&dir).unwrap();
    let mut copy = |formatted: Option<Payload>, text: &str, at: Millis| {
        let payloads = formatted.into_iter().chain([Payload::text(text)]).collect();
        store.ingest(&Capture { payloads, ..Capture::text("", at) }, &settings::Capture::default()).unwrap();
    };
    copy(Some(Payload::new(Format::Rtf, &b"{\\rtf1 same}"[..])), "same", 0);
    // The progress is reported every 256 steps.
    for number in 1..256 {
        copy(None, &number.to_string(), number);
    }

    let zip = folder.path().join("a.zip");
    let reader = Store::open_reader(&dir).unwrap();
    export(&reader, &zip, &ALL, &AtomicBool::new(false), &mut |progress| {
        if progress.done == 128 {
            copy(Some(Payload::new(Format::Html, &b"<b>same</b>"[..])), "same", 1_000);
        }
    })
    .unwrap();
    let mut back = Store::in_memory().unwrap();
    bring(&mut back, &mut *recognise(&zip).unwrap());
    let same = find_text(&back, "same").0.row.id;
    assert_eq!(back.payloads(same).unwrap(), [Payload::text("same")]);
}

#[test]
fn an_export_can_be_read_without_copyard() {
    let folder = Folder::new();
    let zip = folder.path().join("a.zip");
    let store = full(&folder.path().join("a"));
    let exported = save(&store, &zip, &Export { secrets: false, ..ALL });
    assert_eq!((exported.clips, exported.secrets), (8, 1));

    let mut archive = zip::ZipArchive::new(fs::File::open(&zip).unwrap()).unwrap();
    let mut names: Vec<String> = archive.file_names().map(|name| name.unwrap().into_owned()).collect();
    names.sort();
    let expected = [
        "README.txt",
        "clips.jsonl",
        "copyard.json",
        "files/Image 310 x 200.png",
        "files/Same name.bin",
        "files/Work a b/a.txt.txt",
        "files/Work a b/İç/CON_.png",
        "files/Work a b/İç/Same name.html",
        "files/Work a b/İç/Same name.rtf",
        "files/html that looks wrapped.html",
    ];
    assert_eq!(names, expected);
    let mut read = |name: &str| {
        let mut data = Vec::new();
        std::io::Read::read_to_end(&mut archive.by_name(name).unwrap(), &mut data).unwrap();
        String::from_utf8_lossy(&data).into_owned()
    };
    let clips = read("clips.jsonl");
    assert_eq!(clips.lines().count(), 8);
    assert!(!clips.contains(TOKEN) && !read("README.txt").contains(TOKEN));
    let last: serde_json::Value = serde_json::from_str(clips.lines().last().unwrap()).unwrap();
    assert_eq!(
        (&last["kind"], &last["app"], &last["pinned"]),
        (&"text".into(), &"Word".into(), &true.into())
    );
    assert_eq!(
        (&last["copied"], &last["used"]),
        (&"1970-01-01T00:00:01.000Z".into(), &"1970-01-01T00:01:30.000Z".into())
    );
    assert!(read("files/Work a b/İç/Same name.html").ends_with("\n<b>rich</b>"));
    assert!(read("README.txt").contains("One clip that looks like a password was left out."));
}

#[test]
fn one_folder_can_leave_alone() {
    let folder = Folder::new();
    let store = full(&folder.path().join("a"));
    let zip = folder.path().join("a.zip");
    let exported = command::export(&store, &zip, Some("work: A/B?/iç"), true, 0, &mut |_| {});
    assert!(matches!(exported, Err(Error::NoFolder)), "the slash of its parent hides it");
    let exported = command::export(&store, &zip, Some("İç"), true, 0, &mut |_| {}).unwrap();
    assert_eq!((exported.clips, exported.folders), (2, 1));

    let mut back = Store::in_memory().unwrap();
    let from = zip.to_str().unwrap();
    let outcome =
        command::import(&mut back, from, &Homes::default(), &settings::Capture::default(), &mut |_| {})
            .unwrap();
    assert_eq!(outcome.added, 2);
    assert!(everything(&back).iter().all(|(_, folder)| folder == "İç"));
    let missing =
        command::import(&mut back, "ditto", &Homes::default(), &settings::Capture::default(), &mut |_| {});
    assert_eq!(missing.unwrap_err().to_string(), "Ditto was not found on this computer");
}

#[test]
fn stopping_an_export_leaves_the_old_file() {
    let folder = Folder::new();
    let store = full(&folder.path().join("a"));
    let zip = folder.path().join("a.zip");
    fs::write(&zip, "older").unwrap();
    let stopped = export(&store, &zip, &ALL, &AtomicBool::new(true), &mut |_| {});
    assert!(matches!(stopped, Err(Error::Stopped)));
    assert_eq!(fs::read(&zip).unwrap(), b"older");
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 2);
}

#[test]
fn a_damaged_or_foreign_export_does_no_harm() {
    let folder = Folder::new();
    let list = folder.path().join("clips.jsonl");
    let lines = [
        r#"{"text":"written by hand"}"#,
        "not json",
        "",
        r#"{"copied":"2025-01-01T00:00:00Z","formats":[{"type":"image/png","file":"../outside.png"}]}"#,
        r#"{"text":"kept","formats":[{"type":"text/plain"},{"type":"text/html","file":"files/gone.html"}],"new":1}"#,
    ];
    fs::write(&list, lines.join("\n")).unwrap();
    let mut store = Store::in_memory().unwrap();
    let outcome = bring(&mut store, &mut *recognise(folder.path()).unwrap());
    assert_eq!((outcome.added, outcome.skipped.broken), (2, 2));
    assert_eq!(find_text(&store, "written by hand").0.row.copied_at, NOW);
    fs::write(folder.path().join("copyard.json"), r#"{"version":2}"#).unwrap();
    assert!(matches!(recognise(folder.path()), Err(Error::TooNew)));
}

#[test]
fn an_import_reports_and_can_be_stopped() {
    let clips = |count: usize| Ready {
        app: App::WindowsHistory,
        clips: (0..count)
            .map(|number| Newcomer::new(Capture::text(&format!("clip {number}"), 1_000 + number as i64)))
            .collect(),
    };
    let mut store = Store::in_memory().unwrap();
    let preparer = store.preparer(&settings::Capture::default());
    let stop = AtomicBool::new(false);
    let mut seen = Vec::new();
    let outcome = run(&mut clips(1_700), &mut (&mut store, NOW), &preparer, NOW, &stop, &mut |progress| {
        seen.push((progress.done, progress.total));
        stop.store(progress.done >= 1_000, std::sync::atomic::Ordering::Relaxed);
    })
    .unwrap();
    assert!(matches!(outcome.end, End::Stopped));
    assert_eq!(seen, [0, 200, 400, 600, 800, 1_000].map(|done| (done, 1_700)));
    assert_eq!((outcome.added, store.counts().unwrap().all), (1_000, 1_000));
    assert_eq!(&*store.imports().unwrap()[0].source, "Windows clipboard history");
}
