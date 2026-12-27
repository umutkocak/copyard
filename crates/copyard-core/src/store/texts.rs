//! Keeps the folded texts and the trigram index over them in step with the clips.

use rusqlite::{Connection, OptionalExtension, params};

use super::Result;
use crate::{classify::link_host, page, search::fold_without_marks};

/// Bytes of a text that can be searched. As much as the default size limit lets in, so only
/// raising that limit makes a text that search does not know to its end.
const SEARCHABLE: usize = 4 << 20;

struct Entry {
    body: String,
    extra: String,
}

/// Text the way the index compares it. A NUL would end a query early.
pub(super) fn searchable(text: &str) -> String {
    let folded = fold_without_marks(&text[..text.floor_char_boundary(SEARCHABLE)]);
    if folded.contains('\0') { folded.replace('\0', " ") } else { folded }
}

/// Makes a new clip findable. Its row has to be there already.
pub(super) fn add(conn: &Connection, clip: i64, text: &str) -> Result<()> {
    write(conn, clip, &Entry { body: searchable(text), extra: extra(conn, clip)? })
}

/// Follows a change of title, note, app or page, and of the text if there is a new one.
pub(super) fn update(conn: &Connection, clip: i64, text: Option<&str>) -> Result<()> {
    let Some(old) = read(conn, clip)? else {
        return Ok(());
    };
    let body = text.map_or_else(|| old.body.clone(), searchable);
    let new = Entry { body, extra: extra(conn, clip)? };
    if new.body == old.body && new.extra == old.extra {
        return Ok(());
    }
    erase(conn, clip, &old)?;
    write(conn, clip, &new)
}

pub(super) fn remove(conn: &Connection, clip: i64) -> Result<()> {
    match read(conn, clip)? {
        Some(old) => erase(conn, clip, &old),
        None => Ok(()),
    }
}

/// Builds the index again from the texts that are there.
pub(super) fn rebuild(conn: &Connection) -> Result<()> {
    conn.execute("INSERT INTO search (search) VALUES ('rebuild')", [])?;
    Ok(())
}

/// Drops what the index still holds of removed texts. Until then it only marks them.
/// Returns whether anything was removed since [`set_traces`] said that nothing is left of it.
pub(super) fn drop_traces(conn: &Connection) -> Result<bool> {
    let has_traces: bool = conn.query_row("SELECT traces FROM upkeep", [], |row| row.get(0))?;
    if has_traces {
        conn.execute("INSERT INTO search (search) VALUES ('optimize')", [])?;
    }
    Ok(has_traces)
}

/// Remembers whether something can be left of what was removed, in the index or in the log.
pub(super) fn set_traces(conn: &Connection, left: bool) -> Result<()> {
    conn.prepare_cached("UPDATE upkeep SET traces = ?1 WHERE traces <> ?1")?.execute([left])?;
    Ok(())
}

fn extra(conn: &Connection, clip: i64) -> Result<String> {
    let mut parts: [Option<String>; 4] = conn
        .prepare_cached(
            "SELECT clips.title, clips.note, apps.name, clips.source_url
             FROM clips LEFT JOIN apps ON apps.id = clips.app WHERE clips.id = ?",
        )?
        .query_row([clip], |row| Ok([row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?]))?;
    parts[3] = parts[3].as_deref().and_then(link_host).map(page::for_index);
    let parts: Vec<String> = parts.into_iter().flatten().collect();
    Ok(searchable(&parts.join("\n")))
}

fn read(conn: &Connection, clip: i64) -> Result<Option<Entry>> {
    let entry = conn
        .prepare_cached("SELECT body, extra FROM texts WHERE clip = ?")?
        .query_row([clip], |row| Ok(Entry { body: row.get(0)?, extra: row.get(1)? }))
        .optional()?;
    Ok(entry)
}

fn write(conn: &Connection, clip: i64, entry: &Entry) -> Result<()> {
    let entry = params![clip, entry.body, entry.extra];
    conn.prepare_cached("INSERT INTO texts (clip, body, extra) VALUES (?, ?, ?)")?.execute(entry)?;
    conn.prepare_cached("INSERT INTO search (rowid, body, extra) VALUES (?, ?, ?)")?.execute(entry)?;
    // Other words may mean another topic.
    conn.prepare_cached("UPDATE clips SET topic = NULL WHERE id = ? AND topic IS NOT NULL")?
        .execute([clip])?;
    Ok(())
}

/// The index stores no text of its own, so it has to be told what it indexed.
fn erase(conn: &Connection, clip: i64, entry: &Entry) -> Result<()> {
    conn.prepare_cached("INSERT INTO search (search, rowid, body, extra) VALUES ('delete', ?, ?, ?)")?
        .execute(params![clip, entry.body, entry.extra])?;
    conn.prepare_cached("DELETE FROM texts WHERE clip = ?")?.execute([clip])?;
    set_traces(conn, true)
}
