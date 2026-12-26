//! Measures an import of many invented Ditto clips and their export.
//!
//! `cargo run --release -p copyard-core --example exchange -- 100000`

use std::{env, error::Error, fs, sync::atomic::AtomicBool, time::Instant};

use copyard_core::{
    Scope, Store,
    exchange::{self, Export},
    settings, time,
};
use rusqlite::{Connection, params};

const WORDS: [&str; 24] = [
    "invoice",
    "garden",
    "kahve",
    "şeker",
    "release",
    "meeting",
    "window",
    "clipboard",
    "river",
    "summer",
    "train",
    "yarın",
    "budget",
    "photo",
    "letter",
    "server",
    "kitap",
    "address",
    "music",
    "ticket",
    "paper",
    "bridge",
    "cloud",
    "lemon",
];

fn words(seed: usize, count: usize) -> String {
    let mut state = seed as u64 * 6_364_136_223_846_793_005 + 1;
    let mut text = format!("{seed}");
    for _ in 0..count {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        text.push(' ');
        text.push_str(WORDS[(state >> 40) as usize % WORDS.len()]);
    }
    text
}

fn invent(path: &std::path::Path, count: usize) -> Result<(), Box<dyn Error>> {
    let mut conn = Connection::open(path)?;
    conn.execute_batch(
        "CREATE TABLE Main (lID INTEGER PRIMARY KEY AUTOINCREMENT, lDate INTEGER, mText TEXT, bIsGroup INTEGER,
             lParentID INTEGER, lDontAutoDelete INTEGER, QuickPasteText TEXT, lastPasteDate INTEGER,
             stickyClipOrder REAL, stickyClipGroupOrder REAL);
         CREATE TABLE Data (lID INTEGER PRIMARY KEY AUTOINCREMENT, lParentID INTEGER, strClipBoardFormat TEXT,
             ooData BLOB);
         CREATE INDEX Data_ParentId_Format ON Data (lParentID, strClipBoardFormat);",
    )?;
    let transaction = conn.transaction()?;
    for folder in 0..12 {
        transaction.execute(
            "INSERT INTO Main (lDate, mText, bIsGroup, lParentID) VALUES (1, ?, 1, -1)",
            [format!("Folder {folder}")],
        )?;
    }
    for number in 0..count {
        let text = words(number, if number % 50 == 0 { 600 } else { 5 + number % 40 });
        transaction.execute(
            "INSERT INTO Main (lDate, mText, bIsGroup, lParentID) VALUES (?, ?, 0, ?)",
            params![
                1_600_000_000 + number as i64 * 60,
                text.chars().take(20).collect::<String>(),
                if number % 10 == 0 { number as i64 % 12 + 1 } else { -1 }
            ],
        )?;
        let id = transaction.last_insert_rowid();
        let mut data = transaction
            .prepare_cached("INSERT INTO Data (lParentID, strClipBoardFormat, ooData) VALUES (?, ?, ?)")?;
        let wide: Vec<u8> = text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect();
        data.execute(params![id, "CF_UNICODETEXT", wide])?;
        if number % 3 == 0 {
            let html =
                format!("Version:0.9\r\n<html><!--StartFragment--><p>{text}</p><!--EndFragment--></html>");
            data.execute(params![id, "HTML Format", html.as_bytes()])?;
        }
    }
    transaction.commit()?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let count = env::args().nth(1).and_then(|count| count.parse().ok()).unwrap_or(100_000);
    let dir = env::temp_dir().join(format!("copyard-exchange-{}", std::process::id()));
    fs::create_dir_all(&dir)?;
    let result = measure(&dir, count);
    fs::remove_dir_all(&dir)?;
    result
}

fn measure(dir: &std::path::Path, count: usize) -> Result<(), Box<dyn Error>> {
    let (from, to, back) = (dir.join("Ditto.db"), dir.join("clips.zip"), dir.join("back"));
    invent(&from, count)?;
    let megabytes = |bytes: u64| bytes / (1 << 20);
    println!("{count} clips in a database of {} MB", megabytes(from.metadata()?.len()));

    let mut store = Store::open(&dir.join("store"))?;
    let (stop, settings, now) = (AtomicBool::new(false), settings::Capture::default(), time::now());
    let start = Instant::now();
    let found = exchange::recognise(&from)?.found()?;
    println!("a look at it: {:?}, {} clips", start.elapsed(), found.clips);

    let preparer = store.preparer(&settings);
    let (start, mut last, mut longest) = (Instant::now(), Instant::now(), Default::default());
    let mut source = exchange::recognise(&from)?;
    let outcome = exchange::run(&mut *source, &mut (&mut store, now), &preparer, now, &stop, &mut |_| {
        longest = last.elapsed().max(longest);
        last = Instant::now();
    })?;
    println!(
        "import: {:.1?}, {} new, longest batch {longest:?}, {:?}",
        start.elapsed(),
        outcome.added,
        outcome.end
    );

    let start = Instant::now();
    let export = Export { scope: Scope::All, secrets: true, offset_minutes: 0 };
    let exported = exchange::export(&store, &to, &export, &stop, &mut |_| {})?;
    println!("export: {:.1?}, {} clips, {} MB", start.elapsed(), exported.clips, megabytes(exported.bytes));

    let mut other = Store::open(&back)?;
    let preparer = other.preparer(&settings);
    let start = Instant::now();
    let mut source = exchange::recognise(&to)?;
    let outcome = exchange::run(&mut *source, &mut (&mut other, now), &preparer, now, &stop, &mut |_| {})?;
    println!("and back: {:.1?}, {} new", start.elapsed(), outcome.added);

    let start = Instant::now();
    other.remove_import(outcome.import, now)?;
    println!("undo: {:?}", start.elapsed());
    let start = Instant::now();
    other.purge_deleted(now + 1)?;
    println!("erase what was undone: {:.1?}", start.elapsed());
    Ok(())
}
