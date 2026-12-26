//! Invented clips for pictures of the interface. Nothing here comes from a real clipboard.

use std::{io::Cursor, sync::Arc};

use copyard_core::{
    Capture, ClipId, Format, GroupColor, GroupId, Payload, SourceApp, Store,
    settings::Capture as CaptureSettings,
    smart::{Piece, WordVectors},
    store::{Ingested, StoreError},
    time,
};

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;

/// A very small word list.
pub fn words() -> Arc<WordVectors> {
    Arc::new(WordVectors::from_bytes(word_list()).expect("it was just written"))
}

/// The file of [`words`]. The words of a line mean about the same.
pub fn word_list() -> Vec<u8> {
    const LINES: [(&[&str], [f32; 4]); 3] = [
        (&["fabric", "textile", "linen", "kumaş"], [1., 1., 1., 1.]),
        (&["groceries", "shopping", "eggs", "lemons"], [1., -1., 1., -1.]),
        (&["invoice", "bill", "payment", "fatura"], [1., 1., -1., -1.]),
    ];
    let mut rows = Vec::new();
    for (words, direction) in LINES {
        for (place, word) in words.iter().enumerate() {
            let mut vector = direction;
            vector[place] *= 0.8;
            rows.push((*word, vector));
        }
    }
    let pieces: Vec<_> = rows.iter().map(|(text, vector)| Piece { text, inside: false, vector }).collect();
    WordVectors::encode(&pieces).expect("the list has words and numbers")
}

struct Source {
    name: &'static str,
    icon: &'static [u8],
}

impl Source {
    fn app(&self) -> SourceApp {
        SourceApp { key: self.name.to_lowercase(), name: self.name.into() }
    }
}

macro_rules! source {
    ($constant:ident, $name:literal, $file:literal) => {
        const $constant: Source =
            Source { name: $name, icon: include_bytes!(concat!("../../assets/demo/", $file, ".png")) };
    };
}

source!(BROWSER, "Browser", "browser");
source!(CHAT, "Chat", "chat");
source!(DESIGN, "Design", "design");
source!(EDITOR, "Editor", "editor");
source!(FILES, "Files", "files");
source!(MAIL, "Mail", "mail");
source!(NOTES, "Notes", "notes");
source!(SHEETS, "Sheets", "sheets");
source!(TERMINAL, "Terminal", "terminal");

/// A message with a few things in it that someone will want on their own.
pub const MESSAGE: &str = "Hi Elif, the frames for order CY-118 are ready. The balance is €1,250.00, due by \
                           15 January 2027. If the courier should come earlier, call Can on +44 20 7946 0321 \
                           or write to can@example.com.";

