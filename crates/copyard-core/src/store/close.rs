//! Words that are nearly the typed one, for searches with a typing mistake.
//!
//! One mistake leaves the letters before and after it as they are. So the index can say
//! which clips may hold a close word: those with the pieces of the word around the mistake,
//! wherever it is. In short words no piece may be left. There the newest clips are read as
//! well, whatever the index says.

use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use super::{Result, Store, filter::Filter, find};
use crate::Query;

/// Shorter words are close to too many others.
const MIN_LETTERS: usize = 4;

/// From this length on two mistakes are forgiven.
const LONG: usize = 8;

/// From this length on the start of a longer word counts too: `fatrua` finds `faturalar`.
const WITH_ENDINGS: usize = 5;

/// Nobody types longer words, they are pasted.
const MAX_LETTERS: usize = 32;

/// Clips that are read: the newest ones, and those with one set of pieces. A rare piece says
/// more than a common one, and with a limit for each set it is not lost among them.
const NEWEST: usize = 600;
const HITS: usize = 250;

/// The time for finding close words, with everything that belongs to it. More would be felt
/// while typing. The index is not asked any more when a bit more than half of it is over.
const PATIENCE: Duration = Duration::from_millis(10);

/// Close words that are offered.
const OFFERED: usize = 3;

/// What a search without hits may have meant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Close {
    /// The word nothing contains, as it was typed.
    pub typed: String,
    /// The words that are close to it, the closest and newest first, each with the search
    /// that has it in the place of the typed one. Never empty.
    pub words: Vec<(String, Query)>,
}

impl Store {
    /// Close words for a search that found nothing, if it has exactly one word that comes up
    /// nowhere. All words have hits within the limits of the query. Words of clips that look
    /// like a password are never told.
    pub fn close_to(&self, query: &Query) -> Result<Option<Close>> {
        self.close_within(PATIENCE, query)
    }

    fn close_within(&self, patience: Duration, query: &Query) -> Result<Option<Close>> {
        let start = Instant::now();
        let end = start + patience;
        let typed: Vec<&str> = query.text.split_whitespace().collect();
        let mut unknown = None;
        for (place, word) in typed.iter().enumerate() {
            // Whoever pastes a whole page into the search field made no typing mistake.
            if Instant::now() >= end {
                return Ok(None);
            }
            let everywhere = Query { text: (*word).to_owned(), ..Query::default() };
            if self.find(&everywhere, 0, 1)?.0.is_empty() && unknown.replace(place).is_some() {
                return Ok(None);
            }
        }
        let Some(place) = unknown else { return Ok(None) };
        let words = find::words(typed[place]);
        let [word] = &words[..] else { return Ok(None) };
        let Some(wanted) = Wanted::new(word) else { return Ok(None) };

        // The words were just read in clips that are there. Only other limits can rule them out.
        let everywhere = Query { text: typed[place].to_owned(), ..Query::default() } == *query;
        let mut offered: Vec<(String, Query)> = Vec::new();
        for word in self.close_words(start + patience.mul_f32(0.6), end, &wanted)? {
            // The search for `invoice` has `invoices` in it.
            if offered.iter().any(|(known, _)| word.contains(known.as_str())) {
                continue;
            }
            let mut words = typed.clone();
            words[place] = &word;
            let query = Query { text: words.join(" "), ..query.clone() };
            if everywhere || !self.find(&query, 0, 1)?.0.is_empty() {
                offered.push((word, query));
            }
            if offered.len() == OFFERED || (!offered.is_empty() && Instant::now() > end) {
                break;
            }
        }
        let close = Close { typed: typed[place].to_owned(), words: offered };
        Ok((!close.words.is_empty()).then_some(close))
    }

    /// Words close to the wanted one, the closest first, then the newest. Asks the index until
    /// `asked` and reads until `end`.
    fn close_words(&self, asked: Instant, end: Instant, wanted: &Wanted) -> Result<Vec<String>> {
        let mut found = Found::default();
        let newest = self.ids(&Filter::new(&Query::default()), "AND sensitive = 0", 0, NEWEST)?;
        self.read_words(&newest, wanted, end, &mut found)?;
        for mistakes in 1..=wanted.mistakes {
            let hits = self.clips_with_any(&wanted.pieces_left(mistakes), asked)?;
            self.read_words(&hits, wanted, end, &mut found)?;
            if found.has_within(mistakes) {
                break;
            }
        }
        Ok(found.in_order())
    }

