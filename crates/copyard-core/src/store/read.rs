//! Reading one clip.

use std::sync::Arc;

use rusqlite::{OptionalExtension, Row};

use super::{Result, Store, StoreError, cleanup::AGING_SINCE, content, payloads};
use crate::{AppId, ClipDetail, ClipId, ClipRow, Format, GroupId, Kind, classify::link_host};

impl Store {
    pub fn row(&self, id: ClipId) -> Result<ClipRow> {
        let mut statement = self.conn.prepare_cached(
            "SELECT id, kind, title, preview, app, group_id, pinned, copied_at, used_at, uses,
                 size, chars, lines, width, height, files, language, rich, sensitive,
                 note IS NOT NULL, source_url,
                 (SELECT name FROM sync_clips JOIN sync_devices ON sync_devices.id = device
                     WHERE sync_clips.hash = clips.hash)
             FROM clips WHERE id = ? AND deleted_at IS NULL",
        )?;
        statement.query_row([id.0], read_row).optional()?.ok_or(StoreError::Missing)
    }

    /// Whether nothing is left of a clip. A deleted one can still come back for a while.
    pub fn is_erased(&self, id: ClipId) -> Result<bool> {
        Ok(!self.conn.prepare_cached("SELECT 1 FROM clips WHERE id = ?")?.exists([id.0])?)
    }

    pub fn detail(&self, id: ClipId) -> Result<ClipDetail> {
        let row = self.row(id)?;
        let text = self.text(id)?;
        let (note, source_url, aging_since) = self
            .conn
            .prepare_cached(&format!("SELECT note, source_url, {AGING_SINCE} FROM clips WHERE id = ?"))?
            .query_row([id.0], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?;
        let files = match row.kind {
            Kind::Files => content::paths_in(&text).map(str::to_owned).collect(),
            _ => Vec::new(),
        };
        let formats = payloads::list(&self.conn, id.0)?;
        Ok(ClipDetail { row, text: text.into(), note, source_url, formats, files, aging_since })
    }

    /// The whole plain text of a clip.
    ///
    /// For an image this is the text found in it, for files their paths, one per line.
    pub fn text(&self, id: ClipId) -> Result<String> {
        let (kind, image_text): (u8, Option<String>) = self
            .conn
            .prepare_cached("SELECT kind, image_text FROM clips WHERE id = ? AND deleted_at IS NULL")?
            .query_row([id.0], |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?
            .ok_or(StoreError::Missing)?;
        match text_format(Kind::from_u8(kind)) {
            Some(format) => Ok(lossy(self.payload(id, &format)?.unwrap_or_default())),
            None => Ok(image_text.unwrap_or_default()),
        }
    }

    /// The words found in an image. `None` while nobody has looked for them.
    pub fn image_text(&self, id: ClipId) -> Result<Option<String>> {
        self.conn
            .prepare_cached("SELECT image_text FROM clips WHERE id = ? AND deleted_at IS NULL")?
            .query_row([id.0], |row| row.get(0))
            .optional()?
            .ok_or(StoreError::Missing)
    }

    /// A small PNG for lists, at most 640 x 400 pixels.
    pub fn thumbnail(&self, id: ClipId) -> Result<Option<Vec<u8>>> {
        let png = self
            .conn
            .prepare_cached("SELECT png FROM thumbnails WHERE clip = ?")?
            .query_row([id.0], |row| row.get(0))
            .optional()?;
        Ok(png)
    }

    pub(super) fn expect_clip(&self, id: ClipId) -> Result<()> {
        let mut statement =
            self.conn.prepare_cached("SELECT 1 FROM clips WHERE id = ? AND deleted_at IS NULL")?;
        if statement.exists([id.0])? { Ok(()) } else { Err(StoreError::Missing) }
    }
}

/// The format that holds the text of a clip. An image has none.
pub(super) fn text_format(kind: Kind) -> Option<Format> {
    match kind {
        Kind::Image => None,
        Kind::Files => Some(Format::Files),
        _ => Some(Format::Text),
    }
}

pub(super) fn lossy(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|error| String::from_utf8_lossy(error.as_bytes()).into_owned())
}

fn read_row(row: &Row<'_>) -> rusqlite::Result<ClipRow> {
    let (width, height): (Option<u32>, Option<u32>) = (row.get(13)?, row.get(14)?);
    let page = row.get_ref(20)?.as_str_or_null()?;
    Ok(ClipRow {
        id: ClipId(row.get(0)?),
        kind: Kind::from_u8(row.get(1)?),
        title: row.get(2)?,
        preview: row.get(3)?,
        app: row.get::<_, Option<i64>>(4)?.map(AppId),
        group: row.get::<_, Option<i64>>(5)?.map(GroupId),
        pinned: row.get(6)?,
        copied_at: row.get(7)?,
        used_at: row.get(8)?,
        uses: row.get(9)?,
        size: row.get::<_, i64>(10)? as u64,
        chars: row.get(11)?,
        lines: row.get(12)?,
        image: width.zip(height),
        files: row.get(15)?,
        language: row.get(16)?,
        rich: row.get(17)?,
        sensitive: row.get(18)?,
        has_note: row.get(19)?,
        site: page.and_then(link_host).map(Arc::from),
        device: row.get(21)?,
    })
}
