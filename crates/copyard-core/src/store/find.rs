//! Searching.
//!
//! The index knows which texts hold any three letters in a row. A text with these pieces
//! of a word nearly always has the whole word too, but each hit is compared with the words
//! before it is shown. Words of one or two letters are not in the index. They are looked
//! for in the newest clips only.
//!
//! A common word can have many thousand hits and nobody looks at all of them. So the index
//! is read from the newest clip on, and only as far as a page needs it.

use std::collections::VecDeque;

use rusqlite::{CachedStatement, OptionalExtension, params_from_iter, types::Value};

use super::{Result, Store, filter::Filter, texts};
use crate::{Query, page};

/// How many clips are searched for a word the index does not know. The newest ones, and
/// on their own also all clips with a title or a note.
const NEWEST: usize = 3_000;

/// Clips that are looked for at once, even for a shorter page. A search that finds fewer
/// has an exact total from the start.
const AT_ONCE: usize = 100;

/// Clips a search goes through at first. A history of the default length is not longer,
/// so there all hits are counted. Tests take small steps to see more than one.
const STEP: usize = if cfg!(test) { 640 } else { 5_000 };

/// Hits the index is asked for at first.
const HITS: usize = STEP * 2 / 5;

/// Up to this many clips are looked up one by one.
const FEW: usize = STEP / 16;

/// With more pieces than this the index only gets slower.
const MAX_PIECES: usize = 24;

/// The last search, for its next page.
#[derive(Default)]
pub(super) struct Cache {
    /// The state of the database it belongs to.
    version: Option<(i64, u64)>,
    search: Option<Search>,
}

struct Search {
    query: Query,
    filter: Filter,
    words: Vec<Word>,
    /// Clips with all the words, newest first.
    found: Vec<i64>,
    /// How many clips were compared to find them, and how many may be at most.
    compared: usize,
    most: usize,
    /// The next clips to compare, newest first.
    waiting: VecDeque<i64>,
    /// Finds more of them, unless all are waiting already.
    walk: Option<Walk>,
}

/// A word of a query, folded.
struct Word {
    text: String,
    /// What stands for the site in the index, if the word is a host such as `github.com`.
    site: Option<String>,
}

/// Goes through a list from the newest clip on and picks the hits.
struct Walk {
    hits: Hits,
    /// How many clips are in the list, were passed, and were picked.
    clips: usize,
    passed: usize,
    picked: usize,
    is_filtered: bool,
    /// How many clips it could pick without a filter, if the index gave all hits at once.
    all: Option<usize>,
}

/// What the index answered so far.
struct Hits {
    /// What it is asked for, in its own language.
    wanted: String,
    ids: IdSet,
    count: usize,
    /// The index was not asked for clips with a smaller id yet. 0 when it was asked for all.
    known_from: i64,
}

impl Search {
    /// The number of clips with all the words. Until every hit was compared, the others
    /// are assumed to be as good as the ones before them.
    fn total(&self) -> usize {
        if self.waiting.is_empty() && self.walk.is_none() {
            return self.found.len();
        }
        let left = self.waiting.len() + self.walk.as_ref().map_or(0, Walk::left);
        let left = left.min(self.most - self.compared);
        let share = self.found.len() as f64 / self.compared as f64;
        self.found.len() + ((left as f64 * share).round() as usize).max(1)
    }
}

impl Walk {
    /// How many more clips it will pick. If nobody knows, it is assumed to go on as before.
    fn left(&self) -> usize {
        let share = self.picked as f64 / self.passed as f64;
        let as_before = (self.clips.saturating_sub(self.passed) as f64 * share).round() as usize;
        match self.all.map(|all| all.saturating_sub(self.picked)) {
            Some(left) if self.is_filtered => left.min(as_before),
            Some(left) => left,
            None => as_before,
        }
    }
}

/// The words of a query, folded.
pub(super) fn words(text: &str) -> Vec<String> {
    texts::searchable(text).split_whitespace().map(str::to_owned).collect()
}

