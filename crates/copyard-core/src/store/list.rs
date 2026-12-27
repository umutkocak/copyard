//! Reading many clips.

use std::collections::HashSet;

use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params_from_iter};

use super::{
    Result, Store,
    filter::Filter,
    find, preview,
    read::{lossy, text_format},
};
use crate::{
    Beginning, ClipId, ClipRow, Counts, Format, GroupId, Kind, Millis, PREVIEW_CHARS, Page, Query, Sample,
    Scope, search, time,
};

/// The preview of a hit stays at the start of the text if the match is this close to it.
const VISIBLE_CHARS: usize = 80;
const VISIBLE_LINES: usize = 2;

const SAMPLE_CHARS: usize = 2_000;

impl Store {
    /// One slice of a list, newest first. Only the list for an app, [`Scope::For`], begins with
    /// what is usually pasted there.
    ///
    /// Every word of the query has to be somewhere in the text, title, note, file names or
    /// app name of a clip, or in the name of the site it is from. A word of one or two letters is only looked for in 3,000 clips:
    /// the newest ones, and on its own also all clips with a title or note.
    ///
    /// If a search finds more than 100 clips, its total is an estimate until the last page
    /// was read. In a list of more than 5,000 clips it goes by how often the words come up
    /// in the newest ones. It never makes a list end too early.
    pub fn page(&self, query: &Query, offset: usize, limit: usize) -> Result<Page> {
        // The writer must not change anything between reading the ids and the rows.
        let _snapshot = Transaction::new_unchecked(&self.conn, TransactionBehavior::Deferred)?;
        if !query.only.is_empty() {
            let within = self.within(query, usize::MAX)?;
            let ids = query.only.iter().filter(|id| within.contains(id)).skip(offset).take(limit);
            let rows = ids.map(|id| self.row(*id)).collect::<Result<_>>()?;
            return Ok(Page { rows, total: within.len(), usual: 0 });
        }
        let words = find::words(&query.text);
        if words.is_empty() {
            self.searches.take();
            if let Scope::For(app) = query.scope {
                return self.page_for(app, query, time::now(), offset, limit);
            }
            let filter = Filter::new(query);
            let total = filter.count(&self.conn)?;
            // Behind the last clip a filter lets through, SQLite would look for more.
            let limit = limit.min(total.saturating_sub(offset));
            let ids = self.ids(&filter, "", offset, limit)?;
            let rows = ids.into_iter().map(|id| self.row(ClipId(id))).collect::<Result<_>>()?;
            return Ok(Page { rows, total, usual: 0 });
        }

        let (ids, total) = self.find(query, offset, limit)?;
        let mut rows = Vec::with_capacity(ids.len());
        for id in ids {
            let mut row = self.row(ClipId(id))?;
            // The start of the text is still better than no list.
            if let Err(error) = self.show_match(&mut row, &words, &query.text) {
                log::warn!("clip {id} has no preview of the match: {error}");
            }
            rows.push(row);
        }
        Ok(Page { rows, total, usual: 0 })
    }

    /// Ids of the clips a filter lets through, newest first. `and` can add a condition.
    pub(super) fn ids(&self, filter: &Filter, and: &str, offset: usize, limit: usize) -> Result<Vec<i64>> {
        let sql = format!(
            "SELECT id FROM clips WHERE {} {and}
             ORDER BY used_at DESC, id DESC LIMIT ? OFFSET ?",
            filter.for_clips(),
        );
        let slice = [limit, offset].map(|clips| i64::try_from(clips).unwrap_or(i64::MAX));
        let ids = self
            .conn
            .prepare_cached(&sql)?
            .query_map(params_from_iter(filter.values().chain(slice)), |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(ids)
    }

    /// The newest clips that everything in a query except its text lets through.
    pub fn within(&self, query: &Query, limit: usize) -> Result<HashSet<ClipId>> {
        Ok(self.ids(&Filter::new(query), "", 0, limit)?.into_iter().map(ClipId).collect())
    }

    /// How many clips are before this one in the whole history. `None` if it is gone.
    pub fn place(&self, id: ClipId) -> Result<Option<usize>> {
        let place = self
            .conn
            .prepare_cached(
                "SELECT (SELECT count(*) FROM clips AS newer INDEXED BY clips_by_time
                         WHERE newer.deleted_at IS NULL AND newer.used_at >= clips.used_at
                             AND (newer.used_at > clips.used_at OR newer.id > clips.id))
                 FROM clips WHERE id = ? AND deleted_at IS NULL",
            )?
            .query_row([id.0], |row| row.get::<_, i64>(0))
            .optional()?;
        Ok(place.map(|place| place as usize))
    }

