//! Removing clips for good.

use std::collections::HashSet;

use rusqlite::Connection;

use super::{Pruned, Result, Store, payloads, texts};
use crate::{ClipId, Millis, settings::History};

const MINUTE: Millis = 60 * 1000;
const DAY: Millis = 24 * 60 * MINUTE;

/// Since when the limits count for a clip: when it was last used, or when its pin or its
/// folder stopped protecting it. The index `clips_loose` has the same words.
const AGING: &str = "max(used_at, loose_since)";

/// The same for every clip. An imported one starts with the import at the earliest.
pub(super) const AGING_SINCE: &str =
    "max(used_at, loose_since, ifnull((SELECT at FROM imports WHERE id = import), 0))";

/// Unused pages go back to the disk when there are this many of them and they are a
/// quarter of the file. Fewer will soon be used again.
const UNUSED_PAGES: i64 = 1_024;

impl Store {
    /// Erases clips deleted before `before`, rows and image files together.
    ///
    /// Afterwards nothing of their text is left in the database, nor of text that was
    /// replaced by [`Store::set_text`]. Returns the clips that are gone.
    pub fn purge_deleted(&mut self, before: Millis) -> Result<Vec<ClipId>> {
        let clips = self
            .conn
            .prepare_cached("SELECT id FROM clips WHERE deleted_at < ?")?
            .query_map([before], |row| row.get(0).map(ClipId))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        self.erase(&clips)?;
        Ok(clips)
    }

    /// Applies the history limits. Pinned and grouped clips always stay.
    ///
    /// They do not count towards the limits either. The clips that were not used for the
    /// longest time go first, and there is no undo. A clip that was just unpinned or taken
    /// out of its group counts as used at that moment.
    ///
    /// Imported clips do not count either, and only their age can make them go. For them, and
    /// for the passwords and keys among them, it is counted from the import, or from the time
    /// they were used since.
    pub fn prune(&mut self, limits: &History, now: Millis) -> Result<Pruned> {
        let mut pruned = self.old_secrets(limits, now)?;
        if !pruned.clips.is_empty() {
            self.erase(&pruned.clips)?;
        }
        let beyond = self.beyond(limits, now)?;
        if !beyond.clips.is_empty() {
            self.erase(&beyond.clips)?;
        }
        pruned.clips.extend(beyond.clips);
        pruned.bytes += beyond.bytes;
        Ok(pruned)
    }

    /// How many clips [`Store::prune`] would take because of the number, the age or the size.
    pub fn beyond_limits(&self, limits: &History, now: Millis) -> Result<u32> {
        Ok(self.beyond(limits, now)?.clips.len() as u32)
    }

    /// When the password or key is erased that was not used for the longest time.
    pub fn next_secret_due(&self, limits: &History) -> Result<Option<Millis>> {
        let oldest: Option<Millis> = self
            .conn
            .prepare_cached(&format!(
                "SELECT min({AGING_SINCE}) FROM clips
                 WHERE sensitive = 1 AND pinned = 0 AND group_id IS NULL AND deleted_at IS NULL",
            ))?
            .query_row([], |row| row.get(0))?;
        Ok(oldest.and_then(|since| limits.secret_due(since)))
    }

    /// When the clip was deleted that has been waiting for [`Store::purge_deleted`] longest.
    pub fn first_deleted(&self) -> Result<Option<Millis>> {
        let first = self
            .conn
            .prepare_cached("SELECT min(deleted_at) FROM clips WHERE deleted_at IS NOT NULL")?
            .query_row([], |row| row.get(0))?;
        Ok(first)
    }