    /// The newest clips with all the pieces of one of the sets.
    fn clips_with_any(&self, sets: &[Vec<String>], end: Instant) -> Result<Vec<i64>> {
        let mut hits = self
            .conn
            .prepare_cached("SELECT rowid FROM search WHERE search MATCH ? ORDER BY rowid DESC LIMIT ?")?;
        let mut clips: Vec<i64> = Vec::new();
        for set in sets {
            if Instant::now() > end {
                break;
            }
            let pieces: Vec<String> = set.iter().map(|piece| find::quoted(piece)).collect();
            let ids = hits.query_map((pieces.join(" AND "), HITS as i64), |row| row.get::<_, i64>(0))?;
            clips.extend(ids.collect::<rusqlite::Result<Vec<_>>>()?);
        }
        clips.sort_unstable_by_key(|clip| std::cmp::Reverse(*clip));
        clips.dedup();
        Ok(clips)
    }

    fn read_words(&self, clips: &[i64], wanted: &Wanted, end: Instant, found: &mut Found) -> Result<()> {
        let mut texts = self.conn.prepare_cached(
            "SELECT body, extra FROM texts JOIN clips ON clips.id = texts.clip
             WHERE clip = ? AND deleted_at IS NULL AND sensitive = 0",
        )?;
        for clip in clips {
            let mut rows = texts.query([clip])?;
            if let Some(row) = rows.next()? {
                for text in [row.get_ref(0)?.as_str(), row.get_ref(1)?.as_str()].into_iter().flatten() {
                    if !wanted.look_through(text, end, found) {
                        return Ok(());
                    }
                }
            }
        }
        Ok(())
    }
}

/// The close words found so far.
#[derive(Default)]
struct Found {
    /// The mistakes in each word, whether it goes on after it, and its place in the order
    /// of reading.
    words: HashMap<String, (usize, bool, usize)>,
}

impl Found {
    fn add(&mut self, word: &str, mistakes: usize, goes_on: bool) {
        let place = self.words.len();
        if let Some(known) = self.words.get_mut(word) {
            *known = (*known).min((mistakes, goes_on, known.2));
        } else {
            self.words.insert(word.to_owned(), (mistakes, goes_on, place));
        }
    }

    fn has_within(&self, mistakes: usize) -> bool {
        self.words.values().any(|(made, ..)| *made <= mistakes)
    }

    fn in_order(self) -> Vec<String> {
        let mut words: Vec<_> = self.words.into_iter().collect();
        words.sort_unstable_by_key(|(_, order)| *order);
        words.into_iter().map(|(word, _)| word).collect()
    }
}

/// The typed word.
struct Wanted {
    letters: Vec<char>,
    /// How many are forgiven.
    mistakes: usize,
    /// One bit for each letter that comes up.
    bits: u64,
}

impl Wanted {
    fn new(word: &str) -> Option<Wanted> {
        let letters: Vec<char> = word.chars().collect();
        let is_word =
            letters.iter().all(|c| c.is_alphanumeric()) && letters.iter().any(|c| c.is_alphabetic());
        if !is_word || !(MIN_LETTERS..=MAX_LETTERS).contains(&letters.len()) {
            return None;
        }
        let mistakes = if letters.len() < LONG { 1 } else { 2 };
        let bits = bits(&letters);
        Some(Wanted { letters, mistakes, bits })
    }

    /// For every place the mistakes can be in, the pieces around them. No mistake touches
    /// more than two letters next to each other.
    fn pieces_left(&self, mistakes: usize) -> Vec<Vec<String>> {
        let places = 0..self.letters.len() - 1;
        let mut sets = Vec::new();
        for first in places.clone() {
            if mistakes == 1 {
                let parts = [&self.letters[..first], &self.letters[first + 2..]];
                let pieces = pieces(&parts);
                if pieces.is_empty() {
                    sets.extend(self.without_guessing(first));
                }
                sets.push(pieces);
                continue;
            }
            for second in places.clone().skip(first + 2) {
                let parts =
                    [&self.letters[..first], &self.letters[first + 2..second], &self.letters[second + 2..]];
                sets.push(pieces(&parts));
            }
        }
        sets.retain(|set| !set.is_empty());
        sets.sort_unstable();
        sets.dedup();
        // A set with one of the others in it finds nothing more.
        let covers = |small: &Vec<String>, set: &Vec<String>| {
            small.len() < set.len() && small.iter().all(|piece| set.contains(piece))
        };
        let needed: Vec<bool> = sets.iter().map(|set| !sets.iter().any(|other| covers(other, set))).collect();
        let mut sets: Vec<_> =
            sets.into_iter().zip(needed).filter_map(|(set, needed)| needed.then_some(set)).collect();
        // Those that say the most go first, in case the time is short.
        sets.sort_by_key(|set| std::cmp::Reverse(set.len()));
        sets
    }