    /// Moves the preview of a hit to the first match, unless that can be seen already or
    /// is not in the text at all.
    fn show_match(&self, row: &mut ClipRow, words: &[String], query: &str) -> Result<()> {
        if is_visible(&row.preview, query) {
            return Ok(());
        }
        let body: String = self
            .conn
            .prepare_cached("SELECT body FROM texts WHERE clip = ?")?
            .query_row([row.id.0], |row| row.get(0))?;
        let first = words.iter().filter_map(|word| body.find(word.as_str())).min();
        if let Some(first) = first {
            // The body has one character for each one of the text, except for the marks. The
            // number of bytes says nothing.
            let before = body[..first].chars().count();
            let text = self.text(row.id)?;
            let mut letters = text.chars().enumerate().filter(|(_, c)| !search::is_mark(*c));
            let place = letters.nth(before).map_or(0, |(place, _)| place);
            row.preview = preview::around(&text, place).into();
        }
        Ok(())
    }

    pub fn counts(&self) -> Result<Counts> {
        let mut counts = Counts::default();
        let mut statement = self.conn.prepare_cached("SELECT group_id, kind, pinned, clips FROM tallies")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            let (group, kind): (i64, u8) = (row.get(0)?, row.get(1)?);
            let (pinned, clips): (bool, u32) = (row.get(2)?, row.get(3)?);
            counts.all += clips;
            counts.kinds[Kind::from_u8(kind) as usize] += clips;
            if pinned {
                counts.pinned += clips;
            }
            if group == 0 {
                counts.ungrouped += clips;
            }
        }
        counts.bytes = self.number("PRAGMA page_count")? * self.number("PRAGMA page_size")?
            + self.number(
                "SELECT ifnull(sum(size), 0)
                 FROM (SELECT DISTINCT file, size FROM payloads WHERE file IS NOT NULL)",
            )?;
        counts.topics = self.topic_counts()?;
        Ok(counts)
    }

    fn number(&self, sql: &str) -> Result<u64> {
        let number: i64 = self.conn.prepare_cached(sql)?.query_row([], |row| row.get(0))?;
        Ok(number as u64)
    }

    /// Images whose text was not looked for yet, newest first, with their PNG.
    pub fn images_without_text(&self, limit: usize) -> Result<Vec<(ClipId, Vec<u8>)>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT id FROM clips WHERE kind = 6 AND image_text IS NULL AND deleted_at IS NULL
             ORDER BY used_at DESC, id DESC",
        )?;
        let mut rows = statement.query([])?;
        let mut images = Vec::new();
        while images.len() < limit
            && let Some(row) = rows.next()?
        {
            let id = ClipId(row.get(0)?);
            match self.payload(id, &Format::Png) {
                Ok(png) => images.extend(png.map(|png| (id, png))),
                // One lost file must not hold up the images behind it.
                Err(error) => log::warn!("the image of clip {id} is missing: {error}"),
            }
        }
        Ok(images)
    }

    /// How the newest clips begin. What looks like a password is left out.
    pub fn beginnings(&self, limit: usize) -> Result<Vec<Beginning>> {
        let mut statement = self.conn.prepare_cached(
            "SELECT id, kind, CASE kind WHEN 6 THEN substr(image_text, 1, ?1) ELSE preview END,
                 trim(ifnull(title, '') || char(10) || ifnull(note, ''), char(10))
             FROM clips WHERE deleted_at IS NULL AND sensitive = 0
             ORDER BY used_at DESC, id DESC LIMIT ?2",
        )?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let clips = statement.query_map((PREVIEW_CHARS as i64, limit), |row| {
            Ok(Beginning {
                id: ClipId(row.get(0)?),
                kind: Kind::from_u8(row.get(1)?),
                text: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
                named: row.get(3)?,
            })
        })?;
        Ok(clips.collect::<rusqlite::Result<_>>()?)
    }

    /// Clips the user filed, newest first, at most `per_group` of each group.
    pub fn samples(&self, per_group: usize) -> Result<Vec<Sample>> {
        let mut newest = self.conn.prepare_cached(
            "SELECT used_at, id FROM clips WHERE group_id = ? AND deleted_at IS NULL
             ORDER BY used_at DESC, id DESC LIMIT ?",
        )?;
        let limit = i64::try_from(per_group).unwrap_or(i64::MAX);
        let mut filed: Vec<(Millis, i64)> = Vec::new();
        for group in self.groups()? {
            let clips = newest.query_map((group.id.0, limit), |row| Ok((row.get(0)?, row.get(1)?)))?;
            filed.extend(clips.collect::<rusqlite::Result<Vec<_>>>()?);
        }
        filed.sort_unstable_by(|a, b| b.cmp(a));
        filed.into_iter().map(|(_, id)| self.sample(ClipId(id))).collect()
    }

    fn sample(&self, id: ClipId) -> Result<Sample> {
        let mut statement = self.conn.prepare_cached(
            "SELECT clips.group_id, clips.kind, apps.key, clips.source_url, clips.image_text
             FROM clips LEFT JOIN apps ON apps.id = clips.app WHERE clips.id = ?",
        )?;
        let (mut sample, image_text) = statement.query_row([id.0], |row| {
            let sample = Sample {
                id,
                group: GroupId(row.get(0)?),
                kind: Kind::from_u8(row.get(1)?),
                app: row.get(2)?,
                source_url: row.get(3)?,
                text: String::new(),
            };
            Ok((sample, row.get::<_, Option<String>>(4)?))
        })?;
        let text = match text_format(sample.kind) {
            Some(format) => {
                // No character is longer than four bytes.
                let start = self.payload_start(id, &format, 4 * SAMPLE_CHARS as u32)?;
                lossy(start.unwrap_or_default())
            }
            None => image_text.unwrap_or_default(),
        };
        sample.text = preview::cut(&text, SAMPLE_CHARS).to_owned();
        Ok(sample)
    }
}