impl Store {
    /// The ids of one slice of a search, newest first, and the number of all matches.
    pub(super) fn find(&self, query: &Query, offset: usize, limit: usize) -> Result<(Vec<i64>, usize)> {
        let mut cache = self.searches.borrow_mut();
        let version = Some(self.version()?);
        let known = cache.search.take().filter(|_| cache.version == version);
        let mut search = match known {
            Some(search) if search.query == *query => search,
            _ => self.search(query)?,
        };
        self.compare(&mut search, offset.saturating_add(limit).max(AT_ONCE))?;

        let page = search.found.iter().skip(offset).take(limit).copied().collect();
        let total = search.total();
        *cache = Cache { version, search: Some(search) };
        Ok((page, total))
    }

    /// Changes with every change of the database, no matter which connection makes it.
    fn version(&self) -> Result<(i64, u64)> {
        let others = self.conn.prepare_cached("PRAGMA data_version")?.query_row([], |row| row.get(0))?;
        Ok((others, self.conn.total_changes()))
    }

    fn search(&self, query: &Query) -> Result<Search> {
        let mut search = Search {
            query: query.clone(),
            filter: Filter::new(query),
            words: words(&query.text).into_iter().map(Word::new).collect(),
            found: Vec::new(),
            compared: 0,
            most: usize::MAX,
            waiting: VecDeque::new(),
            walk: None,
        };
        let Some(wanted) = in_index(&search.words) else {
            search.waiting = self.newest_or_named(&search.filter)?.into();
            return Ok(search);
        };

        let mut hits = Hits { wanted, ids: IdSet::default(), count: 0, known_from: i64::MAX };
        let newest = self.ask_index(&mut hits)?;
        if hits.known_from == 0 && hits.count <= FEW {
            search.waiting = self.newest_first(&newest, &search.filter)?.into();
        } else {
            search.walk = Some(self.walk(hits, &search.filter)?);
        }
        // A rare short word next to a common long one: comparing has to end somewhere.
        if search.words.iter().any(|word| word.text.chars().nth(2).is_none()) {
            search.most = NEWEST;
        }
        Ok(search)
    }

    /// Compares clips with the words until `needed` are found or none is left.
    fn compare(&self, search: &mut Search, needed: usize) -> Result<()> {
        let mut text = self.conn.prepare_cached("SELECT body, extra FROM texts WHERE clip = ?")?;
        while search.found.len() < needed {
            let Some(id) = self.next_hit(search)? else {
                break;
            };
            search.compared += 1;
            if has_words(&mut text, id, &search.words)? {
                search.found.push(id);
            }
        }
        Ok(())
    }

    fn next_hit(&self, search: &mut Search) -> Result<Option<i64>> {
        if search.compared == search.most {
            search.waiting.clear();
            search.walk = None;
        }
        while search.waiting.is_empty()
            && let Some(walk) = &mut search.walk
        {
            let (picked, is_over) = self.step(walk, &search.filter)?;
            search.waiting = picked.into();
            if is_over {
                search.walk = None;
            }
        }
        Ok(search.waiting.pop_front())
    }

    fn walk(&self, hits: Hits, filter: &Filter) -> Result<Walk> {
        let all = if hits.known_from == 0 { Some(hits.count - self.count_deleted(&hits.ids)?) } else { None };
        Ok(Walk {
            hits,
            clips: filter.count(&self.conn)?,
            passed: 0,
            picked: 0,
            is_filtered: !filter.is_empty(),
            all,
        })
    }

    /// The hits in the next part of a list, and whether the walk is over.
    fn step(&self, walk: &mut Walk, filter: &Filter) -> Result<(Vec<i64>, bool)> {
        // SQLite steps over the clips that were passed before, which costs time too. So
        // each part is as long as all the ones before it.
        let length = walk.passed.max(STEP);
        let mut clips = self.ids(filter, "", walk.passed, length)?;
        let is_last = clips.len() < length;
        walk.passed += clips.len();

        // A clip that was used again is among the newest with an old id. A few of those are
        // compared without asking the index.
        while clips.iter().filter(|id| **id < walk.hits.known_from).count() > FEW {
            self.ask_index(&mut walk.hits)?;
        }
        clips.retain(|id| *id < walk.hits.known_from || walk.hits.ids.contains(*id));
        walk.picked += clips.len();
        Ok((clips, is_last || walk.all == Some(walk.picked)))
    }