    /// The pieces of the words that come from swapping two letters or leaving one out.
    fn without_guessing(&self, place: usize) -> Vec<Vec<String>> {
        let mut swapped = self.letters.clone();
        swapped.swap(place, place + 1);
        let without = |place: usize| {
            let mut letters = self.letters.clone();
            letters.remove(place);
            letters
        };
        [swapped, without(place), without(place + 1)].iter().map(|letters| pieces(&[letters])).collect()
    }

    /// Collects the close words of a text. False when the time is over.
    fn look_through(&self, text: &str, end: Instant, found: &mut Found) -> bool {
        let (least, most) = (self.letters.len() - self.mistakes, self.letters.len() + self.mistakes);
        let mut letters = Vec::with_capacity(most);
        for (count, word) in text.split(|c: char| !c.is_alphanumeric()).enumerate() {
            if count % 512 == 511 && Instant::now() > end {
                return false;
            }
            if word.len() < least {
                continue;
            }
            letters.clear();
            // One more tells whether the word goes on.
            letters.extend(word.chars().take(most + 1));
            let goes_on = letters.len() > most;
            letters.truncate(most);
            if letters.len() < least || (self.bits & !bits(&letters)).count_ones() as usize > self.mistakes {
                continue;
            }
            if let Some((mistakes, length)) = self.compare(&letters, goes_on) {
                let cut = word.char_indices().nth(length).map_or(word.len(), |(at, _)| at);
                found.add(&word[..cut], mistakes, cut < word.len());
            }
        }
        Instant::now() <= end
    }

    /// The mistakes between the typed word and another one or its start, and the length of
    /// that start. `None` when there are too many.
    fn compare(&self, other: &[char], goes_on: bool) -> Option<(usize, usize)> {
        let typed = &self.letters;
        let mut before: Vec<usize> = Vec::new();
        let mut last: Vec<usize> = (0..=other.len()).collect();
        for row in 1..=typed.len() {
            let mut next = vec![row; other.len() + 1];
            for column in 1..=other.len() {
                let is_same = typed[row - 1] == other[column - 1];
                let changed = last[column - 1] + usize::from(!is_same);
                next[column] = changed.min(last[column] + 1).min(next[column - 1] + 1);
                let is_swapped = row > 1
                    && column > 1
                    && typed[row - 1] == other[column - 2]
                    && typed[row - 2] == other[column - 1];
                if is_swapped {
                    next[column] = next[column].min(before[column - 2] + 1);
                }
            }
            before = std::mem::replace(&mut last, next);
        }
        let whole = (!goes_on).then(|| (last[other.len()], other.len()));
        let has_start = typed.len() >= WITH_ENDINGS;
        let starts = (typed.len()..=other.len()).filter(|_| has_start).map(|length| (last[length], length));
        whole
            .into_iter()
            .chain(starts)
            .filter(|(mistakes, _)| *mistakes <= self.mistakes)
            .min_by_key(|(m, _)| *m)
    }
}

/// Three letters in a row of each part, the way the index has them.
fn pieces(parts: &[&[char]]) -> Vec<String> {
    let mut pieces: Vec<String> =
        parts.iter().flat_map(|part| part.windows(3)).map(|piece| piece.iter().collect()).collect();
    pieces.sort_unstable();
    pieces.dedup();
    pieces
}

fn bits(letters: &[char]) -> u64 {
    letters.iter().fold(0, |bits, letter| bits | 1 << (*letter as u32 % 64))
}

#[cfg(test)]
mod tests {
    use super::{super::tests::*, *};
    use crate::{Kind, KindSet, Scope};

    /// Tests are not about time, and the computer may be busy.
    const PLENTY: std::time::Duration = std::time::Duration::from_secs(60);

    fn close(store: &Store, text: &str) -> Vec<String> {
        let query = Query { text: text.to_owned(), ..Query::default() };
        let close = store.close_within(PLENTY, &query).unwrap();
        close.map(|close| close.words.into_iter().map(|(word, _)| word).collect()).unwrap_or_default()
    }

    fn compare(typed: &str, other: &str) -> Option<(usize, usize)> {
        let mut found = Found::default();
        Wanted::new(typed)?.look_through(other, Instant::now() + Duration::from_secs(9), &mut found);
        let (word, (mistakes, ..)) = found.words.into_iter().next()?;
        Some((mistakes, word.chars().count()))
    }

