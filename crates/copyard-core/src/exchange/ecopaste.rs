//! EcoPaste since version 1.1 and KwikPaste, which began as a copy of it: the same tables in
//! the same places, only below another name.
//!
//! `content` is a text, HTML, RTF, a list of paths or the name of an image file. Times are
//! written out in UTC.

use std::{
    collections::HashMap,
    fs,
    ops::ControlFlow,
    path::{Path, PathBuf},
};

use rusqlite::{Connection, Row};
use serde::Deserialize;

use super::{
    App, Error, Found, Homes, Item, Result, Source, formats,
    sqlite::{self, Foreign},
};
use crate::{
    Capture, Format, Payload, SourceApp,
    store::{NewFolder, Newcomer},
    time,
};

const ECOPASTE: &str = "com.ayangweb.eco-paste";
const KWIKPASTE: &str = "com.fastthree.kwikpaste";

/// A note that says where the data went when the user moved it.
#[derive(Deserialize)]
struct Moved {
    #[serde(rename = "dataDir")]
    data_dir: PathBuf,
}

pub fn places(app: App, homes: &Homes) -> Vec<PathBuf> {
    let name = if app == App::KwikPaste { KWIKPASTE } else { ECOPASTE };
    let Some(home) = homes.local.as_ref().map(|local| local.join(name).join("prod")) else {
        return Vec::new();
    };
    let moved = fs::read(home.join("storage.json")).ok();
    let moved = moved.and_then(|json| serde_json::from_slice::<Moved>(&json).ok());
    let root = moved.map(|moved| moved.data_dir).filter(|dir| dir.is_dir()).unwrap_or(home);
    vec![root.join("db").join("clipboard.db")]
}

pub fn is_one(conn: &Connection) -> bool {
    let items =
        ["id", "kind", "sub_kind", "group_id", "source_app_id", "content", "is_favorite", "created_at"];
    sqlite::has_columns(conn, "clipboard_items", &items)
        && sqlite::has_columns(conn, "clipboard_groups", &["id", "name"])
}

/// KwikPaste notes the platform, which EcoPaste stopped doing.
pub fn which(conn: &Connection) -> App {
    if sqlite::has_columns(conn, "clipboard_items", &["platform"]) { App::KwikPaste } else { App::EcoPaste }
}

pub struct EcoPaste {
    app: App,
    conn: Foreign,
    path: PathBuf,
    images: PathBuf,
}

impl EcoPaste {
    pub fn open(app: App, path: &Path) -> Result<EcoPaste> {
        let conn = sqlite::open(path)?;
        if !is_one(&conn) {
            return Err(Error::Unknown(path.to_owned()));
        }
        let root = path.parent().and_then(Path::parent).unwrap_or(Path::new(""));
        let images = root.join("resources").join("clipboard-images").join("origin");
        Ok(EcoPaste { app, conn, path: path.to_owned(), images })
    }

    fn names(&self, table: &str) -> Result<HashMap<String, String>> {
        let mut statement = self.conn.prepare(&format!("SELECT id, name FROM {table}"))?;
        let mut rows = statement.query([])?;
        let mut names = HashMap::new();
        while let Some(row) = rows.next()? {
            names.extend(sqlite::text(row, "id").zip(sqlite::text(row, "name")));
        }
        Ok(names)
    }

    fn item(&self, row: &Row<'_>, groups: &HashMap<String, String>, apps: &HashMap<String, String>) -> Item {
        let Some(payloads) = self.payloads(row) else { return Item::Broken };
        let when = |column| sqlite::text(row, column).and_then(|text| time::parse_stamp(&text));
        let source = sqlite::text(row, "source_app_id").and_then(|id| {
            let name = apps.get(&id)?.clone();
            // A path on Windows, which Copyard writes in small letters.
            let key = if id.contains('\\') { id.to_lowercase() } else { id };
            Some(SourceApp { key, name })
        });
        let clip = Newcomer {
            used_at: when("updated_at"),
            note: sqlite::text(row, "note"),
            pinned: sqlite::number(row, "is_pinned") > 0 || sqlite::number(row, "is_favorite") > 0,
            folder: sqlite::text(row, "group_id")
                .and_then(|id| groups.get(&id).cloned())
                .into_iter()
                .collect(),
            ..Newcomer::new(Capture {
                payloads,
                source,
                source_url: None,
                at: when("created_at").unwrap_or(0),
            })
        };
        Item::clip(clip)
    }

    fn payloads(&self, row: &Row<'_>) -> Option<Vec<Payload>> {
        let content = sqlite::text(row, "content")?;
        let one = |format, data: Vec<u8>| Some(vec![Payload::new(format, data)]);
        match (&*sqlite::text(row, "kind")?, sqlite::text(row, "sub_kind").as_deref()) {
            ("image", _) => one(Format::Png, self.image(&content)?),
            ("files", _) => one(Format::Files, formats::lines(&content).into_bytes()),
            ("text", Some(rich @ ("html" | "rtf"))) => {
                let format = if rich == "html" { Format::Html } else { Format::Rtf };
                let plain =
                    sqlite::text(row, "search_text").map(|text| Payload::text(&formats::lines(&text)));
                let rich = Payload::new(format, content.into_bytes());
                Some(plain.into_iter().chain([rich]).collect())
            }
            ("text", _) => Some(vec![Payload::text(&formats::lines(&content))]),
            _ => None,
        }
    }

    /// Images are files, sorted into folders by the first two letters of their name.
    fn image(&self, name: &str) -> Option<Vec<u8>> {
        let is_name = name.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_');
        let folder = name.get(..2).filter(|_| is_name && !name.starts_with('.'))?;
        fs::read(self.images.join(folder).join(name)).ok()
    }
}

impl Source for EcoPaste {
    fn found(&self) -> Result<Found> {
        let (clips, folders, newest) = self.conn.query_row(
            "SELECT (SELECT count(*) FROM clipboard_items), (SELECT count(*) FROM clipboard_groups),
                 (SELECT CAST(max(created_at) AS TEXT) FROM clipboard_items)",
            [],
            |row| {
                Ok((
                    row.get::<_, i64>(0)? as u64,
                    row.get::<_, i64>(1)? as u64,
                    row.get::<_, Option<String>>(2)?,
                ))
            },
        )?;
        let newest = newest.and_then(|text| time::parse_stamp(&text));
        let bytes = self.path.metadata().map_or(0, |file| file.len());
        Ok(Found { app: self.app, path: self.path.clone(), clips, folders, newest, bytes })
    }

    fn folders(&mut self) -> Result<Vec<NewFolder>> {
        let mut names: Vec<String> = self.names("clipboard_groups")?.into_values().collect();
        names.sort();
        Ok(names.into_iter().map(|name| NewFolder { path: vec![name], ..NewFolder::default() }).collect())
    }

    fn clips(&mut self, take: &mut dyn FnMut(Item) -> ControlFlow<()>) -> Result<()> {
        let (groups, apps) = (self.names("clipboard_groups")?, self.names("clipboard_apps")?);
        let mut statement = self.conn.prepare("SELECT * FROM clipboard_items ORDER BY rowid")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            if take(self.item(row, &groups, &apps)).is_break() {
                break;
            }
        }
        Ok(())
    }
}
