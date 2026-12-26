//! What is usually pasted into which app.

use rusqlite::{OptionalExtension, Transaction, TransactionBehavior, params_from_iter};

use super::{Result, Store, apps, filter::Filter};
use crate::{AppId, ClipId, ClipRow, Millis, Page, Query, Scope, SourceApp};

/// After this time a paste counts half, after twice the time a quarter, and so on.
const HALF_LIFE: Millis = 14 * 24 * 60 * 60 * 1000;

/// What was pasted once is forgotten after this time. Every doubling adds one half-life.
const FADES_AFTER: Millis = 2 * HALF_LIFE;

/// Clips remembered for one app.
const KEPT: usize = 100;

/// Clips in the first part of the list for an app. Each of them has a digit to paste it with.
const SHOWN: usize = 9;

/// A clip that is usually pasted into an app.
struct Usual {
    id: i64,
    /// Whether it was copied from the same app.
    copied_there: bool,
}

impl Store {
    /// Remembers that clips were pasted into an app, and returns whether it did. Passwords and
    /// keys are left out.
    pub fn note_pastes(&mut self, clips: &[ClipId], into: &SourceApp, now: Millis) -> Result<bool> {
        if into.key.is_empty() {
            return Ok(false);
        }
        let transaction = self.conn.transaction()?;
        let target = apps::remember(&transaction, into)?;
        let mut noted = 0;
        for clip in clips {
            let before: Option<Millis> = transaction
                .prepare_cached("SELECT worth FROM habits WHERE target = ? AND clip = ?")?
                .query_row((target, clip.0), |row| row.get(0))
                .optional()?;
            let worth = before.map_or(now, |before| together(before, now));
            noted += transaction
                .prepare_cached(
                    "INSERT OR REPLACE INTO habits (target, clip, worth)
                     SELECT ?, id, ? FROM clips WHERE id = ? AND sensitive = 0 AND deleted_at IS NULL",
                )?
                .execute((target, worth, clip.0))?;
        }
        // Without a commit, an app that is not needed is not remembered either.
        if noted == 0 {
            return Ok(false);
        }
        transaction
            .prepare_cached(
                "DELETE FROM habits WHERE target = ?1 AND clip NOT IN (
                     SELECT clip FROM habits WHERE target = ?1 AND worth > ?2
                     ORDER BY worth DESC, clip DESC LIMIT ?3
                 )",
            )?
            .execute((target, now - FADES_AFTER, KEPT as i64))?;
        transaction.commit()?;
        Ok(true)
    }

    /// Clips that are often pasted into an app, or were not long ago, the most usual ones first.
    pub fn usual(&self, app: AppId, now: Millis, limit: usize) -> Result<Vec<ClipRow>> {
        let _snapshot = Transaction::new_unchecked(&self.conn, TransactionBehavior::Deferred)?;
        let usual = self.usual_ids(app, &Filter::default(), now, limit)?;
        usual.into_iter().map(|clip| self.row(ClipId(clip.id))).collect()
    }

    fn usual_ids(&self, app: AppId, filter: &Filter, now: Millis, limit: usize) -> Result<Vec<Usual>> {
        // CROSS JOIN looks up every habit. Otherwise SQLite could walk through all clips.
        let sql = format!(
            "SELECT clips.id, ifnull(app = ?, 0) FROM habits CROSS JOIN clips ON clips.id = habits.clip
             WHERE target = ? AND worth > ? AND {}
             ORDER BY worth DESC, habits.clip DESC LIMIT ?",
            filter.for_clips(),
        );
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        let values = [app.0, app.0, now - FADES_AFTER].into_iter().chain(filter.values()).chain([limit]);
        let usual = self
            .conn
            .prepare_cached(&sql)?
            .query_map(params_from_iter(values), |row| {
                Ok(Usual { id: row.get(0)?, copied_there: row.get(1)? })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(usual)
    }

    /// One slice of the list for an app: what is usually pasted there, then everything else
    /// that was copied from it, newest first.
    pub(super) fn page_for(
        &self,
        app: AppId,
        query: &Query,
        now: Millis,
        offset: usize,
        limit: usize,
    ) -> Result<Page> {
        let wanted = Query { scope: Scope::All, ..query.clone() };
        let usual = self.usual_ids(app, &Filter::new(&wanted), now, SHOWN)?;
        let is_other_app = wanted.app.is_some_and(|wanted| wanted != app);
        let copied = Filter::new(&Query { app: Some(app), ..wanted });
        let copied_total = match is_other_app {
            true => 0,
            false => copied.count(&self.conn)? - usual.iter().filter(|clip| clip.copied_there).count(),
        };

        let mut ids: Vec<i64> = usual.iter().map(|clip| clip.id).skip(offset).take(limit).collect();
        let passed = offset.saturating_sub(usual.len());
        // Behind the last clip a filter lets through, SQLite would look for more.
        let left = (limit - ids.len()).min(copied_total.saturating_sub(passed));
        let listed: Vec<String> = usual.iter().map(|clip| clip.id.to_string()).collect();
        let others = format!("AND id NOT IN ({})", listed.join(", "));
        ids.extend(self.ids(&copied, &others, passed, left)?);
        let rows = ids.into_iter().map(|id| self.row(ClipId(id))).collect::<Result<_>>()?;
        Ok(Page { rows, total: usual.len() + copied_total, usual: usual.len() })
    }
}

/// The time at which a single paste would count as much as pastes at these two times together.
fn together(one: Millis, other: Millis) -> Millis {
    let apart = one.abs_diff(other) as f64 / HALF_LIFE as f64;
    let later = HALF_LIFE as f64 * (1. + (-apart).exp2()).log2();
    one.max(other) + later.round() as Millis
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::{
        super::{
            DATABASE,
            tests::{Folder, app, check, copy, ids, in_scope, list, stored},
        },
        *,
    };
    use crate::{Capture, Kind, KindSet};

    const DAY: Millis = 24 * 60 * 60 * 1000;
    const NOW: Millis = 1_800_000_000_000;

    /// A secret as far as the store can tell. It opens nothing.
    const TOKEN: &str = concat!("ghp_", "16C7e42F292c6912E7710c838347Ae178B4a");

    /// Pastes a clip into the browser some days before now, and returns the id of the browser.
    fn paste(store: &mut Store, clip: ClipId, days_ago: i64) -> AppId {
        store.note_pastes(&[clip], &app("browser", "Browser"), NOW - days_ago * DAY).unwrap();
        browser(store)
    }

    fn browser(store: &Store) -> AppId {
        store.apps().unwrap().into_iter().find(|app| &*app.key == "browser").unwrap().id
    }

    fn from_browser(store: &mut Store, text: &str) -> ClipId {
        let last = NOW - 100 * DAY + store.counts().unwrap().all as Millis;
        let source = Some(app("browser", "Browser"));
        stored(store, &Capture { source, ..Capture::text(text, last) }).id
    }

    fn usual(store: &Store, app: AppId, now: Millis) -> Vec<String> {
        let rows = store.usual(app, now, 1_000).unwrap();
        rows.iter().map(|row| row.preview.to_string()).collect()
    }

    fn habits(store: &Store) -> i64 {
        store.conn.query_row("SELECT count(*) FROM habits", [], |row| row.get(0)).unwrap()
    }

    #[test]
    fn what_is_pasted_often_or_was_lately_comes_first() {
        // How many days ago each clip was pasted. The clips are in the order they should have.
        type Case = &'static [(&'static str, &'static [i64])];
        let cases: [Case; 9] = [
            &[("ten times last month", &[30, 33, 36, 40, 43, 46, 50, 53, 56, 60]), ("once yesterday", &[1])],
            &[("today", &[0]), ("yesterday", &[1]), ("last week", &[7])],
            &[("twice today", &[0, 0]), ("once today", &[0])],
            &[("three times two weeks ago", &[14, 14, 14]), ("once today", &[0])],
            &[("once last week", &[7]), ("twice four weeks ago", &[28, 28])],
            &[("every day", &[0, 1, 2, 3, 4, 5, 6]), ("every week", &[0, 7, 14, 21, 28]), ("now", &[0])],
            &[("until today", &[0, 7, 14]), ("until last week", &[7, 14, 21])],
            // One paste is forgotten after four weeks, two after six.
            &[("four weeks", &[27])],
            &[("six weeks", &[41, 41])],
        ];
        let faded: [(&str, &[i64]); 3] =
            [("once", &[28]), ("twice", &[42, 42]), ("a lot, long ago", &[100, 100, 100, 100, 101, 102])];

        for case in cases {
            // The order of the pastes and of the clips must not matter.
            for backwards in [false, true] {
                let mut store = Store::in_memory().unwrap();
                let mut pastes: Vec<(ClipId, i64)> = Vec::new();
                for (name, days) in case.iter().rev().chain(&faded) {
                    let clip = copy(&mut store, name);
                    pastes.extend(days.iter().map(|days| (clip, *days)));
                }
                if !backwards {
                    pastes.sort_by_key(|(_, days)| -days);
                }
                let mut into = AppId(0);
                for (clip, days) in pastes {
                    into = paste(&mut store, clip, days);
                }
                let expected: Vec<&str> = case.iter().map(|(name, _)| *name).collect();
                assert_eq!(usual(&store, into, NOW), expected);
            }
        }
    }

    #[test]
    fn a_paste_counts_half_after_two_weeks() {
        assert_eq!(together(NOW, NOW), NOW + HALF_LIFE);
        assert_eq!(together(NOW, NOW - 1_000 * HALF_LIFE), NOW);

        // One by one is the same as all at once.
        let days = [90, 61, 60, 33, 32, 31, 9, 5, 5, 2, 1, 0];
        let worth = days.iter().map(|day| NOW - day * DAY).reduce(together).unwrap();
        let sum: f64 = days.iter().map(|day| (-day as f64 / 14.).exp2()).sum();
        let expected = NOW as f64 + sum.log2() * HALF_LIFE as f64;
        assert!((worth as f64 - expected).abs() < 100., "{worth} is not {expected}");
    }

    #[test]
    fn every_app_has_habits_of_its_own() {
        let mut store = Store::in_memory().unwrap();
        let (address, phone) = (copy(&mut store, "address"), copy(&mut store, "phone"));
        let into = paste(&mut store, address, 0);
        store.note_pastes(&[phone, address], &app("mail", "Mail"), NOW).unwrap();
        let mail = store.apps().unwrap().into_iter().find(|app| &*app.key == "mail").unwrap();

        assert_eq!(usual(&store, into, NOW), ["address"]);
        assert_eq!(usual(&store, mail.id, NOW).len(), 2);
        assert_eq!((&*mail.name, mail.count), ("Mail", 0));
        assert_eq!(store.usual(mail.id, NOW, 1).unwrap().len(), 1);
        assert_eq!(store.usual(AppId(99), NOW, 9).unwrap(), []);
        store.note_pastes(&[phone], &app("", "?"), NOW).unwrap();
        assert_eq!(store.apps().unwrap().len(), 2);
    }

    #[test]
    fn deleted_clips_take_their_habits_along() {
        let mut store = Store::in_memory().unwrap();
        let clips = ["one", "two", "three"].map(|text| copy(&mut store, text));
        assert!(store.note_pastes(&clips, &app("browser", "Browser"), NOW).unwrap());
        let into = browser(&store);
        store.set_pinned(&clips[2..], true).unwrap();
        assert_eq!(usual(&store, into, NOW).len(), 3);

        store.delete(&clips[..1], NOW).unwrap();
        assert_eq!(usual(&store, into, NOW), ["three", "two"]);
        store.restore(&clips[..1]).unwrap();
        assert_eq!(usual(&store, into, NOW).len(), 3);

        let cleared = store.clear_history(NOW).unwrap();
        assert_eq!(usual(&store, into, NOW), ["three"]);
        store.restore(&cleared).unwrap();
        assert_eq!(usual(&store, into, NOW).len(), 3);

        store.clear_history(NOW).unwrap();
        // A paste that was on its way while the clip was deleted.
        store.note_pastes(&clips[..1], &app("browser", "Browser"), NOW).unwrap();
        store.purge_deleted(NOW + 1).unwrap();
        assert_eq!(habits(&store), 1);
        check(&store);
    }

    #[test]
    fn secrets_have_no_habits() {
        let mut store = Store::in_memory().unwrap();
        let (token, note) = (copy(&mut store, TOKEN), copy(&mut store, "note"));
        assert!(!store.note_pastes(&[token], &app("browser", "Browser"), NOW).unwrap());
        assert_eq!((habits(&store), store.apps().unwrap().len()), (0, 0));

        let into = paste(&mut store, note, 0);
        assert_eq!(usual(&store, into, NOW), ["note"]);
        store.set_text(note, TOKEN).unwrap();
        assert_eq!(habits(&store), 0);
        store.set_text(note, "note again").unwrap();
        assert_eq!(usual(&store, into, NOW), [""; 0]);
    }

    #[test]
    fn only_so_many_clips_are_remembered_for_an_app() {
        let mut store = Store::in_memory().unwrap();
        let clips: Vec<ClipId> =
            (0..KEPT + 30).map(|number| copy(&mut store, &format!("{number} km"))).collect();
        let into = paste(&mut store, clips[0], 1);
        paste(&mut store, clips[0], 1);
        for clip in &clips[1..] {
            paste(&mut store, *clip, 0);
        }
        assert_eq!(habits(&store), KEPT as i64);
        assert_eq!(usual(&store, into, NOW)[0], "0 km");
        assert!(!usual(&store, into, NOW).contains(&"1 km".to_owned()));

        // Everything else has faded by the time of the next paste.
        paste(&mut store, clips[1], -100);
        assert_eq!(habits(&store), 1);
    }

    #[test]
    fn the_list_for_an_app_has_every_clip_once() {
        let mut store = Store::in_memory().unwrap();
        let elsewhere = ["address", "phone"].map(|text| copy(&mut store, text));
        let copied: Vec<ClipId> =
            (0..30).map(|number| from_browser(&mut store, &format!("result {number}"))).collect();
        copy(&mut store, "not for the browser");
        let into = browser(&store);
        let for_browser = in_scope(Scope::For(into));
        let page = |offset, limit| store.page_for(into, &for_browser, NOW, offset, limit).unwrap();
        assert_eq!((page(0, 0).total, page(0, 0).usual), (30, 0));

        for clip in [copied[4], elsewhere[1], elsewhere[1], elsewhere[0], elsewhere[0], elsewhere[0]] {
            store.note_pastes(&[clip], &app("browser", "Browser"), NOW).unwrap();
        }
        let mut expected = vec![elsewhere[0], elsewhere[1], copied[4]];
        expected.extend(copied.iter().rev().filter(|clip| **clip != copied[4]));
        let page = |offset, limit| store.page_for(into, &for_browser, NOW, offset, limit).unwrap();
        let all = page(0, 1_000);
        assert_eq!(ids(&all), expected);
        assert_eq!((all.total, all.usual), (32, 3));
        for size in 1..=33 {
            let pages = (0..=32).step_by(size).map(|offset| page(offset, size));
            let mut listed = Vec::new();
            for page in pages {
                assert_eq!((page.total, page.usual), (32, 3));
                listed.extend(ids(&page));
            }
            assert_eq!(listed, expected, "{size} at a time");
        }
        assert_eq!(ids(&page(40, 5)), []);
    }

    #[test]
    fn the_list_for_an_app_can_be_narrowed() {
        let mut store = Store::in_memory().unwrap();
        let link = copy(&mut store, "https://example.com/map");
        let words = from_browser(&mut store, "the map of the harbour");
        let other_link = from_browser(&mut store, "https://example.com/harbour");
        copy(&mut store, "a map for nobody");
        let into = paste(&mut store, link, 0);
        let mut from_mail = Capture::text("copied from a mail", NOW - 50 * DAY);
        from_mail.source = Some(app("mail", "Mail"));
        let from_mail = stored(&mut store, &from_mail);
        store.note_pastes(&[from_mail.id], &app("browser", "Browser"), NOW - DAY).unwrap();

        let narrowed = |query: Query| {
            let page = store.page_for(into, &query, NOW, 0, 100).unwrap();
            assert_eq!(page.total, page.rows.len());
            (ids(&page), page.usual)
        };
        let for_browser = in_scope(Scope::For(into));
        assert_eq!(narrowed(for_browser.clone()), (vec![link, from_mail.id, other_link, words], 2));
        let links = Query { kinds: KindSet::of(&[Kind::Link]), ..for_browser.clone() };
        assert_eq!(narrowed(links), (vec![link, other_link], 1));
        let mail = Query { app: from_mail.app, ..for_browser.clone() };
        assert_eq!(narrowed(mail), (vec![from_mail.id], 1));
        let itself = Query { app: Some(into), ..for_browser.clone() };
        assert_eq!(narrowed(itself), (vec![other_link, words], 0));

        // A search looks at both parts and nowhere else, newest first.
        let search = |text: &str| list(&store, &Query { text: text.to_owned(), ..for_browser.clone() });
        assert_eq!(search("map"), [words, link]);
        assert_eq!(search("harbour"), [other_link, words]);
        assert_eq!(search("ma").len(), 3);
        assert_eq!(search("nobody"), []);
    }

    #[test]
    fn a_database_without_habits_gets_them() {
        let folder = Folder::new();
        let conn = Connection::open(folder.path().join(DATABASE)).unwrap();
        conn.execute_batch(include_str!("schema.sql")).unwrap();
        conn.pragma_update(None, "user_version", 1).unwrap();
        conn.execute("INSERT INTO apps (key, name) VALUES ('browser', 'Browser')", []).unwrap();
        drop(conn);

        let mut store = Store::open(folder.path()).unwrap();
        let clip = copy(&mut store, "address");
        let into = paste(&mut store, clip, 0);
        assert_eq!(into, AppId(1));
        let reader = Store::open_reader(folder.path()).unwrap();
        assert_eq!(usual(&reader, into, NOW), ["address"]);
        drop(reader);
        check(&store);
    }
}
