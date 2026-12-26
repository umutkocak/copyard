//! Fills a store with made-up clips and measures the requests that have to feel instant.
//!
//! `cargo run --release -p copyard-core --example bench -- 100000`
//!
//! With a folder behind the number the store is made there and stays, to measure the
//! commands of the program with it.

use std::{
    env, fs,
    path::Path,
    process,
    time::{Duration, Instant},
};

use copyard_core::{
    Capture, Kind, KindSet, Query, SourceApp, Store, StoreError,
    settings::{Capture as Settings, History},
};

const PAGE: usize = 80;
const RUNS: usize = 25;

fn main() -> Result<(), StoreError> {
    let clips = env::args().nth(1).and_then(|clips| clips.parse().ok()).unwrap_or(10_000).max(1);
    if let Some(dir) = env::args_os().nth(2) {
        return fill(&mut Store::open(Path::new(&dir))?, clips);
    }
    let dir = env::temp_dir().join(format!("copyard-bench-{}", process::id()));
    let result = measure(&dir, clips);
    fs::remove_dir_all(&dir)?;
    result
}

fn measure(dir: &Path, clips: usize) -> Result<(), StoreError> {
    let mut store = Store::open(dir)?;
    fill(&mut store, clips)?;

    let start = Instant::now();
    let reader = Store::open_reader(dir)?;
    print("open a reader", start.elapsed());
    let all = Query::default();
    time("first page", || reader.page(&all, 0, PAGE).map(drop))?;
    time("page in the middle", || reader.page(&all, clips / 2, PAGE).map(drop))?;
    let links = Query { kinds: KindSet::of(&[Kind::Link]), ..Query::default() };
    time("first page of links", || reader.page(&links, 0, PAGE).map(drop))?;
    time("numbers of the sidebar", || {
        reader.counts()?;
        reader.apps()?;
        reader.groups().map(drop)
    })?;

    println!();
    for (name, text) in [
        ("very common word", "invoice"),
        ("common word", "harbour"),
        ("two words", "invoice harbour"),
        ("rare word", "zeppelin"),
        ("two letters", "ha"),
        ("no hit", "xylophone"),
        ("word of common pieces", "conbercon"),
    ] {
        search(&reader, name, text)?;
    }

    println!();
    // Nobody finds this word, so the understood search and the close words come on top.
    let understood = Query { since: Some(clips as i64 / 2), until: Some(clips as i64 * 3 / 5), ..links };
    time("plain search, then understood", || {
        reader.page(&Query { text: "xylophone yesterday".to_owned(), ..Query::default() }, 0, PAGE)?;
        reader.page(&understood, 0, PAGE).map(drop)
    })?;
    for word in ["invocie", "harbuor", "zepelin", "fatrua", "tset", "xylophone", "xylophonist", "conberzon"] {
        let query = Query { text: word.to_owned(), ..Query::default() };
        let words = reader.close_to(&query)?.map(|close| close.words).unwrap_or_default();
        let words: Vec<String> = words.into_iter().map(|(word, _)| word).collect();
        time(&format!("close to {word}"), || reader.close_to(&query).map(drop))?;
        println!("    {}", words.join(", "));
    }
    let middle = reader.page(&all, clips / 2, 1)?.rows[0].id;
    time("place of a clip in the middle", || reader.place(middle).map(drop))?;

    println!();
    let limits =
        History { max_clips: 0, max_days: 0, max_bytes: 0, max_secret_minutes: 0, clear_on_quit: false };
    time("limits, nothing to remove", || store.prune(&limits, 0).map(drop))?;
    let start = Instant::now();
    let limits = History { max_clips: (clips as u32).saturating_sub(50), ..limits };
    let pruned = store.prune(&limits, 0)?;
    print(&format!("limits, {} clips removed", pruned.clips.len()), start.elapsed());
    Ok(())
}