/// Fills a store with a day of copying.
pub fn fill(store: &mut Store) -> Result<(), StoreError> {
    let mut demo = Demo { now: time::now(), store };
    let work = demo.store.add_group("Work", GroupColor::Blue, None)?;
    let recipes = demo.store.add_group("Recipes", GroupColor::Orange, None)?;
    let snippets = demo.store.add_group("Snippets", GroupColor::Violet, None)?;
    let invoices = demo.store.add_group("Invoices", GroupColor::Green, Some(work))?;

    demo.text(&CHAT, 10 * 24 * HOUR, "The coffee break moves to 10:30, someone bring bread", None)?;
    demo.text(
        &NOTES,
        9 * 24 * HOUR,
        "Iced lime tea\nBrew two bags for four minutes, add lime and honey, cool, pour over ice.",
        Some(recipes),
    )?;
    demo.text(&BROWSER, 6 * 24 * HOUR, "https://en.wikipedia.org/wiki/Sourdough", Some(recipes))?;
    demo.text(
        &MAIL,
        4 * 24 * HOUR,
        "Invoice 2026-118\nDue on 15 January, reference CY-118.",
        Some(invoices),
    )?;
    demo.text(&TERMINAL, 3 * 24 * HOUR, "git log --oneline --graph --decorate -20", Some(snippets))?;
    demo.text(&EDITOR, 2 * 24 * HOUR, "SELECT kind, COUNT(*) AS clips\nFROM clip\nWHERE deleted_at IS NULL\nGROUP BY kind\nORDER BY clips DESC;", Some(snippets))?;
    demo.text(&MAIL, 29 * HOUR, MESSAGE, None)?;
    let phone = demo.text(&CHAT, 28 * HOUR, "+1 (415) 555-0132", None)?;
    let email = demo.text(&MAIL, 27 * HOUR, "press@example.org", Some(work))?;
    demo.text(&BROWSER, 26 * HOUR, "https://docs.rs/gpui", Some(snippets))?;
    demo.text(&CHAT, 26 * HOUR - 20 * MINUTE, "https://example.com/spring/press-kit", None)?;
    demo.web_text(
        "https://en.wikipedia.org/wiki/Linen",
        25 * HOUR + 30 * MINUTE,
        "Linen is a textile made from the fibers of the flax plant.",
    )?;
    let note =
        demo.text(&NOTES, 25 * HOUR, "Oat milk, eggs, basil, lemons, sourdough, dark chocolate", None)?;
    demo.store.set_title(note, "Shopping")?;
    demo.files(
        6 * HOUR,
        &[
            "C:/Projects/Report/Q4 report.xlsx",
            "C:/Projects/Report/Budget 2027.xlsx",
            "C:/Projects/Report/Invoices.zip",
        ],
    )?;
    demo.text(&TERMINAL, 5 * HOUR, "k7#vQ2!mZp9$Lw4x", None)?;
    demo.text(
        &SHEETS,
        4 * HOUR,
        "Region\tQ3\tQ4\nNorth\t41,200\t47,950\nSouth\t38,700\t44,100\nWest\t52,300\t58,400",
        None,
    )?;
    let map = "https://www.openstreetmap.org/search?query=moda#map=17/40.98/29.02";
    let address = demo.web_text(map, 3 * HOUR, "Galata Tower, Bereketzade, İstanbul")?;
    demo.store.set_pinned(&[address], true)?;
    demo.text(&CHAT, 58 * MINUTE, "Can you send the revised quote before Thursday? The client wants to compare it with last year's numbers.", Some(work))?;
    let picture = demo.picture(41 * MINUTE)?;
    demo.store.set_image_text(picture, "Weekend hike")?;
    let color = demo.text(&DESIGN, 24 * MINUTE, "#0F7B5C", None)?;
    demo.store.set_pinned(&[color], true)?;
    demo.text(&EDITOR, 9 * MINUTE, "pub fn open(dir: &Path) -> Result<Store> {\n    let connection = Connection::open(dir.join(\"clips.db\"))?;\n    connection.pragma_update(None, \"journal_mode\", \"wal\")?;\n    migrate(&connection)?;\n    Ok(Store { connection })\n}", Some(snippets))?;
    demo.text(&BROWSER, 2 * MINUTE, "https://github.com/umutkocak/copyard", None)?;

    // Forms on web pages ask for these.
    demo.pasted(address, &BROWSER, &[1, 4, 9, 16, 25])?;
    demo.pasted(email, &BROWSER, &[1, 6, 13])?;
    demo.pasted(phone, &BROWSER, &[1])?;
    Ok(())
}

/// A clip that is not in a folder yet, though it is clear where it belongs.
pub fn add_recipe(store: &mut Store) -> Result<ClipId, StoreError> {
    let text = "Lentil soup\nRed lentils, an onion, a carrot and a spoon of cumin. Simmer for 25 minutes, \
                finish with lemon and mint butter.";
    Demo { now: time::now(), store }.text(&NOTES, 0, text, None)
}

struct Demo<'a> {
    now: i64,
    store: &'a mut Store,
}