    #[test]
    fn mistakes_are_counted() {
        for (typed, other, expected) in [
            ("invocie", "invoice", Some((1, 7))),
            ("invoce", "invoice", Some((1, 7))),
            ("invooice", "invoice", Some((1, 7))),
            ("inwoice", "invoice", Some((1, 7))),
            ("invocie", "invoices", Some((1, 7))),
            ("fatrua", "faturalar", Some((1, 6))),
            ("inv0cie", "invoice", None),
            ("tset", "test", Some((1, 4))),
            ("tset", "testing", None),
            ("calender", "calendar", Some((1, 8))),
            ("acomodate", "accommodate", Some((2, 11))),
            ("refrigirater", "refrigerator", Some((2, 12))),
            ("test", "tent text", Some((1, 4))),
            ("abc", "abd", None),
            ("1234", "1235", None),
            ("a-bcd", "a-bce", None),
        ] {
            assert_eq!(compare(typed, other), expected, "{typed} {other}");
        }
    }

    #[test]
    fn no_place_for_a_mistake_is_forgotten() {
        for word in ["invoice", "calendar", "house", "refrigerator"] {
            let wanted = Wanted::new(word).unwrap();
            let letters: Vec<char> = word.chars().collect();
            for place in 0..letters.len() {
                let mut other = letters.clone();
                other[place] = 'x';
                let text: String = other.iter().collect();
                let left =
                    [&letters[..place.min(letters.len() - 2)], &letters[(place + 2).min(letters.len())..]];
                let is_found =
                    wanted.pieces_left(1).iter().any(|set| set.iter().all(|piece| text.contains(piece)));
                assert!(is_found || pieces(&left).is_empty(), "{text}");
            }
        }
    }

    #[test]
    fn a_mistake_finds_what_was_meant() {
        let mut store = Store::in_memory().unwrap();
        copy(&mut store, "The invoice for the harbour");
        copy(&mut store, "Faturalar ve takvim");
        copy(&mut store, "calendar 2026");
        for number in 0..700 {
            copy(&mut store, &format!("nothing else {number}"));
        }
        assert_eq!(close(&store, "invocie"), ["invoice"]);
        assert_eq!(close(&store, "INVOCİE"), ["invoice"]);
        assert_eq!(close(&store, "calender"), ["calendar"]);
        assert_eq!(close(&store, "fatrua"), ["fatura"]);
        assert_eq!(close(&store, "invocie harbour"), ["invoice"]);
        // Two unknown words are not a typing mistake, and neither is a known one.
        assert_eq!(close(&store, "invocie calender"), [""; 0]);
        assert_eq!(close(&store, "invoice calendar"), [""; 0]);
        assert_eq!(close(&store, "zeppelin"), [""; 0]);
        assert_eq!(close(&store, ""), [""; 0]);
        assert_eq!(close(&store, "\"inv OR"), [""; 0]);
    }

    #[test]
    fn a_long_search_does_not_take_long() {
        let mut store = Store::in_memory().unwrap();
        copy(&mut store, "invoice");
        let query = Query { text: "invocie".to_owned(), ..Query::default() };
        assert!(store.close_within(PLENTY, &query).unwrap().is_some());
        // Each word would be looked for, however many there are.
        assert_eq!(store.close_within(Duration::ZERO, &query).unwrap(), None);
    }

    #[test]
    fn the_closest_come_first_then_the_newest() {
        let mut store = Store::in_memory().unwrap();
        for text in ["statement", "bread", "break", "breaks", "statistics", "statementx"] {
            copy(&mut store, text);
        }
        assert_eq!(close(&store, "breac"), ["break", "bread"]);
        assert_eq!(close(&store, "statemant"), ["statement"]);
    }

    #[test]
    fn hits_stay_within_the_query() {
        let mut store = Store::in_memory().unwrap();
        copy(&mut store, "the bread");
        copy(&mut store, "https://example.com/break");
        let links = KindSet::of(&[Kind::Link]);
        let query = Query { text: "breac".to_owned(), kinds: links, ..Query::default() };
        let close = store.close_within(PLENTY, &query).unwrap().unwrap();
        assert_eq!(close.typed, "breac");
        assert_eq!(close.words, [("break".to_owned(), Query { text: "break".to_owned(), ..query })]);
        let query = Query { text: "breac".to_owned(), ..in_scope(Scope::Pinned) };
        assert_eq!(store.close_within(PLENTY, &query).unwrap(), None);
    }

    #[test]
    fn words_of_secrets_and_of_deleted_clips_are_not_told() {
        let mut store = Store::in_memory().unwrap();
        let secret = copy(&mut store, "sekretword");
        let deleted = copy(&mut store, "delightful");
        store.conn.execute("UPDATE clips SET sensitive = 1 WHERE id = ?", [secret.0]).unwrap();
        assert_eq!(close(&store, "sekretwrod"), [""; 0]);
        assert_eq!(close(&store, "delihgtful"), ["delightful"]);
        store.delete(&[deleted], 9).unwrap();
        assert_eq!(close(&store, "delihgtful"), [""; 0]);
    }
}
