//! Maccy on macOS, which keeps its clips with Core Data.
//!
//! Core Data puts a "Z" in front of the names of tables and columns. `ZHISTORYITEM` has a row
//! for every clip, `ZHISTORYITEMCONTENT` the formats, under the names macOS has for them.

use std::{
    fs,
    ops::ControlFlow,
    path::{Path, PathBuf},
};

use rusqlite::{Connection, Row, types::ValueRef};

use super::{
    App, Error, Found, Homes, Item, Result, Source, files,
    offer::Offer,
    sqlite::{self, Foreign},
};
use crate::{Capture, Millis, SourceApp, store::Newcomer};

/// Larger formats are never read.
const MAX_BYTES: i64 = 256 << 20;

/// Core Data counts the seconds from the beginning of 2001.
const START: f64 = 978_307_200.0;

/// Files the Finder copied can have such a path, which only holds a number.
const BY_NUMBER: &str = "/.file/id=";

pub fn places(homes: &Homes) -> Vec<PathBuf> {
    let store = |dir: PathBuf| dir.join("Maccy").join("Storage.sqlite");
    // It runs in a sandbox, and before there was one its data was where that of others is.
    let sandbox = "Library/Containers/org.p0deje.Maccy/Data/Library/Application Support";
    let places = [homes.home.as_ref().map(|home| home.join(sandbox)), homes.local.clone()];
    places.into_iter().flatten().map(store).collect()
}

pub fn is_one(conn: &Connection) -> bool {
    sqlite::has_columns(conn, "ZHISTORYITEM", &["Z_PK", "ZFIRSTCOPIEDAT", "ZLASTCOPIEDAT"])
        && sqlite::has_columns(conn, "ZHISTORYITEMCONTENT", &["Z_PK", "ZITEM", "ZTYPE", "ZVALUE"])
}

pub struct Maccy {
    conn: Foreign,
    path: PathBuf,
}

impl Maccy {
    pub fn open(path: &Path) -> Result<Maccy> {
        let conn = sqlite::open(path)?;
        if !is_one(&conn) {
            return Err(Error::Unknown(path.to_owned()));
        }
        Ok(Maccy { conn, path: path.to_owned() })
    }

    fn item(&self, id: i64, row: &Row<'_>) -> Result<Item> {
        let mut statement = self.conn.prepare_cached(
            "SELECT ZTYPE, length(ZVALUE) > ?2 AS large,
                 CASE WHEN length(ZVALUE) <= ?2 THEN ZVALUE END AS data
             FROM ZHISTORYITEMCONTENT WHERE ZITEM = ?1 ORDER BY Z_PK",
        )?;
        let mut rows = statement.query((id, MAX_BYTES))?;
        let (mut offer, mut is_large, mut is_from_a_phone) = (Offer::default(), false, false);
        while let Some(row) = rows.next()? {
            is_large |= sqlite::number(row, "large") == 1;
            let Some(kind) = sqlite::text(row, "ZTYPE") else { continue };
            is_from_a_phone |= kind == "com.apple.is-remote-clipboard";
            let Ok(ValueRef::Blob(data) | ValueRef::Text(data)) = row.get_ref("data") else { continue };
            match &*kind {
                "public.utf8-plain-text" => offer.add_text(data),
                "public.html" => offer.add_html(data),
                "public.rtf" => offer.add_rtf(data),
                "public.file-url" => offer.add_addresses(&with_a_name(data)),
                "public.png" | "public.jpeg" | "public.tiff" | "public.heic" => {
                    offer.add_image(&kind["public.".len()..], data.to_vec());
                }
                _ => {}
            }
        }
        // Next to its content, such a copy also has a file, which macOS removes soon.
        if is_from_a_phone && offer.has_content() {
            offer.forget_files();
        }

        let pinned = !matches!(row.get_ref("ZPIN"), Ok(ValueRef::Null) | Err(_));
        let title = title(row, &offer).filter(|_| pinned);
        let Some((payloads, picture)) = offer.choose() else {
            return Ok(if is_large { Item::TooLarge } else { Item::Broken });
        };
        let source = sqlite::text(row, "ZAPPLICATION").map(|id| {
            // Its real name arrives with the next copy from it.
            let name = id.rsplit('.').next().unwrap_or(&id).to_owned();
            SourceApp { key: id, name }
        });
        let at = time(row, "ZFIRSTCOPIEDAT").unwrap_or(0);
        let clip = Newcomer {
            used_at: time(row, "ZLASTCOPIEDAT"),
            title,
            pinned,
            ..Newcomer::new(Capture { payloads, source, source_url: None, at })
        };
        Ok(Item::Clip(Box::new(clip), picture))
    }
}

/// The name of a pinned clip. Maccy starts with how the text begins, and its user can write
/// something else.
fn title(row: &Row<'_>, offer: &Offer) -> Option<String> {
    let title = sqlite::text(row, "ZTITLE")?;
    let text = offer.text().filter(|_| !offer.has_files())?;
    // Older versions left out the middle.
    let start = title.split("...").next().unwrap_or(&title);
    (!files::is_start(start, text)).then_some(title)
}

/// The address of a file with its path. macOS can tell which file a number stands for, as
/// long as it is there.
fn with_a_name(address: &[u8]) -> Vec<u8> {
    let number = address.strip_prefix(b"file://").filter(|path| path.starts_with(BY_NUMBER.as_bytes()));
    let Some(number) = number else { return address.to_vec() };
    let path = fs::canonicalize(&*String::from_utf8_lossy(number)).unwrap_or_default();
    if path.as_os_str().is_empty() || path.starts_with("/.file") {
        return Vec::new();
    }
    format!("file://{}", path.to_string_lossy().replace('%', "%25")).into_bytes()
}

fn time(row: &Row<'_>, column: &str) -> Option<Millis> {
    let seconds = match row.get_ref(column).ok()? {
        ValueRef::Real(seconds) => seconds,
        ValueRef::Integer(seconds) => seconds as f64,
        _ => return None,
    };
    Some(((seconds + START) * 1000.0).round() as Millis).filter(|at| *at > 0)
}

impl Source for Maccy {
    fn found(&self) -> Result<Found> {
        let clips: i64 = self.conn.query_row("SELECT count(*) FROM ZHISTORYITEM", [], |row| row.get(0))?;
        let newest =
            self.conn.query_row("SELECT max(ZLASTCOPIEDAT) AS newest FROM ZHISTORYITEM", [], |row| {
                Ok(time(row, "newest"))
            })?;
        let bytes = self.path.metadata().map_or(0, |file| file.len());
        Ok(Found { app: App::Maccy, path: self.path.clone(), clips: clips as u64, folders: 0, newest, bytes })
    }

    fn clips(&mut self, take: &mut dyn FnMut(Item) -> ControlFlow<()>) -> Result<()> {
        // One row at a time, so that a damaged one costs only itself.
        let mut next =
            self.conn.prepare("SELECT * FROM ZHISTORYITEM WHERE Z_PK > ? ORDER BY Z_PK LIMIT 1")?;
        let mut last = i64::MIN;
        loop {
            let mut rows = next.query([last])?;
            let Some(row) = rows.next()? else { return Ok(()) };
            last = row.get("Z_PK")?;
            if take(self.item(last, row).unwrap_or(Item::Broken)).is_break() {
                return Ok(());
            }
        }
    }
}
