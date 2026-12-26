//! The stored formats of a clip.

use rusqlite::{Connection, OptionalExtension, params};

use super::{
    Result, Store, StoreError,
    blobs::{Blobs, Place},
};
use crate::{ClipId, Format, Payload};

/// A payload whose bytes are on their way into the database or already in a file.
pub(super) struct Placed<'a> {
    format: &'a str,
    size: usize,
    place: Place<'a>,
}

impl Placed<'_> {
    /// The file that holds the bytes, if they are not in the row.
    pub fn file(&self) -> Option<&str> {
        match &self.place {
            Place::Row(_) => None,
            Place::File(name) => Some(name),
        }
    }
}

/// Writes large payloads to their files. Comes before the transaction that names them.
pub(super) fn place<'a>(blobs: &Blobs, payloads: &'a [Payload]) -> Result<Vec<Placed<'a>>> {
    let placed = payloads.iter().map(|payload| {
        Ok(Placed {
            format: payload.format.as_str(),
            size: payload.data.len(),
            place: blobs.place(&payload.data)?,
        })
    });
    placed.collect()
}

/// Payloads that were written before, with the names of their files.
pub(super) fn placed<'a>(payloads: &'a [Payload], files: &'a [Option<String>]) -> Vec<Placed<'a>> {
    let placed = payloads.iter().zip(files).map(|(payload, file)| Placed {
        format: payload.format.as_str(),
        size: payload.data.len(),
        place: file.clone().map_or(Place::Row(&payload.data), Place::File),
    });
    placed.collect()
}

pub(super) fn insert(conn: &Connection, clip: i64, payloads: &[Placed<'_>]) -> Result<()> {
    let mut statement = conn.prepare_cached(
        "INSERT INTO payloads (clip, position, format, size, data, file)
         VALUES (?, ?, ?, ?, ?, ?)",
    )?;
    for (position, payload) in payloads.iter().enumerate() {
        let (data, file) = match &payload.place {
            Place::Row(data) => (Some(*data), None),
            Place::File(name) => (None, Some(name)),
        };
        let (position, size) = (position as i64, payload.size as i64);
        statement.execute(params![clip, position, payload.format, size, data, file])?;
    }
    Ok(())
}

/// Takes the formats of a clip away. Returns the files no other clip shares, to remove
/// once the change is committed.
pub(super) fn remove(conn: &Connection, clip: i64) -> Result<Vec<String>> {
    let files: Vec<String> = conn
        .prepare_cached("SELECT file FROM payloads WHERE clip = ? AND file IS NOT NULL")?
        .query_map([clip], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    conn.prepare_cached("DELETE FROM payloads WHERE clip = ?")?.execute([clip])?;
    unnamed(conn, files)
}

/// The files that no clip names any more.
pub(super) fn unnamed(conn: &Connection, files: Vec<String>) -> Result<Vec<String>> {
    let mut statement = conn.prepare_cached("SELECT 1 FROM payloads WHERE file = ?")?;
    let mut unnamed = Vec::new();
    for file in files {
        if !statement.exists([&file])? {
            unnamed.push(file);
        }
    }
    Ok(unnamed)
}

/// Format names and sizes, in the order they were offered.
pub(super) fn list(conn: &Connection, clip: i64) -> Result<Vec<(Format, u64)>> {
    let formats = conn
        .prepare_cached("SELECT format, size FROM payloads WHERE clip = ? ORDER BY position")?
        .query_map([clip], |row| {
            Ok((Format::parse(&row.get::<_, String>(0)?), row.get::<_, i64>(1)? as u64))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(formats)
}

impl Store {
    /// Every stored format, to put the clip back on the clipboard exactly as it was.
    pub fn payloads(&self, id: ClipId) -> Result<Vec<Payload>> {
        self.expect_clip(id)?;
        let mut statement = self
            .conn
            .prepare_cached("SELECT format, data, file FROM payloads WHERE clip = ? ORDER BY position")?;
        let mut rows = statement.query([id.0])?;
        let mut payloads = Vec::new();
        let mut problem = None;
        while let Some(row) = rows.next()? {
            let format = Format::parse(&row.get::<_, String>(0)?);
            match self.bytes(row.get(1)?, row.get(2)?) {
                Ok(data) => payloads.push(Payload::new(format, data)),
                // The other formats are still worth pasting.
                Err(error) => {
                    log::warn!("the {} of clip {id} is missing: {error}", format.as_str());
                    problem = Some(error);
                }
            }
        }
        match problem {
            Some(error) if payloads.is_empty() => Err(error),
            _ => Ok(payloads),
        }
    }

    /// The bytes of one format, if the clip has it.
    pub fn payload(&self, id: ClipId, format: &Format) -> Result<Option<Vec<u8>>> {
        let place: Option<(Option<Vec<u8>>, Option<String>)> = self
            .conn
            .prepare_cached("SELECT data, file FROM payloads WHERE clip = ? AND format = ?")?
            .query_row((id.0, format.as_str()), |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?;
        place.map(|(data, file)| self.bytes(data, file)).transpose()
    }

    /// Like [`Store::payload`], but reads only the first `size` bytes.
    pub(super) fn payload_start(&self, id: ClipId, format: &Format, size: u32) -> Result<Option<Vec<u8>>> {
        let place: Option<(Option<Vec<u8>>, Option<String>)> = self
            .conn
            .prepare_cached("SELECT substr(data, 1, ?), file FROM payloads WHERE clip = ? AND format = ?")?
            .query_row((size, id.0, format.as_str()), |row| Ok((row.get(0)?, row.get(1)?)))
            .optional()?;
        match place {
            Some((None, Some(file))) => Ok(Some(self.blobs.read_start(&file, size.into())?)),
            Some((data, _)) => Ok(data),
            None => Ok(None),
        }
    }

    fn bytes(&self, data: Option<Vec<u8>>, file: Option<String>) -> Result<Vec<u8>> {
        match (data, file) {
            (Some(data), _) => Ok(data),
            (None, Some(file)) => Ok(self.blobs.read(&file)?),
            (None, None) => Err(StoreError::Missing),
        }
    }
}
