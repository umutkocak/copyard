//! Fills a store with made-up clips and pastes and measures the place for an app.
//!
//! `cargo run --release -p copyard-core --example bench_habits -- 20000 50000`

use std::{
    env, fs,
    path::Path,
    process,
    time::{Duration, Instant},
};

use copyard_core::{
    AppId, Capture, ClipId, Millis, Query, Scope, SourceApp, Store, StoreError,
    settings::Capture as Settings, store::Ingested, time,
};

const PAGE: usize = 80;
const RUNS: usize = 101;
const APPS: usize = 40;
const MINUTE: Millis = 60_000;

fn main() -> Result<(), StoreError> {
    let mut numbers = env::args().skip(1).filter_map(|number| number.parse().ok());
    let (clips, pastes) = (numbers.next().unwrap_or(20_000), numbers.next().unwrap_or(50_000));
    let dir = env::temp_dir().join(format!("copyard-bench-habits-{}", process::id()));
    let result = measure(&dir, clips, pastes);
    fs::remove_dir_all(&dir)?;
    result
}

fn measure(dir: &Path, clips: usize, pastes: usize) -> Result<(), StoreError> {
    println!("{clips} clips, {pastes} pastes into {APPS} apps\n");
    let mut store = Store::open(dir)?;
    let mut random = Random(1);
    let now = time::now();
    let ids = fill(&mut store, clips, now, &mut random)?;

    let mut times = Vec::with_capacity(pastes);
    for paste in 0..pastes {
        // Most pastes are of a few clips and into a few apps.
        let clip = ids[random.small(ids.len())];
        let into = app(random.small(APPS));
        // Spread over a year.
        let at = now - (pastes - paste) as Millis * (365 * 24 * 60 * MINUTE / pastes as Millis);
        times.push(timed(|| store.note_pastes(&[clip], &into, at).map(drop))?);
    }
    times.sort_unstable();
    print("remember a paste, median", times[pastes / 2]);
    print("remember a paste, slowest of 100", times[pastes * 99 / 100]);

    let reader = Store::open_reader(dir)?;
    let front = reader.apps()?.into_iter().find(|front| *front.key == *app(0).key).map(|front| front.id);
    let front = front.unwrap_or(AppId(1));
    println!("{} clips are usual for the first app", reader.usual(front, now, usize::MAX)?.len());
    let place = Query { scope: Scope::For(front), ..Query::default() };
    println!("{} clips in its place\n", reader.page(&place, 0, 0)?.total);
    time_of("usual, 9 clips", || reader.usual(front, now, 9).map(drop))?;
    time_of("usual, 100 clips", || reader.usual(front, now, 100).map(drop))?;
    time_of("clips in the place, only the number", || reader.page(&place, 0, 0).map(drop))?;
    time_of("first page of the place", || reader.page(&place, 0, PAGE).map(drop))?;
    time_of("page in the middle of the place", || reader.page(&place, 400, PAGE).map(drop))?;
    time_of("first page of the history", || reader.page(&Query::default(), 0, PAGE).map(drop))?;
    let everywhere = Query { text: "clip 7".to_owned(), ..Query::default() };
    let copied = Query { app: Some(front), ..everywhere.clone() };
    let for_app = Query { scope: Scope::For(front), ..everywhere.clone() };
    for (name, search) in [
        ("search everywhere", everywhere),
        ("search in what was copied from it", copied),
        ("search in the place", for_app),
    ] {
        time_of(name, || {
            // The plain list in between makes the store forget the last search.
            reader.page(&Query::default(), 0, 1)?;
            reader.page(&search, 0, PAGE).map(drop)
        })?;
    }
    Ok(())
}

fn fill(
    store: &mut Store,
    clips: usize,
    now: Millis,
    random: &mut Random,
) -> Result<Vec<ClipId>, StoreError> {
    let settings = Settings::default();
    let mut ids = Vec::with_capacity(clips);
    for number in 0..clips {
        let at = now - (clips - number) as Millis * 10 * MINUTE;
        let text = format!("clip {number} with a few words that nobody has to read");
        let capture = Capture { source: Some(app(random.small(APPS))), ..Capture::text(&text, at) };
        if let Ingested::Added(row) = store.ingest(&capture, &settings)? {
            ids.push(row.id);
        }
    }
    Ok(ids)
}

fn app(number: usize) -> SourceApp {
    SourceApp { key: format!("app-{number}"), name: format!("App {number}") }
}

fn time_of(name: &str, mut job: impl FnMut() -> Result<(), StoreError>) -> Result<(), StoreError> {
    let mut times = (0..RUNS).map(|_| timed(&mut job)).collect::<Result<Vec<_>, _>>()?;
    times.sort_unstable();
    print(name, times[RUNS / 2]);
    Ok(())
}

fn timed(job: impl FnOnce() -> Result<(), StoreError>) -> Result<Duration, StoreError> {
    let start = Instant::now();
    job()?;
    Ok(start.elapsed())
}

fn print(name: &str, time: Duration) {
    println!("{name:<38}{:>9.3} ms", time.as_secs_f64() * 1000.);
}

/// The same numbers in every run.
struct Random(u64);

impl Random {
    /// A number below `limit`, small ones much more often.
    fn small(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let share = (self.0 >> 33) as f64 / (1_u64 << 31) as f64;
        (share.powi(3) * limit as f64) as usize
    }
}
