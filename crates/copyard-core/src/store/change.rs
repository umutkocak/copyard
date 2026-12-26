//! Small changes to clips that are there already.

use rusqlite::{Connection, ToSql, named_params, params};

use super::{Result, Store, StoreError, texts};
use crate::{ClipId, GroupId, Millis};

impl Store {
    /// Marks a clip as used now, which moves it to the top.
    pub fn touch(&mut self, id: ClipId, now: Millis) -> Result<()> {
        let transaction = self.conn.transaction()?;
        clear_the_top(&transaction, now)?;
        let changed = transaction.execute(
            "UPDATE clips SET used_at = ?2, uses = uses + 1 WHERE id = ?1 AND deleted_at IS NULL",
            (id.0, now),
        )?;
        if changed == 0 {
            return Err(StoreError::Missing);
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn set_pinned(&mut self, ids: &[ClipId], pinned: bool) -> Result<()> {
        self.set_each(ids, "UPDATE clips SET pinned = :value WHERE id = :id", &pinned)
    }

    pub fn set_group(&mut self, ids: &[ClipId], group: Option<GroupId>) -> Result<()> {
        if let Some(group) = group {
            self.expect_group(group)?;
        }
        let group = group.map(|group| group.0);
        self.set_each(ids, "UPDATE clips SET group_id = :value WHERE id = :id", &group)
    }

    /// An empty title removes it.
    pub fn set_title(&mut self, id: ClipId, title: &str) -> Result<()> {
        self.set_words(id, "UPDATE clips SET title = ? WHERE id = ?", title.trim())
    }

    /// An empty note removes it.
    pub fn set_note(&mut self, id: ClipId, note: &str) -> Result<()> {
        self.set_words(id, "UPDATE clips SET note = ? WHERE id = ?", note.trim_end())
    }

    /// Hides clips from every list. They can come back until [`Store::purge_deleted`].
    pub fn delete(&mut self, ids: &[ClipId], now: Millis) -> Result<()> {
        let sql = "UPDATE clips SET deleted_at = :value WHERE id = :id AND deleted_at IS NULL";
        self.set_each(ids, sql, &now)
    }

    pub fn restore(&mut self, ids: &[ClipId]) -> Result<()> {
        let sql = "UPDATE clips SET deleted_at = :value WHERE id = :id AND deleted_at IS NOT NULL";
        self.set_each(ids, sql, &None::<Millis>)
    }

    /// Whether any of these clips is deleted and can still come back.
    pub fn can_restore(&self, ids: &[ClipId]) -> Result<bool> {
        let sql = "SELECT 1 FROM clips WHERE id = ? AND deleted_at IS NOT NULL";
        let mut deleted = self.conn.prepare_cached(sql)?;
        for id in ids {
            if deleted.exists([id.0])? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Deletes everything except pinned and grouped clips. Returns the ids, for undo.
    pub fn clear_history(&mut self, now: Millis) -> Result<Vec<ClipId>> {
        let ids = self
            .conn
            .prepare_cached(
                "UPDATE clips SET deleted_at = ?
                 WHERE deleted_at IS NULL AND pinned = 0 AND group_id IS NULL RETURNING id",
            )?
            .query_map([now], |row| row.get(0).map(ClipId))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(ids)
    }

    fn set_each(&mut self, ids: &[ClipId], sql: &str, value: &dyn ToSql) -> Result<()> {
        let transaction = self.conn.transaction()?;
        for id in ids {
            transaction.prepare_cached(sql)?.execute(named_params! { ":id": id.0, ":value": value })?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Changes something the user wrote on a clip, which search has to know.
    fn set_words(&mut self, id: ClipId, sql: &str, words: &str) -> Result<()> {
        self.expect_clip(id)?;
        let transaction = self.conn.transaction()?;
        let words = Some(words).filter(|words| !words.trim().is_empty());
        transaction.execute(sql, params![words, id.0])?;
        texts::update(&transaction, id.0, None)?;
        transaction.commit()?;
        Ok(())
    }
}

/// Makes sure that what is copied or used now comes first, and is the last to be erased. Only
/// clips from a time when the clock was ahead can be in its way.
pub(super) fn clear_the_top(conn: &Connection, now: Millis) -> Result<()> {
    conn.prepare_cached("UPDATE clips SET used_at = ?1 - 1 WHERE used_at >= ?1 AND deleted_at IS NULL")?
        .execute([now])?;
    conn.prepare_cached(
        "UPDATE clips SET loose_since = ?1 - 1
         WHERE max(used_at, loose_since) >= ?1
             AND import IS NULL AND deleted_at IS NULL AND pinned = 0 AND group_id IS NULL",
    )?
    .execute([now])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        super::tests::{check, copy, in_scope, list},
        *,
    };
    use crate::{Query, Scope};

    #[test]
    fn using_a_clip_moves_it_up_and_counts() {
        let mut store = Store::in_memory().unwrap();
        let clips = ["old", "new"].map(|text| copy(&mut store, text));
        store.touch(clips[0], 60).unwrap();
        store.touch(clips[0], 70).unwrap();
        let row = store.row(clips[0]).unwrap();
        assert_eq!((row.uses, row.used_at, row.copied_at), (2, 70, 1));
        assert_eq!(list(&store, &Query::default()), clips);

        // The clock was set back.
        store.touch(clips[1], 50).unwrap();
        assert_eq!(list(&store, &Query::default()), [clips[1], clips[0]]);
        assert!(matches!(store.touch(ClipId(9), 1), Err(StoreError::Missing)));
        assert_eq!(store.row(clips[1]).unwrap().used_at, 50);
    }

    #[test]
    fn blank_words_remove_a_title_or_note() {
        let mut store = Store::in_memory().unwrap();
        let clip = copy(&mut store, "text");
        store.set_title(clip, "  Name \n").unwrap();
        store.set_note(clip, "  indented\nnote\n").unwrap();
        let detail = store.detail(clip).unwrap();
        assert_eq!(detail.row.title.as_deref(), Some("Name"));
        assert_eq!((detail.row.has_note, &*detail.note.unwrap()), (true, "  indented\nnote"));

        store.set_title(clip, " \t").unwrap();
        store.set_note(clip, "\n").unwrap();
        let detail = store.detail(clip).unwrap();
        assert_eq!((detail.row.title, detail.row.has_note, detail.note), (None, false, None));
        check(&store);
    }

    #[test]
    fn deleted_clips_come_back_as_they_were() {
        let mut store = Store::in_memory().unwrap();
        let clips = ["a", "b", "c"].map(|text| copy(&mut store, text));
        store.set_pinned(&clips[..2], true).unwrap();
        let before = store.page(&Query::default(), 0, 9).unwrap().rows;

        assert!(!store.can_restore(&clips).unwrap());
        store.delete(&clips[..2], 5).unwrap();
        assert_eq!(list(&store, &Query::default()), [clips[2]]);
        assert_eq!(list(&store, &in_scope(Scope::Pinned)), []);
        check(&store);
        assert!(store.can_restore(&clips).unwrap());
        store.restore(&clips).unwrap();
        assert_eq!(store.page(&Query::default(), 0, 9).unwrap().rows, before);
        check(&store);
    }

    #[test]
    fn deleting_twice_keeps_the_first_time() {
        let mut store = Store::in_memory().unwrap();
        let clip = copy(&mut store, "a");
        store.delete(&[clip], 5).unwrap();
        store.delete(&[clip], 50).unwrap();
        assert!(!store.is_erased(clip).unwrap());
        assert_eq!(store.purge_deleted(6).unwrap(), [clip]);
        assert!(store.is_erased(clip).unwrap() && !store.can_restore(&[clip]).unwrap());
        store.restore(&[clip]).unwrap();
        assert_eq!(list(&store, &Query::default()), []);
    }

    #[test]
    fn clearing_spares_pinned_and_grouped_clips() {
        let mut store = Store::in_memory().unwrap();
        let clips = ["plain", "pinned", "filed", "deleted"].map(|text| copy(&mut store, text));
        let group = store.add_group("Work", Default::default(), None).unwrap();
        store.set_pinned(&[clips[1]], true).unwrap();
        store.set_group(&[clips[2]], Some(group)).unwrap();
        store.delete(&[clips[3]], 5).unwrap();

        assert_eq!(store.clear_history(6).unwrap(), [clips[0]]);
        assert_eq!(list(&store, &Query::default()), [clips[2], clips[1]]);
        assert_eq!(store.clear_history(7).unwrap(), []);
        store.restore(&[clips[0]]).unwrap();
        assert_eq!(list(&store, &Query::default()), [clips[2], clips[1], clips[0]]);
        check(&store);
    }

    #[test]
    fn clips_only_go_into_groups_that_exist() {
        let mut store = Store::in_memory().unwrap();
        let clip = copy(&mut store, "a");
        let result = store.set_group(&[clip], Some(GroupId(3)));
        assert!(matches!(result, Err(StoreError::Missing)));
        let group = store.add_group("Work", Default::default(), None).unwrap();
        store.set_group(&[clip], Some(group)).unwrap();
        store.set_group(&[clip], None).unwrap();
        assert_eq!(store.row(clip).unwrap().group, None);
        check(&store);
    }
}
