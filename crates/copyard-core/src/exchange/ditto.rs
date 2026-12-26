//! Ditto, the clipboard manager most people on Windows come from.
//!
//! `Main` has a row for every clip and for every folder, `Data` the formats of the clips.
//! Times are seconds since 1970.

use std::{
    collections::HashMap,
    ops::ControlFlow,
    path::{Path, PathBuf},
};

use rusqlite::{Connection, Row, types::ValueRef};

use super::{
    App, Error, Found, Homes, Item, Picture, Result, Source, formats,
    sqlite::{self, Foreign},
};
use crate::{
    Capture, Format, Payload,
    store::{NewFolder, Newcomer},
};

/// Larger formats are never read. Uncompressed, this is an image of 8,000 by 8,000 pixels.
const MAX_BYTES: i64 = 256 << 20;

/// What stands in the sticky columns of a clip that does not stay on top.
const NOT_STICKY: i64 = -2_147_483_647;

/// Folders are not nested deeper than this, unless the database goes in circles.
const MAX_DEPTH: usize = 32;

pub fn places(homes: &Homes) -> Vec<PathBuf> {
    let mut places: Vec<PathBuf> = homes.ditto.clone().into_iter().collect();
    places.extend(homes.roaming.iter().map(|dir| dir.join("Ditto").join("Ditto.db")));
    for name in ["Ditto_WindowsApp", "Ditto_ChocolateyApp"] {
        places.extend(homes.local.iter().map(|dir| dir.join(name).join("Ditto.db")));
    }
    places.dedup();
    places
}

pub fn is_one(conn: &Connection) -> bool {
    sqlite::has_columns(conn, "Main", &["lID", "lDate", "mText", "bIsGroup", "lParentID"])
        && sqlite::has_columns(conn, "Data", &["lParentID", "strClipBoardFormat", "ooData"])
}

pub struct Ditto {
    conn: Foreign,
    path: PathBuf,
}

impl Ditto {
    pub fn open(path: &Path) -> Result<Ditto> {
        let conn = sqlite::open(path)?;
        if !is_one(&conn) {
            return Err(Error::Unknown(path.to_owned()));
        }
        Ok(Ditto { conn, path: path.to_owned() })
    }

    /// The path of every folder by its number.
    fn paths(&self) -> Result<HashMap<i64, Vec<String>>> {
        let mut statement = self.conn.prepare("SELECT lID, lParentID, mText FROM Main WHERE bIsGroup = 1")?;
        let mut rows = statement.query([])?;
        let mut folders: HashMap<i64, (i64, String)> = HashMap::new();
        while let Some(row) = rows.next()? {
            let name = sqlite::text(row, "mText").unwrap_or_else(|| "Folder".to_owned());
            folders.insert(sqlite::number(row, "lID"), (sqlite::number(row, "lParentID"), one_line(&name)));
        }
        let path = |id: i64| {
            let mut path = Vec::new();
            let mut next = folders.get(&id);
            while let Some((parent, name)) = next.filter(|_| path.len() < MAX_DEPTH) {
                path.push(name.clone());
                next = folders.get(parent);
            }
            path.reverse();
            path
        };
        Ok(folders.keys().map(|id| (*id, path(*id))).collect())
    }

    fn formats(&self, id: i64) -> Result<Read> {
        let mut statement = self.conn.prepare_cached(
            "SELECT strClipBoardFormat AS name, length(ooData) > ?2 AS large,
                 CASE WHEN length(ooData) <= ?2 THEN ooData END AS data
             FROM Data WHERE lParentID = ?1 ORDER BY lID",
        )?;
        let mut rows = statement.query((id, MAX_BYTES))?;
        let mut read = Read::default();
        while let Some(row) = rows.next()? {
            read.large |= sqlite::number(row, "large") == 1;
            let (Some(name), Ok(ValueRef::Blob(data) | ValueRef::Text(data))) =
                (sqlite::text(row, "name"), row.get_ref("data"))
            else {
                continue;
            };
            read.add(&name, data);
        }
        Ok(read)
    }
}

/// The formats of one clip.
#[derive(Default)]
struct Read {
    payloads: Vec<Payload>,
    /// Only text in the old code page is there so far.
    narrow: Option<String>,
    bitmap: Option<Vec<u8>>,
    address: Option<String>,
    large: bool,
}