fn fill(store: &mut Store, clips: usize) -> Result<(), StoreError> {
    let mut writer = Writer { state: 1 };
    let captures: Vec<Capture> = (0..clips).map(|number| writer.capture(number, clips)).collect();
    let bytes: usize = captures.iter().map(|capture| capture.payloads[0].data.len()).sum();
    println!("{clips} clips with {} bytes each on average\n", bytes / clips);

    let settings = Settings::default();
    let mut times = Vec::with_capacity(clips);
    for capture in &captures {
        let start = Instant::now();
        store.ingest(capture, &settings)?;
        times.push(start.elapsed());
    }
    print("all copies together", times.iter().sum());
    times.sort_unstable();
    print("one copy, median", times[clips / 2]);
    print("one copy, slowest of a hundred", times[clips * 99 / 100]);
    Ok(())
}

/// Every run is a new search, because the plain list in between makes the store forget the
/// last one.
fn search(reader: &Store, name: &str, text: &str) -> Result<(), StoreError> {
    let query = Query { text: text.to_owned(), ..Query::default() };
    let time = median(|| {
        reader.page(&Query::default(), 0, 1)?;
        timed(|| reader.page(&query, 0, PAGE).map(drop))
    })?;
    let total = reader.page(&query, 0, PAGE)?.total;
    println!("{name:<32}{:>9.2} ms   {total} hits", ms(time));
    Ok(())
}

fn time(name: &str, mut job: impl FnMut() -> Result<(), StoreError>) -> Result<(), StoreError> {
    print(name, median(|| timed(&mut job))?);
    Ok(())
}

fn median(mut run: impl FnMut() -> Result<Duration, StoreError>) -> Result<Duration, StoreError> {
    let mut times = (0..RUNS).map(|_| run()).collect::<Result<Vec<_>, _>>()?;
    times.sort_unstable();
    Ok(times[RUNS / 2])
}

fn timed(job: impl FnOnce() -> Result<(), StoreError>) -> Result<Duration, StoreError> {
    let start = Instant::now();
    job()?;
    Ok(start.elapsed())
}

fn print(name: &str, time: Duration) {
    println!("{name:<32}{:>9.2} ms", ms(time));
}

fn ms(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.
}

/// Makes up clips, the same ones in every run.
struct Writer {
    state: u64,
}

impl Writer {
    fn capture(&mut self, number: usize, clips: usize) -> Capture {
        let mut text = match self.number(10) {
            0 => self.words(400, '\n'),
            1..4 => self.words(100, ' '),
            _ => self.words(25, ' '),
        };
        if self.number(100) < 28 {
            text += "Invoice ";
        }
        if self.number(100) < 5 {
            text += "harbour ";
        }
        if number.is_multiple_of((clips / 20).max(1)) {
            text += "Zeppelin ";
        }
        text += &number.to_string();
        if number % 9 == 4 {
            text = format!("https://example.com/{}/{number}", self.word());
        }
        let mut capture = Capture::text(&text, number as i64);
        let app = self.number(12);
        capture.source = Some(SourceApp { key: format!("app{app}"), name: format!("App {app}") });
        capture
    }

    /// Up to `most` words.
    fn words(&mut self, most: usize, between: char) -> String {
        let count = 1 + self.number(most);
        let mut text = String::new();
        for _ in 0..count {
            text += &self.word();
            text.push(between);
        }
        text
    }

    /// One of about ten thousand words.
    fn word(&mut self) -> String {
        const PARTS: [&str; 22] = [
            "a", "ber", "con", "den", "el", "for", "ga", "hu", "in", "ka", "le", "mor", "ne", "o", "pra",
            "ri", "sa", "ter", "un", "ve", "wo", "yı",
        ];
        (0..3).map(|_| PARTS[self.number(PARTS.len())]).collect()
    }

    fn number(&mut self, below: usize) -> usize {
        self.state = self.state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (self.state >> 33) as usize % below
    }
}
