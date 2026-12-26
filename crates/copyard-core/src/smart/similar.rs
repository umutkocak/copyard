//! Finds clips by what they mean, for a search whose words are in none of them.
//!
//! A clip becomes one vector, the average of its words, and so does the search. The closer two
//! vectors point, the more their texts have to do with each other.
//!
//! These are guesses. In a test with 78 questions in Turkish and English whose words were in none
//! of 96 clips, nearly half found a right clip, and six of ten shown clips were right. With a
//! thousand unrelated clips more, four of ten found a right one, and a third were right.

use std::sync::Arc;

use super::{WordVectors, subject};
use crate::{Beginning, ClipId};

/// Clips further away than this have nothing to do with a search.
const CLOSE: f32 = 0.16;

/// How far a clip has to stand out from all the others, as a part of what chance alone does in
/// a history of this length.
const STANDS_OUT: f32 = 1.1;

/// How close clips usually are to a search they have nothing to do with. For the first days of a
/// history, this counts like so many clips of each.
const USUAL: [f32; 3] = [-0.06, 0.01, 0.08];
const FIRST_DAYS: usize = 7;

/// Nobody wants to look through more guesses than this.
const MOST: usize = 3;

/// From this closeness on, a word of a clip says why the clip was found.
const SAME: f32 = 0.45;

/// What a stored number of this size stands for.
const ONE: f32 = 127.0;

/// What the clips of a history mean.
pub struct Meanings {
    words: Arc<WordVectors>,
    clips: Vec<ClipId>,
    /// One vector after the other, in the order of the clips.
    vectors: Vec<i8>,
}

impl Meanings {
    /// Clips without a word the table knows cannot be found.
    pub fn new(words: Arc<WordVectors>, clips: &[Beginning]) -> Meanings {
        let mut meanings = Meanings { words, clips: Vec::new(), vectors: Vec::new() };
        for clip in clips {
            let text = format!("{}\n{}", clip.named, subject(clip.kind, &clip.text));
            if let Some(vector) = meanings.words.embed(&text) {
                meanings.clips.push(clip.id);
                meanings.vectors.extend(vector.iter().map(|number| (number * ONE).round() as i8));
            }
        }
        meanings
    }

    /// The clips closest to a search, the best one first. Only those that `may_be_shown` count.
    pub fn closest(&self, search: &str, may_be_shown: impl Fn(ClipId) -> bool) -> Vec<ClipId> {
        let Some(wanted) = self.words.embed(search) else { return Vec::new() };
        let vectors = self.vectors.chunks_exact(wanted.len());
        let close: Vec<f32> = vectors.map(|vector| closeness(&wanted, vector)).collect();
        let least = least(&close);
        let clips = close.into_iter().zip(self.clips.iter().copied());
        let mut found: Vec<(f32, ClipId)> =
            clips.filter(|(close, id)| *close >= least && may_be_shown(*id)).collect();
        // Of two equally close clips the newer one, which has the larger number.
        found.sort_unstable_by(|a, b| b.0.total_cmp(&a.0).then(b.1.0.cmp(&a.1.0)));
        found.into_iter().take(MOST).map(|(_, id)| id).collect()
    }

    /// The word of a text that is closest to one of the words of a search, if it means nearly
    /// the same.
    pub fn same_word<'a>(&self, search: &str, text: &'a str) -> Option<&'a str> {
        let wanted: Vec<Vec<f32>> = parts(search).filter_map(|word| self.words.embed(word)).collect();
        let close = |word: &str| {
            let word = self.words.embed(word)?;
            wanted.iter().map(|wanted| product(wanted, &word)).max_by(f32::total_cmp)
        };
        let words = parts(text).filter_map(|word| Some((close(word)?, word)));
        let (close, word) = words.max_by(|(a, _), (b, _)| a.total_cmp(b))?;
        (close >= SAME).then_some(word)
    }
}

/// How close a clip has to be to be shown. The longer a history is, the closer one of its clips
/// comes by chance.
fn least(close: &[f32]) -> f32 {
    let mut all = [close, &USUAL.repeat(FIRST_DAYS)].concat();
    let by_chance = (2.0 * (all.len() as f32).ln()).sqrt();
    // What a search is about is above the middle. If that is a large part of the history, it
    // would hide itself. So only the clips below the middle tell how much chance does.
    let middle = all.len() / 2;
    let (below, middle, _) = all.select_nth_unstable_by(middle, f32::total_cmp);
    let squares: f32 = below.iter().map(|close| (*close - *middle).powi(2)).sum();
    let varies = (squares / below.len() as f32).sqrt();
    (*middle + STANDS_OUT * by_chance * varies).max(CLOSE)
}

fn parts(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|word| word.chars().nth(2).is_some())
}