/// Whether one of the words of `query` is close to the start of a preview.
fn is_visible(preview: &str, query: &str) -> bool {
    let matches = search::matches(preview, query);
    let Some(first) = matches.first() else {
        return false;
    };
    let before = &preview[..first.start];
    before.chars().count() < VISIBLE_CHARS && before.matches('\n').count() < VISIBLE_LINES
}

#[cfg(test)]
mod tests {
    use super::{
        super::{
            picture::tests::png,
            tests::{Folder, app, capture, check, copy, ids, in_scope, large, list, stored},
        },
        *,
    };
    use crate::{Capture, KindSet, Payload};

    fn image(store: &mut Store, side: u32, at: Millis) -> ClipId {
        stored(store, &capture(vec![Payload::new(Format::Png, png(side, side))], at)).id
    }

    fn preview(store: &Store, text: &str) -> String {
        let query = Query { text: text.to_owned(), ..Query::default() };
        store.page(&query, 0, 1).unwrap().rows[0].preview.to_string()
    }

    #[test]
    fn an_empty_store_has_empty_lists() {
        let store = Store::in_memory().unwrap();
        for text in ["", "a", "abc"] {
            let query = Query { text: text.to_owned(), ..Query::default() };
            let page = store.page(&query, 0, 10).unwrap();
            assert_eq!((page.rows, page.total), (Vec::new(), 0));
        }
        let counts = store.counts().unwrap();
        assert_eq!(Counts { bytes: 0, ..counts }, Counts::default());
        assert_eq!(store.samples(5).unwrap(), []);
        assert_eq!(store.images_without_text(5).unwrap(), []);
    }

    #[test]
    fn pages_follow_each_other() {
        let mut store = Store::in_memory().unwrap();
        let mut clips: Vec<ClipId> =
            (0..25).map(|number| copy(&mut store, &format!("clip {number}"))).collect();
        clips.reverse();
        for text in ["", "clip"] {
            let query = Query { text: text.to_owned(), ..Query::default() };
            let page = |offset, limit| {
                let page = store.page(&query, offset, limit).unwrap();
                assert_eq!(page.total, 25);
                ids(&page)
            };
            assert_eq!(page(0, 10), clips[..10]);
            assert_eq!(page(10, 10), clips[10..20]);
            assert_eq!(page(20, 10), clips[20..]);
            assert_eq!(page(25, 10), []);
            assert_eq!(page(0, 0), []);
            assert_eq!(page(3, usize::MAX), clips[3..]);
            assert_eq!(page(usize::MAX, usize::MAX), []);
        }
    }

