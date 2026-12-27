//! Reading clips with everything that belongs to them, to take them elsewhere.

use std::path::{Path, PathBuf};

use super::{Newcomer, Result, Store, filter::INSIDE, payloads};
use crate::{Capture, ClipId, Format, GroupId, Kind, Scope, SourceApp};

/// A clip on its way out.
#[derive(Clone, Debug)]
pub struct Leaver {
    /// Everything but the names of its folders and its payloads.
    pub clip: Newcomer,
    /// What [`Store::payload`] can read, in the order it was offered.
    pub formats: Vec<Format>,
    pub kind: Kind,
    /// It looks like a password, a key or a card number.
    pub sensitive: bool,
    pub group: Option<GroupId>,
    /// Width and height, for an image.
    pub image: Option<(u32, u32)>,
}

impl Store {
    /// The folder this store is in, for [`Store::open_reader`] on another thread. A store in
    /// memory has none.
    pub fn dir(&self) -> Option<PathBuf> {
        let file = self.conn.path().filter(|path| !path.is_empty())?;
        Path::new(file).parent().map(Path::to_owned)
    }

    /// Every clip in a part of the history, the one that was not used for the longest time
    /// first. Adding them to another store in this order gives the same list.
    pub fn clips_in(&self, scope: Scope) -> Result<Vec<ClipId>> {
        let (group, condition) = match scope {
            // That is only an order of the whole history.
            Scope::All | Scope::For(_) => (None, "1"),
            Scope::Pinned => (None, "pinned = 1"),
            Scope::Ungrouped => (None, "group_id IS NULL"),
            Scope::Group(group) => (Some(group.0), "group_id IN (SELECT id FROM inside)"),
            Scope::Topic(topic) => (Some(topic as i64), "topic = (SELECT id FROM inside LIMIT 1)"),
        };
        // Without a group nothing is inside.
        let sql = format!(
            "{INSIDE} SELECT id FROM clips WHERE deleted_at IS NULL AND {condition} ORDER BY used_at, clips.id"
        );
        let mut statement = self.conn.prepare(&sql)?;
        let clips = statement.query_map([group], |row| row.get(0).map(ClipId))?;
        Ok(clips.collect::<rusqlite::Result<_>>()?)
    }

    pub fn leaver(&self, id: ClipId) -> Result<Leaver> {
        let row = self.row(id)?;
        let formats = payloads::list(&self.conn, id.0)?;
        let (source_url, note, image_text, app, name): (_, _, _, Option<String>, Option<String>) = self
            .conn
            .prepare_cached(
                "SELECT source_url, note, image_text, key, name FROM clips LEFT JOIN apps ON apps.id = app
                 WHERE clips.id = ?",
            )?
            .query_row([id.0], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)))?;
        let source = app.zip(name).map(|(key, name)| SourceApp { key, name });
        Ok(Leaver {
            clip: Newcomer {
                capture: Capture { payloads: Vec::new(), source, source_url, at: row.copied_at },
                used_at: Some(row.used_at),
                uses: row.uses,
                title: row.title.as_deref().map(str::to_owned),
                note,
                pinned: row.pinned,
                folder: Vec::new(),
                image_text,
            },
            formats: formats.into_iter().map(|(format, _)| format).collect(),
            kind: row.kind,
            sensitive: row.sensitive,
            group: row.group,
            image: row.image,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::tests::{app, check, copy, stored},
        *,
    };

    #[test]
    fn a_part_of_the_history_comes_oldest_first() {
        let mut store = Store::in_memory().unwrap();
        let clips = ["1", "2", "3", "4"].map(|text| copy(&mut store, text));
        let outer = store.add_group("Outer", Default::default(), None).unwrap();
        let inner = store.add_group("Inner", Default::default(), Some(outer)).unwrap();
        store.set_group(&clips[1..2], Some(outer)).unwrap();
        store.set_group(&clips[2..3], Some(inner)).unwrap();
        store.set_pinned(&clips[..1], true).unwrap();
        store.touch(clips[0], 90).unwrap();
        store.delete(&clips[3..], 91).unwrap();

        assert_eq!(store.clips_in(Scope::All).unwrap(), [clips[1], clips[2], clips[0]]);
        assert_eq!(store.clips_in(Scope::Group(outer)).unwrap(), clips[1..3]);
        assert_eq!(store.clips_in(Scope::Group(inner)).unwrap(), clips[2..3]);
        assert_eq!(store.clips_in(Scope::Pinned).unwrap(), clips[..1]);
        assert_eq!(store.clips_in(Scope::Ungrouped).unwrap(), clips[..1]);
        check(&store);
    }

    #[test]
    fn a_leaver_has_everything() {
        let mut store = Store::in_memory().unwrap();
        let mut copied = Capture::text("hello", 5);
        copied.source = Some(app("a.exe", "A"));
        copied.source_url = Some("https://example.com".to_owned());
        let id = stored(&mut store, &copied).id;
        store.set_note(id, "note").unwrap();
        store.touch(id, 9).unwrap();

        let leaver = store.leaver(id).unwrap();
        let clip = &leaver.clip;
        assert_eq!((leaver.kind, leaver.group, leaver.sensitive), (Kind::Text, None, false));
        assert_eq!((&*leaver.formats, &clip.capture.source), (&[Format::Text][..], &copied.source));
        assert_eq!(store.payload(id, &Format::Text).unwrap().unwrap(), b"hello");
        assert_eq!((clip.capture.at, clip.used_at, clip.uses), (5, Some(9), 1));
        assert_eq!((clip.note.as_deref(), &clip.image_text), (Some("note"), &None));
        assert_eq!(clip.capture.source_url, copied.source_url);
    }
}