impl Demo<'_> {
    fn text(
        &mut self,
        source: &Source,
        ago: i64,
        text: &str,
        group: Option<GroupId>,
    ) -> Result<ClipId, StoreError> {
        let clip = self.add(source, ago, vec![Payload::text(text)])?;
        self.store.set_group(&[clip], group)?;
        Ok(clip)
    }

    /// Pastes a clip into an app, once on each of these days before today.
    fn pasted(&mut self, clip: ClipId, into: &Source, days_ago: &[i64]) -> Result<(), StoreError> {
        for days in days_ago {
            self.store.note_pastes(&[clip], &into.app(), self.now - days * 24 * HOUR)?;
        }
        Ok(())
    }

    fn files(&mut self, ago: i64, paths: &[&str]) -> Result<ClipId, StoreError> {
        self.add(&FILES, ago, vec![Payload::new(Format::Files, paths.join("\n").as_bytes())])
    }

    fn picture(&mut self, ago: i64) -> Result<ClipId, StoreError> {
        self.add(&DESIGN, ago, vec![Payload::new(Format::Png, landscape(1280, 800))])
    }

    /// Something from a page in the browser.
    fn web_text(&mut self, page: &str, ago: i64, text: &str) -> Result<ClipId, StoreError> {
        self.add_from(&BROWSER, Some(page.to_owned()), ago, vec![Payload::text(text)])
    }

    fn add(&mut self, source: &Source, ago: i64, payloads: Vec<Payload>) -> Result<ClipId, StoreError> {
        self.add_from(source, None, ago, payloads)
    }

    fn add_from(
        &mut self,
        source: &Source,
        source_url: Option<String>,
        ago: i64,
        payloads: Vec<Payload>,
    ) -> Result<ClipId, StoreError> {
        let app = source.app();
        let capture = Capture { payloads, source: Some(app.clone()), source_url, at: self.now - ago };
        let stored = self.store.ingest(&capture, &CaptureSettings::default())?;
        if !self.store.has_app_icon(&app.key)? {
            self.store.set_app_icon(&app, source.icon)?;
        }
        match stored {
            Ingested::Added(row) | Ingested::Bumped(row) => Ok(row.id),
            Ingested::Skipped(_) => Err(StoreError::Missing),
        }
    }
}

/// Hills at dusk, drawn from a few waves, as a PNG.
fn landscape(width: u32, height: u32) -> Vec<u8> {
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t.clamp(0., 1.));
    let (top, middle, low) = ([46., 58., 120.], [236., 118., 116.], [255., 206., 128.]);
    let hills = [
        (0.58, 0.050, 2.3, 0.4, [150., 92., 138.]),
        (0.68, 0.060, 3.4, 1.9, [96., 66., 122.]),
        (0.79, 0.055, 2.7, 3.1, [52., 46., 92.]),
        (0.90, 0.045, 4.6, 0.9, [24., 28., 58.]),
    ];
    let image = image::RgbaImage::from_fn(width, height, |x, y| {
        let (u, v) = (x as f32 / width as f32, y as f32 / height as f32);
        let mut color = if v < 0.4 { mix(top, middle, v / 0.4) } else { mix(middle, low, (v - 0.4) / 0.28) };
        let distance = ((u - 0.66) * width as f32 / height as f32).hypot(v - 0.46);
        color = mix(color, [255., 244., 214.], ((0.075 - distance) * 160.).clamp(0., 1.));
        color = mix(color, [255., 226., 170.], (0.34 - distance).max(0.) * 0.9);
        for (base, size, waves, phase, tone) in hills {
            let ridge =
                base + size * ((u * waves + phase).sin() + 0.45 * (u * waves * 2.7 + phase * 2.).sin());
            let edge = ((v - ridge) * height as f32).clamp(0., 1.);
            color = mix(color, tone, edge);
        }
        image::Rgba([color[0] as u8, color[1] as u8, color[2] as u8, 255])
    });
    let mut png = Vec::new();
    // Writing to memory cannot fail.
    let _ = image.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png);
    png
}