    #[test]
    fn clips_of_the_same_moment_have_an_order() {
        let mut store = Store::in_memory().unwrap();
        let mut clips = ["a", "b", "c"].map(|text| stored(&mut store, &Capture::text(text, 7)).id);
        clips.reverse();
        assert_eq!(list(&store, &Query::default()), clips);
    }

    #[test]
    fn a_clip_knows_its_place_in_the_history() {
        let mut store = Store::in_memory().unwrap();
        for (text, at) in [("a", 5), ("b", 7), ("c", 7), ("d", 7), ("e", 1), ("f", 9)] {
            stored(&mut store, &Capture::text(text, at));
        }
        let clips = list(&store, &Query::default());
        for (place, clip) in clips.iter().enumerate() {
            assert_eq!(store.place(*clip).unwrap(), Some(place));
        }
        store.delete(&clips[1..2], 10).unwrap();
        assert_eq!(store.place(clips[1]).unwrap(), None);
        assert_eq!(store.place(clips[4]).unwrap(), Some(3));
    }

    #[test]
    fn filters_work_alone_and_together() {
        let mut store = Store::in_memory().unwrap();
        let mut copied = Capture::text("plain", 1);
        copied.source = Some(app("mail", "Mail"));
        let plain = stored(&mut store, &copied);
        copied.payloads = vec![Payload::text("https://example.com/a")];
        copied.at = 2;
        let link = stored(&mut store, &copied).id;
        let other = copy(&mut store, "from elsewhere");
        let picture = image(&mut store, 4, 4);
        store.set_pinned(&[link, picture], true).unwrap();

        let all = Query::default();
        let kinds = KindSet::of(&[Kind::Link, Kind::Image]);
        assert_eq!(list(&store, &Query { kinds, ..all.clone() }), [picture, link]);
        assert_eq!(list(&store, &Query { app: plain.app, ..all.clone() }), [link, plain.id]);
        assert_eq!(list(&store, &Query { since: Some(3), ..all.clone() }), [picture, other]);
        assert_eq!(list(&store, &Query { since: Some(5), ..all.clone() }), []);
        assert_eq!(list(&store, &Query { until: Some(3), ..all.clone() }), [link, plain.id]);
        assert_eq!(list(&store, &Query { until: Some(1), ..all.clone() }), []);
        let a_day = Query { since: Some(2), until: Some(4), ..all.clone() };
        assert_eq!(list(&store, &a_day), [other, link]);
        assert_eq!(list(&store, &in_scope(Scope::Pinned)), [picture, link]);
        let mut query = Query { kinds, app: plain.app, since: Some(2), ..in_scope(Scope::Pinned) };
        assert_eq!(list(&store, &query), [link]);
        query.text = "example mail".to_owned();
        assert_eq!(list(&store, &query), [link]);
        query.until = Some(2);
        assert_eq!(list(&store, &query), []);
    }

    #[test]
    fn a_group_shows_what_is_nested_in_it() {
        let mut store = Store::in_memory().unwrap();
        let outer = store.add_group("Outer", Default::default(), None).unwrap();
        let middle = store.add_group("Middle", Default::default(), Some(outer)).unwrap();
        let inner = store.add_group("Inner", Default::default(), Some(middle)).unwrap();
        let clips = ["in outer", "in middle", "in inner", "nowhere"].map(|text| copy(&mut store, text));
        for (clip, group) in clips.into_iter().zip([outer, middle, inner]) {
            store.set_group(&[clip], Some(group)).unwrap();
        }

        let group = |group| list(&store, &in_scope(Scope::Group(group)));
        assert_eq!(group(outer), [clips[2], clips[1], clips[0]]);
        assert_eq!(group(middle), [clips[2], clips[1]]);
        assert_eq!(group(inner), [clips[2]]);
        assert_eq!(group(GroupId(99)), []);
        assert_eq!(list(&store, &in_scope(Scope::Ungrouped)), [clips[3]]);
        let query = Query { text: "in".to_owned(), ..in_scope(Scope::Group(middle)) };
        assert_eq!(list(&store, &query), [clips[2], clips[1]]);
        let query = Query { text: "middle".to_owned(), ..in_scope(Scope::Group(outer)) };
        assert_eq!(list(&store, &query), [clips[1]]);
    }