    /// Reads as many more hits as there are already, from the largest id down. Includes
    /// deleted clips, which can still come back.
    fn ask_index(&self, hits: &mut Hits) -> Result<Vec<i64>> {
        let limit = hits.count.max(HITS);
        let ids: Vec<i64> = self
            .conn
            .prepare_cached(
                "SELECT rowid FROM search WHERE search MATCH ? AND rowid < ?
                 ORDER BY rowid DESC LIMIT ?",
            )?
            .query_map((&hits.wanted, hits.known_from, limit as i64), |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        hits.ids.extend(&ids);
        hits.count += ids.len();
        hits.known_from = match ids.last() {
            Some(last) if ids.len() == limit => *last,
            _ => 0,
        };
        Ok(ids)
    }

    fn count_deleted(&self, hits: &IdSet) -> Result<usize> {
        let mut statement = self.conn.prepare_cached("SELECT id FROM clips WHERE deleted_at IS NOT NULL")?;
        let mut rows = statement.query([])?;
        let mut count = 0;
        while let Some(row) = rows.next()? {
            count += usize::from(hits.contains(row.get(0)?));
        }
        Ok(count)
    }

    /// The hits a filter lets through, newest first.
    fn newest_first(&self, hits: &[i64], filter: &Filter) -> Result<Vec<i64>> {
        // CROSS JOIN looks up every hit. Otherwise SQLite could walk through all clips.
        let sql = format!(
            "SELECT clips.id FROM json_each(?) AS hits CROSS JOIN clips ON clips.id = hits.value
             WHERE {} ORDER BY used_at DESC, clips.id DESC",
            filter.for_clips(),
        );
        let hits = Value::from(serde_json::Value::from(hits).to_string());
        let values = [hits].into_iter().chain(filter.values().map(Value::from));
        let ids = self
            .conn
            .prepare_cached(&sql)?
            .query_map(params_from_iter(values), |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(ids)
    }

    fn newest_or_named(&self, filter: &Filter) -> Result<Vec<i64>> {
        let mut newest = self.ids(filter, "", 0, NEWEST)?;
        if newest.len() == NEWEST {
            let mut known = IdSet::default();
            known.extend(&newest);
            let is_named = "AND (title IS NOT NULL OR note IS NOT NULL)";
            let named = self.ids(filter, is_named, 0, usize::MAX)?;
            // All the others are older, so this keeps the order.
            newest.extend(named.into_iter().filter(|id| !known.contains(*id)));
        }
        Ok(newest)
    }
}

impl Word {
    fn new(text: String) -> Word {
        Word { site: page::sought(&text), text }
    }

    fn is_in(&self, body: &str, extra: &str) -> bool {
        body.contains(self.text.as_str())
            || extra.contains(self.text.as_str())
            || self.site.as_ref().is_some_and(|site| extra.contains(site.as_str()))
    }
}

/// What the index is asked for to find all the words. `None` if it knows none of them.
fn in_index(words: &[Word]) -> Option<String> {
    let all = |pieces: Vec<&str>| pieces.into_iter().map(quoted).collect::<Vec<_>>().join(" AND ");
    let plain = words.iter().filter(|word| word.site.is_none()).map(|word| word.text.as_str());
    let mut wanted = vec![all(pieces(plain))];
    for Word { text, site } in words {
        if let Some(site) = site {
            wanted.push(format!(
                "(({}) OR ({}))",
                all(pieces([text.as_str()])),
                all(pieces([site.as_str()]))
            ));
        }
    }
    wanted.retain(|part| !part.is_empty());
    (!wanted.is_empty()).then(|| wanted.join(" AND "))
}

/// A piece as a string in the language of the index.
pub(super) fn quoted(piece: &str) -> String {
    format!("\"{}\"", piece.replace('"', "\"\""))
}

/// Three letters in a row, the way the index has them. Every second place in a word is
/// enough: the places between would keep out a few more wrong hits, but asking for them
/// takes longer than comparing those hits.
fn pieces<'a>(words: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let mut pieces = Vec::new();
    for word in words {
        let places: Vec<usize> = word.char_indices().map(|(at, _)| at).chain([word.len()]).collect();
        let last = places.len().saturating_sub(4);
        for (place, ends) in places.windows(4).enumerate() {
            let piece = &word[ends[0]..ends[3]];
            let is_needed = place.is_multiple_of(2) || place == last;
            if is_needed && pieces.len() < MAX_PIECES && !pieces.contains(&piece) {
                pieces.push(piece);
            }
        }
    }
    pieces
}

fn has_words(text: &mut CachedStatement<'_>, id: i64, words: &[Word]) -> Result<bool> {
    let found = text.query_row([id], |row| {
        let (body, extra) = (row.get_ref(0)?.as_str()?, row.get_ref(1)?.as_str()?);
        Ok(words.iter().all(|word| word.is_in(body, extra)))
    });
    Ok(found.optional()?.unwrap_or(false))
}

/// A set of ids with one bit for each possible one, because looking up a hundred thousand
/// clips has to take no time.
#[derive(Default)]
struct IdSet(Vec<u64>);

impl IdSet {
    fn extend(&mut self, ids: &[i64]) {
        let last = ids.iter().copied().max().unwrap_or(0) as usize;
        let length = self.0.len().max(last / 64 + 1);
        self.0.resize(length, 0);
        for id in ids {
            self.0[*id as usize / 64] |= 1 << (id % 64);
        }
    }