fn product(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

fn closeness(wanted: &[f32], stored: &[i8]) -> f32 {
    wanted.iter().zip(stored).map(|(wanted, stored)| wanted * f32::from(*stored)).sum::<f32>() / ONE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Kind, smart::Piece};

    const BILLS: [&str; 4] = ["fatura", "invoice", "ödeme", "payment"];
    const FOOD: [&str; 4] = ["çorba", "soup", "ekmek", "bread"];

    /// Words of one subject point nearly the same way, those of different ones do not.
    fn table() -> Arc<WordVectors> {
        let subjects = [
            (&BILLS[..], [1.0f32, 1.0, 1.0, 1.0]),
            (&FOOD[..], [1.0, -1.0, 1.0, -1.0]),
            (&["football"][..], [1.0, 1.0, -1.0, -1.0]),
        ];
        let mut rows = Vec::new();
        for (words, direction) in subjects {
            for (at, word) in words.iter().enumerate() {
                let mut vector = direction;
                vector[at] *= 0.8;
                rows.push((*word, vector));
            }
        }
        let pieces = rows.iter().map(|(text, vector)| Piece { text, inside: false, vector });
        let bytes = WordVectors::encode(&pieces.collect::<Vec<_>>()).unwrap();
        Arc::new(WordVectors::from_bytes(bytes).unwrap())
    }

    /// Clips with the numbers 1, 2, 3 and so on.
    fn meanings(texts: &[&str]) -> Meanings {
        let clips = texts.iter().zip(1..).map(|(text, id)| Beginning {
            id: ClipId(id),
            kind: Kind::Text,
            text: text.to_string(),
            named: String::new(),
        });
        Meanings::new(table(), &clips.collect::<Vec<_>>())
    }

    fn found(meanings: &Meanings, search: &str) -> Vec<i64> {
        meanings.closest(search, |_| true).iter().map(|id| id.0).collect()
    }

    fn finds_nothing(texts: &[&str], search: &str) -> bool {
        found(&meanings(texts), search).is_empty()
    }

    #[test]
    fn clips_are_found_by_what_they_mean() {
        let clips = meanings(&["soup for two", "The invoice of March", "???", "football"]);
        assert_eq!(found(&clips, "fatura"), [2]);
        assert_eq!(found(&clips, "ekmek"), [1]);
        assert!(found(&clips, "xyz").is_empty());
        assert!(finds_nothing(&[], "fatura"));
        assert!(finds_nothing(&["soup", "football"], "fatura"));
    }

    #[test]
    fn the_best_clip_comes_first_and_the_list_stays_short() {
        let clips = meanings(&["fatura", "soup", "payment", "ödeme", "invoice", "fatura and soup"]);
        assert_eq!(found(&clips, "fatura"), [1, 5, 4]);
    }

    #[test]
    fn what_most_clips_are_about_is_found_too() {
        let texts = [["invoice"; 30].as_slice(), &["soup"; 40]].concat();
        assert_eq!(found(&meanings(&texts), "fatura"), [30, 29, 28]);
    }

    #[test]
    fn clips_that_must_not_be_shown_take_no_place() {
        let clips = meanings(&["invoice", "invoice", "invoice", "invoice", "soup"]);
        let older = clips.closest("fatura", |id| id.0 < 3);
        assert_eq!(older, [ClipId(2), ClipId(1)]);
    }

    #[test]
    fn a_title_counts_and_the_host_of_a_link_does_not() {
        let clip = |id, kind, text: &str, named: &str| Beginning {
            id: ClipId(id),
            kind,
            text: text.to_owned(),
            named: named.to_owned(),
        };
        let clips = [
            clip(1, Kind::Text, "2026-118.pdf", "invoice"),
            clip(2, Kind::Link, "https://invoice.example/football", ""),
        ];
        let meanings = Meanings::new(table(), &clips);
        assert_eq!(found(&meanings, "fatura"), [1]);
        assert_eq!(found(&meanings, "football"), [2]);
    }

    #[test]
    fn the_word_with_the_same_meaning_is_named() {
        let clips = meanings(&[]);
        assert_eq!(clips.same_word("Fatura", "The Invoice of March"), Some("Invoice"));
        assert_eq!(clips.same_word("son ekmek", "invoice, soup"), Some("soup"));
        assert_eq!(clips.same_word("fatura", "football and soup"), None);
        assert_eq!(clips.same_word("xyz", "invoice"), None);
    }

    #[test]
    fn a_long_history_asks_for_more() {
        let chance = |clips: usize| (0..clips).map(|at| (at % 21) as f32 / 100.0 - 0.1).collect::<Vec<_>>();
        let limits = [0, 100, 1_000, 10_000].map(|clips| least(&chance(clips)));
        assert!(limits.is_sorted() && limits[0] >= CLOSE, "{limits:?}");
        assert!((0.2..0.35).contains(&limits[3]), "{limits:?}");
    }
}