    #[test]
    fn the_numbers_of_the_sidebar() {
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        let empty = store.counts().unwrap().bytes;
        let clips = ["one", "two", "https://example.com/a"].map(|text| copy(&mut store, text));
        let picture = image(&mut store, 5, 9);
        let group = store.add_group("Work", Default::default(), None).unwrap();
        store.set_group(&[clips[0], picture], Some(group)).unwrap();
        store.set_pinned(&[clips[0], clips[1]], true).unwrap();

        let counts = store.counts().unwrap();
        assert_eq!((counts.all, counts.pinned, counts.ungrouped), (4, 2, 2));
        assert_eq!(counts.kinds, [2, 1, 0, 0, 0, 0, 1, 0]);
        store.delete(&clips, 10).unwrap();
        let counts = store.counts().unwrap();
        assert_eq!((counts.all, counts.pinned, counts.ungrouped), (1, 0, 0));
        assert_eq!(counts.kinds, [0, 0, 0, 0, 0, 0, 1, 0]);

        let long = large("on disk");
        copy(&mut store, &long);
        assert!(store.counts().unwrap().bytes >= empty + long.len() as u64);
        check(&store);
    }

    #[test]
    fn a_far_match_moves_the_preview() {
        let mut store = Store::in_memory().unwrap();
        let far = format!("start {}the İĞNE is here{}", "samanlık ".repeat(99), " end".repeat(500));
        copy(&mut store, &far);
        assert!(preview(&store, "").starts_with("start samanlık"));
        assert!(preview(&store, "sta").starts_with("start samanlık"));
        let moved = preview(&store, "ıgne");
        assert!(moved.starts_with("…samanlık ") && moved.contains(" the İĞNE is here"), "{moved}");
        assert_eq!(moved.chars().count(), PREVIEW_CHARS);
        // The first match counts, whichever word it belongs to.
        assert!(preview(&store, "igne start").starts_with("start samanlık"));
    }

    #[test]
    fn accents_of_their_own_do_not_hide_a_far_match() {
        let mut store = Store::in_memory().unwrap();
        copy(&mut store, &format!("{}the needle", "cafe\u{301} ".repeat(PREVIEW_CHARS)));
        let moved = preview(&store, "needle");
        assert!(moved.starts_with("…cafe\u{301} ") && moved.ends_with(" the needle"), "{moved}");
        assert!(moved.chars().count() < 2 * VISIBLE_CHARS, "{moved}");
    }

    #[test]
    fn a_match_on_a_later_line_moves_the_preview() {
        let mut store = Store::in_memory().unwrap();
        copy(&mut store, "first\nsecond\nthird\nfourth");
        assert_eq!(preview(&store, "second"), "first\nsecond\nthird\nfourth");
        assert_eq!(preview(&store, "third"), "…third\nfourth");
    }

    #[test]
    fn a_match_in_the_title_leaves_the_preview() {
        let mut store = Store::in_memory().unwrap();
        let text = "body ".repeat(300);
        let id = copy(&mut store, &text);
        store.set_title(id, "Needle").unwrap();
        assert!(preview(&store, "needle").starts_with("body body"));
    }

    #[test]
    fn images_wait_for_their_text() {
        let folder = Folder::new();
        let mut store = Store::open(folder.path()).unwrap();
        let images = [3, 4, 5].map(|side| image(&mut store, side, side.into()));
        copy(&mut store, "no image");
        let waiting = |store: &Store, limit| -> Vec<ClipId> {
            let images = store.images_without_text(limit).unwrap();
            assert!(images.iter().all(|(_, png)| png.starts_with(b"\x89PNG")));
            images.into_iter().map(|(id, _)| id).collect()
        };
        assert_eq!(waiting(&store, 2), [images[2], images[1]]);
        store.set_image_text(images[2], "").unwrap();
        store.delete(&[images[1]], 9).unwrap();
        assert_eq!(waiting(&store, 2), [images[0]]);
        assert_eq!(waiting(&store, 0), []);
    }