impl Read {
    fn add(&mut self, name: &str, data: &[u8]) {
        match name {
            "CF_UNICODETEXT" => self.payloads.push(Payload::text(&formats::wide_text(data))),
            "CF_TEXT" => {
                self.narrow = Some(formats::any_text(data.split(|byte| *byte == 0).next().unwrap_or(data)))
            }
            "CF_HDROP" => {
                let files =
                    formats::dropped_files(data).map(|paths| Payload::new(Format::Files, paths.into_bytes()));
                self.payloads.extend(files);
            }
            "CF_DIB" | "CF_DIBV5" => self.bitmap = Some(data.to_vec()),
            "PNG" if formats::is_png(data) => self.payloads.push(Payload::new(Format::Png, data)),
            "HTML Format" => {
                if let Some(html) = formats::html(data) {
                    self.payloads.push(Payload::new(Format::Html, html.fragment.into_bytes()));
                    self.address = html.address;
                }
            }
            "Rich Text Format" => self.payloads.push(Payload::new(Format::Rtf, formats::trim_zeros(data))),
            _ => {}
        }
    }

    fn has(&self, format: &Format) -> bool {
        self.payloads.iter().any(|payload| payload.format == *format)
    }

    fn finish(mut self, row: &Row<'_>, folder: Vec<String>) -> Item {
        if !self.has(&Format::Text)
            && let Some(text) = self.narrow.take()
        {
            self.payloads.push(Payload::text(&text));
        }
        let picture = self.bitmap.take().filter(|_| !self.has(&Format::Png)).map(Picture::Bitmap);
        if self.payloads.is_empty() && picture.is_none() {
            return if self.large { Item::TooLarge } else { Item::Broken };
        }
        let copied = sqlite::time(sqlite::number(row, "lDate"));
        let stays = |column| !matches!(sqlite::number(row, column), 0 | NOT_STICKY);
        let clip = Newcomer {
            used_at: sqlite::time(sqlite::number(row, "lastPasteDate")),
            title: sqlite::text(row, "QuickPasteText").map(|title| one_line(&title)),
            // Ditto keeps such clips when it removes old ones. Here a pin does that.
            pinned: sqlite::number(row, "lDontAutoDelete") > 0
                || stays("stickyClipOrder")
                || stays("stickyClipGroupOrder"),
            folder,
            ..Newcomer::new(Capture {
                payloads: self.payloads,
                source: None,
                source_url: self.address,
                at: copied.unwrap_or(0),
            })
        };
        Item::Clip(Box::new(clip), picture)
    }
}

impl Source for Ditto {
    fn found(&self) -> Result<Found> {
        let (clips, folders, newest) = self.conn.query_row(
            "SELECT ifnull(sum(bIsGroup IS NOT 1), 0), ifnull(sum(bIsGroup = 1), 0),
                 max(CASE WHEN bIsGroup IS NOT 1 THEN CAST(lDate AS INTEGER) END)
             FROM Main",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)? as u64,
                    row.get::<_, i64>(1)? as u64,
                    row.get::<_, Option<i64>>(2)?,
                ))
            },
        )?;
        let bytes = self.path.metadata().map_or(0, |file| file.len());
        let newest = newest.and_then(sqlite::time);
        Ok(Found { app: App::Ditto, path: self.path.clone(), clips, folders, newest, bytes })
    }

    fn folders(&mut self) -> Result<Vec<NewFolder>> {
        let mut paths: Vec<Vec<String>> = self.paths()?.into_values().collect();
        paths.sort();
        Ok(paths.into_iter().map(|path| NewFolder { path, ..NewFolder::default() }).collect())
    }

    fn clips(&mut self, take: &mut dyn FnMut(Item) -> ControlFlow<()>) -> Result<()> {
        let paths = self.paths()?;
        // One row at a time, so that a damaged one costs only itself and Ditto is not kept
        // from writing.
        let mut next = self
            .conn
            .prepare("SELECT * FROM Main WHERE lID > ? AND bIsGroup IS NOT 1 ORDER BY lID LIMIT 1")?;
        let mut last = i64::MIN;
        loop {
            let mut rows = next.query([last])?;
            let Some(row) = rows.next()? else { return Ok(()) };
            last = row.get("lID")?;
            let folder = paths.get(&sqlite::number(row, "lParentID")).cloned().unwrap_or_default();
            let item = match self.formats(last) {
                Ok(read) => read.finish(row, folder),
                Err(_) => Item::Broken,
            };
            if take(item).is_break() {
                return Ok(());
            }
        }
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