    fn old_secrets(&self, limits: &History, now: Millis) -> Result<Pruned> {
        if limits.max_secret_minutes == 0 {
            return Ok(Pruned::default());
        }
        let mut statement = self.conn.prepare_cached(&format!(
            "SELECT id, size FROM clips
             WHERE sensitive = 1 AND pinned = 0 AND group_id IS NULL AND deleted_at IS NULL
                 AND {AGING_SINCE} <= ?",
        ))?;
        let mut old = statement.query([now - MINUTE * Millis::from(limits.max_secret_minutes)])?;
        let mut pruned = Pruned::default();
        while let Some(clip) = old.next()? {
            pruned.clips.push(ClipId(clip.get(0)?));
            pruned.bytes += clip.get::<_, i64>(1)? as u64;
        }
        Ok(pruned)
    }

    /// The oldest clips that have to go until the others are within the limits.
    fn beyond(&self, limits: &History, now: Millis) -> Result<Pruned> {
        let (mut clips, mut bytes): (i64, i64) = self
            .conn
            .prepare_cached(
                "SELECT sum(clips), sum(bytes) FROM (
                     SELECT ifnull(sum(clips), 0) AS clips, ifnull(sum(bytes), 0) AS bytes
                     FROM tallies WHERE group_id = 0 AND pinned = 0
                     UNION ALL
                     SELECT -count(*), -ifnull(sum(size), 0) FROM clips
                     WHERE import IS NOT NULL AND deleted_at IS NULL AND pinned = 0
                         AND group_id IS NULL
                 )",
            )?
            .query_row([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let too_many = |clips: i64| limits.max_clips > 0 && clips > limits.max_clips.into();
        let too_large = |bytes: i64| limits.max_bytes > 0 && bytes as u64 > limits.max_bytes;
        let too_old =
            |since: Millis| limits.max_days > 0 && since < now - DAY * Millis::from(limits.max_days);

        let mut statement = self.conn.prepare_cached(&format!(
            "SELECT id, {AGING}, size FROM clips
             WHERE import IS NULL AND deleted_at IS NULL AND pinned = 0 AND group_id IS NULL
             ORDER BY {AGING}, id",
        ))?;
        let mut oldest = statement.query([])?;
        let mut pruned = Pruned::default();
        while let Some(clip) = oldest.next()? {
            let (id, since, size): (i64, Millis, i64) = (clip.get(0)?, clip.get(1)?, clip.get(2)?);
            if !too_many(clips) && !too_large(bytes) && !too_old(since) {
                break;
            }
            pruned.clips.push(ClipId(id));
            pruned.bytes += size as u64;
            clips -= 1;
            bytes -= size;
        }
        if limits.max_days > 0 {
            let too_old = now - DAY * Millis::from(limits.max_days);
            let mut imported = self.conn.prepare_cached(
                "SELECT clips.id, size FROM imports JOIN clips ON clips.import = imports.id
                 WHERE at < ?1 AND clips.import IS NOT NULL AND deleted_at IS NULL AND pinned = 0
                     AND group_id IS NULL AND used_at < ?1 AND loose_since < ?1",
            )?;
            let mut imported = imported.query([too_old])?;
            while let Some(clip) = imported.next()? {
                pruned.clips.push(ClipId(clip.get(0)?));
                pruned.bytes += clip.get::<_, i64>(1)? as u64;
            }
        }
        Ok(pruned)
    }

    fn erase(&mut self, clips: &[ClipId]) -> Result<()> {
        if !clips.is_empty() {
            let files = self.erase_rows(clips)?;
            self.blobs.remove(&files);
        }
        // The clips are gone from every list by now, so the rest can wait for the next time.
        if let Err(error) = self.erase_traces() {
            log::warn!("traces of erased clips are left for later: {error}");
        }
        Ok(())
    }

    /// Returns the files that belonged to these clips only.
    fn erase_rows(&mut self, clips: &[ClipId]) -> Result<Vec<String>> {
        let transaction = self.conn.transaction()?;
        let all: i64 = transaction.query_row("SELECT count(*) FROM clips", [], |row| row.get(0))?;
        // Taking texts out of the index one by one is slower than starting over with a few.
        let is_most = clips.len() as i64 > all / 2;
        let mut files = Vec::new();
        for clip in clips {
            files.extend(payloads::remove(&transaction, clip.0)?);
            if !is_most {
                texts::remove(&transaction, clip.0)?;
            }
            transaction.prepare_cached("DELETE FROM clips WHERE id = ?")?.execute([clip.0])?;
        }
        if is_most {
            texts::rebuild(&transaction)?;
        }
        texts::set_traces(&transaction, true)?;
        transaction.commit()?;
        Ok(files)
    }

    fn erase_traces(&self) -> Result<()> {
        if !texts::drop_traces(&self.conn)? {
            return Ok(());
        }
        give_back_unused_pages(&self.conn)?;
        // The log still has the old pages until everything is moved out of it. Another process
        // that reads for a long time can be in the way, then it is tried again the next time.
        let is_busy: bool = self.conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))?;
        if !is_busy {
            texts::set_traces(&self.conn, false)?;
        }
        Ok(())
    }

    /// Removes the files a crash left behind.
    pub(super) fn remove_orphans(&self) -> Result<()> {
        let named: HashSet<String> = self
            .conn
            .prepare("SELECT file FROM payloads WHERE file IS NOT NULL")?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        self.blobs.remove_orphans(&named);
        Ok(())
    }
}