    #[test]
    fn only_some_clips_are_shown_in_their_order() {
        let mut store = Store::in_memory().unwrap();
        let clips = [1, 2, 3, 4].map(|number| copy(&mut store, &format!("clip {number}")));
        store.set_pinned(&clips[..2], true).unwrap();
        store.delete(&[clips[3]], 9).unwrap();
        let only = vec![clips[1], clips[3], clips[2], clips[0]];
        let query = Query { text: "word".into(), only, ..Query::default() };
        let page = |query: &Query, offset, limit| {
            let page = store.page(query, offset, limit).unwrap();
            (page.rows.iter().map(|row| row.id).collect::<Vec<_>>(), page.total)
        };
        assert_eq!(page(&query, 0, 9), (vec![clips[1], clips[2], clips[0]], 3));
        assert_eq!(page(&query, 1, 1), (vec![clips[2]], 3));
        let pinned = Query { scope: Scope::Pinned, ..query };
        assert_eq!(page(&pinned, 0, 9), (vec![clips[1], clips[0]], 2));

        let all = Query::default();
        assert_eq!(store.within(&all, 2).unwrap(), [clips[2], clips[1]].into());
        let pinned = Query { text: "word".into(), scope: Scope::Pinned, ..all };
        assert_eq!(store.within(&pinned, 9).unwrap(), [clips[0], clips[1]].into());
    }

    #[test]
    fn beginnings_are_what_the_newest_clips_are_about() {
        let mut store = Store::in_memory().unwrap();
        let old = copy(&mut store, "old");
        let long = copy(&mut store, &"word ".repeat(200));
        store.set_title(long, "A title").unwrap();
        store.set_note(long, "and a note").unwrap();
        copy(&mut store, concat!("ghp_", "16C7e42F292c6912E7710c838347Ae178B4a"));
        let picture = image(&mut store, 6, 90);
        let blank = image(&mut store, 7, 91);
        store.set_image_text(picture, "seen").unwrap();

        let clips = store.beginnings(4).unwrap();
        let ids: Vec<_> = clips.iter().map(|clip| clip.id).collect();
        assert_eq!(ids, [blank, picture, long, old]);
        assert_eq!((clips[0].kind, &*clips[0].text), (Kind::Image, ""));
        assert_eq!((&*clips[1].text, &*clips[1].named), ("seen", ""));
        assert_eq!((clips[2].text.len(), &*clips[2].named), (PREVIEW_CHARS, "A title\nand a note"));
        assert_eq!(store.beginnings(1).unwrap().len(), 1);
    }

    #[test]
    fn samples_come_from_every_group() {
        let mut store = Store::in_memory().unwrap();
        let busy = store.add_group("Busy", Default::default(), None).unwrap();
        let calm = store.add_group("Calm", Default::default(), None).unwrap();
        let mut copied = Capture::text("quiet", 1);
        copied.source = Some(app("mail", "Mail"));
        copied.source_url = Some("https://example.com/a".to_owned());
        let quiet = stored(&mut store, &copied).id;
        store.set_group(&[quiet], Some(calm)).unwrap();
        let clips = [1, 2, 3].map(|number| copy(&mut store, &format!("busy {number}")));
        store.set_group(&clips, Some(busy)).unwrap();
        let long = copy(&mut store, &"🙂ş".repeat(9_000));
        store.set_group(&[long], Some(busy)).unwrap();
        let picture = image(&mut store, 6, 90);
        store.set_image_text(picture, "seen").unwrap();
        store.set_group(&[picture], Some(calm)).unwrap();

        let samples = store.samples(2).unwrap();
        let found: Vec<_> = samples.iter().map(|sample| (sample.id, sample.group)).collect();
        assert_eq!(found, [(picture, calm), (long, busy), (clips[2], busy), (quiet, calm)]);
        assert_eq!((samples[0].kind, &*samples[0].text), (Kind::Image, "seen"));
        assert_eq!(samples[1].text, "🙂ş".repeat(1_000));
        assert_eq!((&*samples[3].text, samples[3].app.as_deref()), ("quiet", Some("mail")));
        assert_eq!(samples[3].source_url.as_deref(), Some("https://example.com/a"));
    }
}