    fn contains(&self, id: i64) -> bool {
        self.0.get(id as usize / 64).is_some_and(|bits| bits >> (id % 64) & 1 == 1)
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Reverse;

    use super::{
        super::tests::{app, capture, check, copy, ids, search, stored},
        *,
    };
    use crate::{Capture, ClipId, Format, Millis, Payload, Scope};

    #[test]
    fn pieces_are_three_characters_long() {
        for (text, expected) in [
            ("invoice", &["inv", "voi", "ice"][..]),
            ("invoices", &["inv", "voi", "ice", "ces"]),
            ("ab abc sis", &["abc", "sis"]),
            ("aaaaaa", &["aaa"]),
            ("🙂🙂🙃 e", &["🙂🙂🙃"]),
            ("", &[]),
        ] {
            assert_eq!(pieces(text.split(' ')), expected);
        }
        assert_eq!(pieces([&*"0123456789".repeat(9)]).len(), 6);
        let long: String = (0..500).map(|n| format!("{n}")).collect();
        assert_eq!(pieces([&*long]).len(), MAX_PIECES);
    }

    #[test]
    fn the_index_is_asked_for_words_or_sites() {
        let asked = |text: &str| {
            in_index(&words(text).into_iter().map(Word::new).collect::<Vec<_>>()).unwrap_or_default()
        };
        assert_eq!(asked("abc de"), r#""abc""#);
        assert_eq!(asked("de"), "");
        assert_eq!(asked("x.com"), r#"(("x.c" AND "com") OR ("⌂x⌂"))"#);
        assert_eq!(asked("abc t.co"), r#""abc" AND (("t.c" AND ".co") OR ("⌂t⌂"))"#);
    }

    #[test]
    fn a_site_finds_what_was_copied_there() {
        let mut store = Store::in_memory().unwrap();
        let mut from = |text: &str, page: &str| {
            let page = Some(page.to_owned());
            stored(&mut store, &Capture { source_url: page, ..Capture::text(text, 1) }).id
        };
        let answer = from("Use a trigger", "https://stackoverflow.com/questions/1");
        let plan = from("The plan", "https://docs.google.com/document/d/1");
        let short = from("A post", "https://x.com/someone");
        let link = copy(&mut store, "see https://x.com/other and stackoverflow.com");
        for (text, expected) in [
            ("stackoverflow", &[link, answer][..]),
            ("StackOverflow.com", &[link, answer]),
            ("trigger stackoverflow.com", &[answer]),
            ("google", &[plan]),
            ("google.com", &[plan]),
            ("docs.google.com", &[plan]),
            ("drive.google.com", &[]),
            ("goo.gl", &[]),
            ("x.com", &[link, short]),
            ("com", &[link]),
        ] {
            assert_eq!(search(&store, text), expected, "{text}");
        }
    }

    #[test]
    fn a_set_knows_its_ids() {
        let mut set = IdSet::default();
        assert!(!set.contains(0));
        set.extend(&[1_000, 64]);
        set.extend(&[63, 1]);
        set.extend(&[]);
        for id in 0..2_000 {
            assert_eq!(set.contains(id), [1, 63, 64, 1_000].contains(&id), "{id}");
        }
    }

    #[test]
    fn case_and_accents_do_not_matter() {
        let mut store = Store::in_memory().unwrap();
        let clip = copy(&mut store, "İSTANBUL'da ılık bir çay, ŞEKER ve göğüs");
        for text in ["istanbul", "ISTANBUL", "İstanbul", "ıstanbul", "ILIK", "ilik", "cay"] {
            assert_eq!(search(&store, text), [clip], "{text}");
        }
        for text in ["şeker", "SEKER", "gogus", "GÖĞÜS", "  çay   İSTANBUL ", "k"] {
            assert_eq!(search(&store, text), [clip], "{text}");
        }
        assert_eq!(search(&store, "ankara"), []);
        assert_eq!(search(&store, "istanbul ankara"), []);
    }

    #[test]
    fn a_word_is_found_wherever_it_is() {
        let mut store = Store::in_memory().unwrap();
        let mut copied = Capture::text("the text", 1);
        copied.source = Some(app("c:\\chrome.exe", "Google Chrome"));
        let clip = stored(&mut store, &copied).id;
        store.set_title(clip, "Quarterly plan").unwrap();
        store.set_note(clip, "ask Zeynep").unwrap();
        let files = Payload::new(Format::Files, *b"/home/me/budget.ods");
        let files = stored(&mut store, &capture(vec![files], 2)).id;

        for text in ["text", "quarterly", "zeynep", "chrome", "zeynep text plan google", "an"] {
            assert_eq!(search(&store, text), [clip], "{text}");
        }
        assert_eq!(search(&store, "budget home"), [files]);
        assert_eq!(search(&store, "chrome.exe"), [], "the key is not shown anywhere");

        store.set_title(clip, "").unwrap();
        store.set_note(clip, "other").unwrap();
        assert_eq!(search(&store, "quarterly"), []);
        assert_eq!(search(&store, "zeynep"), []);
        assert_eq!(search(&store, "other"), [clip]);
        check(&store);
    }

    #[test]
    fn signs_are_ordinary_letters() {
        let mut store = Store::in_memory().unwrap();
        let percent = copy(&mut store, "100% sure");
        let under = copy(&mut store, "snake_case");
        let quoted = copy(&mut store, "she said \"stop*\" AND left");
        let zero = copy(&mut store, "null\0byte");
        assert_eq!(search(&store, "%"), [percent]);
        assert_eq!(search(&store, "0% "), [percent]);
        assert_eq!(search(&store, "_"), [under]);
        assert_eq!(search(&store, "snakeXcase"), []);
        assert_eq!(search(&store, "\""), [quoted]);
        assert_eq!(search(&store, "\"stop"), [quoted]);
        assert_eq!(search(&store, "stop* and"), [quoted]);
        assert_eq!(search(&store, "\"\"\""), []);
        assert_eq!(search(&store, "null"), [zero]);
        assert_eq!(search(&store, "byte\0null"), [zero]);
        assert_eq!(search(&store, "\0").len(), 4);
    }

    #[test]
    fn accents_of_their_own_are_no_obstacle() {
        let mut store = Store::in_memory().unwrap();
        let apart = copy(&mut store, "s\u{327}eker, cafe\u{301}s, i\u{307}stanbul");
        let whole = copy(&mut store, "şeker, cafés, İstanbul");
        for text in ["seker", "şeker", "s\u{327}eker", "cafés", "CAFE\u{301}S", "istanbul", "I\u{307}STANBUL"]
        {
            assert_eq!(search(&store, text), [whole, apart], "{text}");
        }
        check(&store);
    }

    #[test]
    fn pieces_in_the_wrong_order_are_no_match() {
        let mut store = Store::in_memory().unwrap();
        // Has every piece of "abcd", but not the word.
        copy(&mut store, "bcd abc");
        let clip = copy(&mut store, "abcd");
        assert_eq!(search(&store, "abcd"), [clip]);
    }

    /// Reads all pages of a search. Returns the first total and all ids.
    fn read_all(store: &Store, query: &Query) -> (usize, Vec<ClipId>) {
        let first = store.page(query, 0, 80).unwrap();
        let mut found = ids(&first);
        let mut total = first.total;
        while found.len() < total {
            let page = store.page(query, found.len(), 80).unwrap();
            total = page.total;
            found.extend(ids(&page));
        }
        assert_eq!(total, found.len());
        (first.total, found)
    }

    #[test]
    fn a_long_search_finds_what_looking_at_every_clip_finds() {
        let mut store = Store::in_memory().unwrap();
        let group = store.add_group("Work", Default::default(), None).unwrap();
        // "bcd abc" has every piece of "abcd", but not the word.
        let texts = ["abcd", "bcd abc", "abcd xy", "nothing"];
        let mut clips: Vec<(Millis, ClipId, &str)> = Vec::new();
        for number in 0..2_400 {
            let text = texts[number * 7 % 11 % texts.len()];
            clips.push((0, copy(&mut store, &format!("{text} {number}")), text));
        }
        for (number, clip) in clips.iter_mut().enumerate() {
            clip.0 = store.row(clip.1).unwrap().used_at;
            if number % 5 == 0 {
                clip.0 = 1_000_000 + (number * 37 % 1_000) as Millis;
                let sql = "UPDATE clips SET used_at = ? WHERE id = ?";
                store.conn.execute(sql, (clip.0, clip.1.0)).unwrap();
            }
        }
        let filed: Vec<ClipId> = clips.iter().skip(300).map(|clip| clip.1).collect();
        store.set_group(&filed, Some(group)).unwrap();
        let deleted = clips.split_off(2_300);
        store.delete(&deleted.iter().map(|clip| clip.1).collect::<Vec<_>>(), 9).unwrap();
        clips.sort_by_key(|clip| Reverse((clip.0, clip.1)));

        for scope in [Scope::All, Scope::Group(group)] {
            for (text, words) in [("abcd", &["abcd"][..]), ("ABCD xy", &["abcd", "xy"])] {
                let expected: Vec<ClipId> = clips
                    .iter()
                    .filter(|clip| words.iter().all(|word| clip.2.contains(word)))
                    .filter(|clip| scope == Scope::All || filed.contains(&clip.1))
                    .map(|clip| clip.1)
                    .collect();
                let query = Query { text: text.to_owned(), scope, ..Query::default() };
                let (estimate, found) = read_all(&store, &query);
                assert_eq!(found, expected, "{text} in {scope:?}");
                assert!(estimate.abs_diff(found.len()) < found.len() / 10, "{estimate} for {text}");
            }
        }
    }

    #[test]
    fn a_total_is_exact_while_the_index_knows_all_hits() {
        let mut store = Store::in_memory().unwrap();
        let group = store.add_group("Work", Default::default(), None).unwrap();
        // Rare in the old clips and common in the new ones.
        let is_hit = |number: &usize| number.is_multiple_of(if *number < 1_500 { 40 } else { 4 });
        let clips: Vec<ClipId> = (0..2_000)
            .map(|number| {
                let word = if is_hit(&number) { "hit" } else { "other" };
                copy(&mut store, &format!("{word} {number}"))
            })
            .collect();
        store.set_group(&clips, Some(group)).unwrap();
        store.delete(&clips[1_900..], 9).unwrap();

        let expected = (0..1_900).filter(is_hit).count();
        assert!(expected > AT_ONCE && expected < HITS);
        for scope in [Scope::All, Scope::Group(group)] {
            let query = Query { text: "hit".to_owned(), scope, ..Query::default() };
            let page = store.page(&query, 0, 10).unwrap();
            assert_eq!(page.total, expected, "{scope:?}");
        }
    }

    #[test]
    fn a_page_far_down_is_the_same_without_the_ones_before() {
        let mut store = Store::in_memory().unwrap();
        let mut clips: Vec<ClipId> =
            (0..1_200).map(|number| copy(&mut store, &format!("clip {number}"))).collect();
        clips.reverse();
        let query = Query { text: "clip".to_owned(), ..Query::default() };
        let page = store.page(&query, 1_100, 80).unwrap();
        assert_eq!((page.total, ids(&page)), (1_200, clips[1_100..1_180].to_vec()));
        assert_eq!(ids(&store.page(&query, 0, 3).unwrap()), clips[..3]);
        assert_eq!(ids(&store.page(&query, 1_190, 80).unwrap()), clips[1_190..]);
    }

    #[test]
    fn short_words_look_at_the_newest_and_the_named_clips() {
        let mut store = Store::in_memory().unwrap();
        let old =
            ["xy hidden", "xy titled", "xy noted", "xy gone", "filler qz"].map(|text| copy(&mut store, text));
        store.set_title(old[1], "Title").unwrap();
        store.set_note(old[2], "Note").unwrap();
        store.set_title(old[3], "Title").unwrap();
        for number in 0..NEWEST - 1 {
            copy(&mut store, &format!("filler {number}"));
        }
        let newest = copy(&mut store, "new xy");
        store.set_title(newest, "Title").unwrap();
        store.delete(&[old[3]], 9).unwrap();

        assert_eq!(search(&store, "xy"), [newest, old[2], old[1]]);
        // The index knows the longer word, and the short one has to be there too.
        assert_eq!(search(&store, "hidden xy"), [old[0]]);
        assert_eq!(search(&store, "hidden q"), []);
        store.touch(old[0], 1 << 40).unwrap();
        assert_eq!(search(&store, "xy"), [old[0], newest, old[2], old[1]]);

        // Common long words do not make it look any further.
        assert_eq!(search(&store, "filler qz"), []);
        store.touch(old[4], 1 << 40).unwrap();
        assert_eq!(search(&store, "filler qz"), [old[4]]);
    }

    #[test]
    fn a_change_shows_in_a_search_that_was_made_before() {
        let mut store = Store::in_memory().unwrap();
        let clips = ["note a", "note b"].map(|text| copy(&mut store, text));
        assert_eq!(search(&store, "note"), [clips[1], clips[0]]);
        store.touch(clips[0], 50).unwrap();
        assert_eq!(search(&store, "note"), [clips[0], clips[1]]);
        store.delete(&[clips[0]], 51).unwrap();
        assert_eq!(search(&store, "note"), [clips[1]]);
        store.restore(&[clips[0]]).unwrap();
        store.set_text(clips[1], "gone").unwrap();
        assert_eq!(search(&store, "note"), [clips[0]]);
        assert_eq!(search(&store, "gone"), [clips[1]]);
    }

    #[test]
    fn a_pasted_text_can_be_searched_for() {
        let mut store = Store::in_memory().unwrap();
        let text = "Bir gün, uzun bir metin kopyaladım. ".repeat(300);
        let clip = copy(&mut store, &text);
        copy(&mut store, "Bir gün");
        assert_eq!(search(&store, &text), [clip]);
        assert_eq!(search(&store, &"x".repeat(10_000)), [] as [ClipId; 0]);
    }
}