fn give_back_unused_pages(conn: &Connection) -> Result<()> {
    let unused: i64 = conn.pragma_query_value(None, "freelist_count", |row| row.get(0))?;
    let all: i64 = conn.pragma_query_value(None, "page_count", |row| row.get(0))?;
    if unused < UNUSED_PAGES || unused < all / 4 {
        return Ok(());
    }
    // Every step gives back one page.
    let mut statement = conn.prepare("PRAGMA incremental_vacuum")?;
    let mut pages = statement.query([])?;
    while pages.next()?.is_some() {}
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        time::{Duration, SystemTime},
    };

    use super::{
        super::{
            BLOBS,
            tests::{Folder, check, copy, large, list, search, stored},
        },
        *,
    };
    use crate::{Capture, Query, time};

    /// Whether some bytes are in any file of the store.
    fn is_on_disk(folder: &Folder, bytes: &str) -> bool {
        let files = [folder.path().to_owned(), folder.path().join(BLOBS)];
        files.iter().filter_map(|dir| fs::read_dir(dir).ok()).flatten().any(|entry| {
            let path = entry.unwrap().path();
            path.is_file()
                && fs::read(path).unwrap().windows(bytes.len()).any(|part| part == bytes.as_bytes())
        })
    }

    fn limits(max_clips: u32, max_days: u32, max_bytes: u64) -> History {
        History { max_clips, max_days, max_bytes, max_secret_minutes: 0, clear_on_quit: false }
    }

    #[test]
    fn erased_clips_leave_nothing_behind() {
        // Written the same way in the text, the folded text and the index.
        const MARK: &str = "☃☄★";
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        for number in 0..30 {
            copy(&mut store, &format!("some other clip {number}"));
        }
        let long = large(MARK);
        let clips = [MARK, "keep this", &long].map(|text| copy(&mut store, text));
        store.set_title(clips[0], &format!("title {MARK}")).unwrap();
        assert!(is_on_disk(&folder, MARK));
        assert_eq!(folder.blobs().len(), 1);

        store.delete(&[clips[0], clips[2]], 100).unwrap();
        store.purge_deleted(100).unwrap();
        assert!(is_on_disk(&folder, MARK), "it was not deleted before that time");
        store.purge_deleted(101).unwrap();
        assert!(!is_on_disk(&folder, MARK));
        assert!(folder.blobs().is_empty());
        assert_eq!(search(&store, "keep"), [clips[1]]);
        check(&store);
    }

    #[test]
    fn replaced_text_is_erased_too() {
        const MARK: &str = "☃☄★";
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        let clip = copy(&mut store, MARK);
        store.set_text(clip, "harmless").unwrap();
        store.purge_deleted(0).unwrap();
        assert!(!is_on_disk(&folder, MARK));
    }

    #[test]
    fn erased_text_leaves_the_log_once_nobody_reads_it() {
        const MARK: &str = "☃☄★";
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        store.conn.busy_timeout(Duration::ZERO).unwrap();
        let clip = copy(&mut store, MARK);
        store.delete(&[clip], 100).unwrap();

        // Another process that takes its time, such as an export.
        let reader = Store::open_reader(folder.path()).unwrap();
        reader.conn.execute_batch("BEGIN; SELECT count(*) FROM clips").unwrap();
        store.purge_deleted(101).unwrap();
        assert!(is_on_disk(&folder, MARK));
        reader.conn.execute_batch("COMMIT").unwrap();
        store.purge_deleted(101).unwrap();
        assert!(!is_on_disk(&folder, MARK));
    }

    #[test]
    fn erasing_most_clips_keeps_the_others_findable() {
        let mut store = Store::in_memory().unwrap();
        let clips: Vec<ClipId> =
            (0..40).map(|number| copy(&mut store, &format!("clip number {number}"))).collect();
        store.delete(&clips[3..], 100).unwrap();
        store.purge_deleted(101).unwrap();
        assert_eq!(search(&store, "clip"), [clips[2], clips[1], clips[0]]);
        check(&store);
        store.delete(&clips, 100).unwrap();
        store.purge_deleted(101).unwrap();
        assert_eq!(list(&store, &Query::default()), []);
        assert!(copy(&mut store, "clip number 1") > clips[39], "ids are never used again");
        check(&store);
    }

    #[test]
    fn the_file_shrinks_after_a_lot_was_erased() {
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        let clips: Vec<ClipId> =
            (0..90).map(|number| copy(&mut store, &format!("{number}").repeat(30_000))).collect();
        let size = |store: &Store| store.counts().unwrap().bytes;
        let full = size(&store);
        store.delete(&clips[1..], 100).unwrap();
        store.purge_deleted(101).unwrap();
        assert!(size(&store) < full / 10, "{} of {full}", size(&store));
        check(&store);
    }

    #[test]
    fn limits_take_the_oldest_unprotected_clips() {
        let mut store = Store::in_memory().unwrap();
        let clips = ["1", "2", "3", "4", "5", "6"].map(|text| copy(&mut store, text));
        let group = store.add_group("Work", Default::default(), None).unwrap();
        store.set_pinned(&[clips[0]], true).unwrap();
        store.set_group(&[clips[1]], Some(group)).unwrap();
        store.touch(clips[2], 50).unwrap();

        assert_eq!(store.prune(&limits(0, 0, 0), 60).unwrap(), Pruned::default());
        assert_eq!(store.prune(&limits(4, 0, 0), 60).unwrap(), Pruned::default());
        assert_eq!(store.beyond_limits(&limits(2, 0, 0), 60).unwrap(), 2);
        let pruned = store.prune(&limits(2, 0, 0), 60).unwrap();
        assert_eq!(pruned, Pruned { clips: vec![clips[3], clips[4]], bytes: 2 });
        assert_eq!(list(&store, &Query::default()), [clips[2], clips[5], clips[1], clips[0]]);
        store.restore(&clips).unwrap();
        assert_eq!(store.counts().unwrap().all, 4);
        check(&store);
    }

    #[test]
    fn a_clip_that_was_just_let_go_is_not_the_first_to_go() {
        let mut store = Store::in_memory().unwrap();
        let clips = ["pinned", "filed", "folder", "1", "2", "3"].map(|text| copy(&mut store, text));
        let [stays, goes] =
            ["Stays", "Goes"].map(|name| store.add_group(name, Default::default(), None).unwrap());
        store.set_pinned(&clips[..1], true).unwrap();
        store.set_group(&clips[1..2], Some(stays)).unwrap();
        store.set_group(&clips[2..3], Some(goes)).unwrap();
        assert_eq!(store.prune(&limits(3, 0, 0), 60).unwrap().clips, []);

        store.set_pinned(&clips[..1], false).unwrap();
        store.set_group(&clips[1..2], None).unwrap();
        store.delete_group(goes).unwrap();
        assert_eq!(store.prune(&limits(3, 0, 0), 60).unwrap().clips, clips[3..]);
        assert_eq!(list(&store, &Query::default()), [clips[2], clips[1], clips[0]]);
        check(&store);
    }

    #[test]
    fn the_time_of_a_clip_that_was_let_go_starts_again() {
        let mut store = Store::in_memory().unwrap();
        let harmless = copy(&mut store, "harmless");
        let secret = copy(&mut store, concat!("ghp_", "16C7e42F292c6912E7710c838347Ae178B4a"));
        let limits = History { max_secret_minutes: 60, ..limits(0, 3, 0) };
        let hour = 60 * MINUTE;
        store.set_pinned(&[harmless, secret], true).unwrap();
        store.set_pinned(&[harmless, secret], false).unwrap();

        // The database looks at the clock itself.
        let since = store.detail(secret).unwrap().aging_since;
        assert!((time::now() - since).abs() < hour);
        assert_eq!(store.prune(&limits, since + hour - 1).unwrap().clips, []);
        assert_eq!(store.next_secret_due(&limits).unwrap(), Some(since + hour));
        assert_eq!(store.prune(&limits, since + hour).unwrap().clips, [secret]);
        let since = store.detail(harmless).unwrap().aging_since;
        assert_eq!(store.prune(&limits, since + 3 * DAY).unwrap().clips, []);
        assert_eq!(store.prune(&limits, since + 3 * DAY + 1).unwrap().clips, [harmless]);
    }

    #[test]
    fn the_newest_copy_stays_after_the_clock_was_set_back() {
        let mut store = Store::in_memory().unwrap();
        let ahead = stored(&mut store, &Capture::text("ahead", 900)).id;
        let new = stored(&mut store, &Capture::text("new", 50)).id;
        assert_eq!(store.prune(&limits(1, 0, 0), 60).unwrap().clips, [ahead]);
        assert_eq!(list(&store, &Query::default()), [new]);

        // The clock of this computer is far ahead of the times in this test.
        store.set_pinned(&[new], true).unwrap();
        store.set_pinned(&[new], false).unwrap();
        let newer = stored(&mut store, &Capture::text("newer", 70)).id;
        assert_eq!(store.prune(&limits(1, 0, 0), 80).unwrap().clips, [new]);
        assert_eq!(list(&store, &Query::default()), [newer]);
    }

    #[test]
    fn old_clips_go_after_their_days() {
        let mut store = Store::in_memory().unwrap();
        let clips = ["old", "used again", "new"].map(|text| copy(&mut store, text));
        let now = 10 * DAY;
        store.touch(clips[1], now - 3 * DAY).unwrap();
        store.touch(clips[2], now - 3 * DAY + 1).unwrap();
        assert_eq!(store.prune(&limits(0, 3, 0), now).unwrap().clips, [clips[0]]);
        assert_eq!(store.prune(&limits(0, 3, 0), now + 1).unwrap().clips, [clips[1]]);
    }

    #[test]
    fn passwords_and_keys_do_not_stay() {
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        let secrets = [
            concat!("ghp_", "16C7e42F292c6912E7710c838347Ae178B4a"),
            concat!("ghp_", "2f08Ae178B4a16C7e42F292c6912E7710c83"),
            concat!("ghp_", "30c838347Ae178B4a16C7e42F292c6912E77"),
            concat!("ghp_", "4e42F292c6912E7710c838347Ae178B4a16C"),
        ];
        let clips = secrets.map(|text| copy(&mut store, text));
        let harmless = copy(&mut store, "the words around it");
        assert!(clips.iter().all(|clip| store.row(*clip).unwrap().sensitive));
        let group = store.add_group("Keys", Default::default(), None).unwrap();
        store.set_pinned(&[clips[0]], true).unwrap();
        store.set_group(&[clips[1]], Some(group)).unwrap();

        let forever = limits(0, 0, 0);
        let hourly = History { max_secret_minutes: 60, ..forever.clone() };
        let hour = 60 * MINUTE;
        let used_at = store.row(clips[2]).unwrap().used_at;
        assert_eq!(store.next_secret_due(&forever).unwrap(), None);
        assert_eq!(store.prune(&forever, DAY).unwrap().clips, []);
        assert_eq!(store.next_secret_due(&hourly).unwrap(), Some(used_at + hour));
        assert_eq!(store.prune(&hourly, used_at + hour - 1).unwrap().clips, []);
        assert_eq!(store.prune(&hourly, used_at + hour).unwrap().clips, [clips[2]]);
        assert!(!is_on_disk(&folder, secrets[2]));

        store.touch(clips[3], hour).unwrap();
        assert_eq!(store.next_secret_due(&hourly).unwrap(), Some(2 * hour), "using it keeps it");
        assert_eq!(store.prune(&hourly, 2 * hour).unwrap().clips, [clips[3]]);
        assert_eq!(store.next_secret_due(&hourly).unwrap(), None);
        assert_eq!(list(&store, &Query::default()), [harmless, clips[1], clips[0]]);
        check(&store);
    }

    #[test]
    fn it_is_known_who_was_deleted_first() {
        let mut store = Store::in_memory().unwrap();
        let clips = ["1", "2", "3"].map(|text| copy(&mut store, text));
        assert_eq!(store.first_deleted().unwrap(), None);
        store.delete(&clips[1..], 70).unwrap();
        store.delete(&clips[..1], 50).unwrap();
        assert_eq!(store.first_deleted().unwrap(), Some(50));
        store.purge_deleted(60).unwrap();
        assert_eq!(store.first_deleted().unwrap(), Some(70));
    }

    #[test]
    fn large_clips_go_when_there_is_too_much() {
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        let old = copy(&mut store, &large("old"));
        let new = copy(&mut store, &large("new"));
        let size = store.row(new).unwrap().size;
        assert_eq!(store.prune(&limits(0, 0, 2 * size), 0).unwrap().clips, []);
        let pruned = store.prune(&limits(0, 0, 2 * size - 1), 0).unwrap();
        assert_eq!(pruned, Pruned { clips: vec![old], bytes: size });
        assert_eq!(folder.blobs().len(), 1);
        assert_eq!(store.prune(&limits(0, 0, 1), 0).unwrap().clips, [new]);
        assert!(folder.blobs().is_empty());
        check(&store);
    }

    #[test]
    fn a_new_start_removes_files_nobody_names() {
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        let clip = copy(&mut store, &large("kept"));
        let kept = folder.blobs();
        let blobs = folder.path().join(BLOBS);
        let orphan = "0123456789abcdef".repeat(4);
        for name in [&orphan, &format!("{orphan}.tmp"), "notes.txt"] {
            let file = fs::File::create(blobs.join(name)).unwrap();
            file.set_modified(SystemTime::now() - Duration::from_secs(2 * 60 * 60)).unwrap();
        }
        let young = "fedcba9876543210".repeat(4);
        fs::write(blobs.join(&young), "its clip is on the way").unwrap();
        drop(store);

        let store = Store::open(folder.path()).unwrap();
        let mut left = folder.blobs();
        assert!(left.remove("notes.txt"), "it is not ours");
        assert!(left.remove(&young), "another thread may be storing it");
        assert_eq!(left, kept);
        assert_eq!(store.text(clip).unwrap(), large("kept"));
    }
}
