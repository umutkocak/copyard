//! Guesses the word somebody is typing, and the one that comes after it, for the keyboard.
//!
//! What is likely comes from a list for each language, which `tools/words/make.py` makes, and from what the
//! user has typed before. Both stay on the phone.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

/// `rare` in a list is this many times the natural logarithm.
const SCALE: f32 = 12.0;
/// Words and pairs of words the user has typed. With more, those that were seldom used go.
const MOST_WORDS: usize = 6_000;
const MOST_PAIRS: usize = 15_000;

struct Entry {
    /// Where the word begins, with and without its marks.
    text: u32,
    plain: u32,
    follow: u32,
    len: u8,
    plain_len: u8,
    rare: u8,
    follows: u8,
}

/// A number of three bytes.
fn short(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0])
}

/// The words of a language, in the order of their letters without marks.
pub struct Lexicon {
    data: Vec<u8>,
    plain: Vec<u8>,
    entries: Vec<Entry>,
    /// Where the places after two words are, seven bytes each, and where the words begin that follow there.
    places: std::ops::Range<usize>,
    after_two: Vec<u32>,
    /// The likeliest words of all, for a place nothing is known about.
    common: Vec<u32>,
}

impl Lexicon {
    pub fn load(file: &Path) -> io::Result<Lexicon> {
        Lexicon::read(fs::read(file)?)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "not a list of words"))
    }

    fn read(data: Vec<u8>) -> Option<Lexicon> {
        let number = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?) as usize);
        if data.get(..4)? != b"CYW2" {
            return None;
        }
        let (words, pairs, places, after) = (number(4)?, number(8)?, number(12)?, number(16)?);
        let table = data.get(20..20 + 3 * words)?;
        let mut text = 20 + 3 * words;
        let mut follow = text + table.chunks(3).map(|entry| entry[0] as usize).sum::<usize>();
        let places = follow + 4 * pairs..follow + 4 * pairs + 7 * places;
        if data.len() != places.end + 4 * after {
            return None;
        }
        let mut next = places.end as u32;
        let mut after_two = Vec::with_capacity(places.len() / 7);
        for place in data[places.clone()].chunks(7) {
            after_two.push(next);
            next += 4 * u32::from(place[6]);
        }
        if next as usize != data.len() {
            return None;
        }
        let mut plain = Vec::with_capacity(follow - text);
        let mut entries = Vec::with_capacity(words);
        for entry in table.chunks(3) {
            let (len, rare, follows) = (entry[0], entry[1], entry[2]);
            let start = plain.len();
            let word = std::str::from_utf8(data.get(text..text + len as usize)?).ok()?;
            word.chars().for_each(|letter| push_plain(&mut plain, letter));
            entries.push(Entry {
                text: text as u32,
                plain: start as u32,
                follow: follow as u32,
                len,
                plain_len: (plain.len() - start) as u8,
                rare,
                follows,
            });
            text += len as usize;
            follow += 4 * follows as usize;
        }
        let mut common: Vec<u32> = (1..entries.len() as u32).collect();
        common.sort_by_key(|&at| entries[at as usize].rare);
        common.truncate(40);
        Some(Lexicon { data, plain, entries, places, after_two, common })
    }

    pub fn word(&self, at: u32) -> &str {
        let entry = &self.entries[at as usize];
        std::str::from_utf8(&self.data[entry.text as usize..][..entry.len as usize]).unwrap_or_default()
    }

    fn plain(&self, entry: &Entry) -> &[u8] {
        &self.plain[entry.plain as usize..][..entry.plain_len as usize]
    }

    pub fn rare(&self, at: u32) -> u8 {
        self.entries[at as usize].rare
    }

    /// Whether a word is among the few thousand one writes all the time.
    pub fn is_common(&self, at: u32) -> bool {
        self.rare(at) < 125
    }

    /// The last letter of a word, without its marks.
    pub fn last_letter(&self, at: u32) -> u8 {
        self.plain(&self.entries[at as usize]).last().copied().unwrap_or_default()
    }

    /// The words that begin with these letters.
    pub fn range(&self, start: &[u8]) -> std::ops::Range<usize> {
        let from = self.entries.partition_point(|entry| self.plain(entry) < start);
        let to = from + self.entries[from..].partition_point(|entry| self.plain(entry).starts_with(start));
        from..to
    }

    fn find(&self, word: &str, language: &str) -> Option<u32> {
        let plain = plain(word);
        self.range(&plain)
            .take_while(|&at| self.entries[at].plain_len as usize == plain.len())
            .find(|&at| lower(self.word(at as u32), language) == word)
            .map(|at| at as u32)
    }

    /// What is known to come after a word, with how rare it is.
    fn after(&self, at: u32) -> impl Iterator<Item = (u32, u8)> + '_ {
        let entry = &self.entries[at as usize];
        let pairs = &self.data[entry.follow as usize..][..4 * entry.follows as usize];
        pairs.chunks(4).map(|pair| (short(pair), pair[3]))
    }

    /// What is known to come after two words, with how rare it is there.
    fn after_two(&self, older: u32, last: u32) -> impl Iterator<Item = (u32, u8)> + '_ {
        let place = |at: usize| &self.data[self.places.start + 7 * at..][..7];
        let words = |at: usize| (short(place(at)), short(&place(at)[3..]));
        let (mut from, mut to) = (0, self.after_two.len());
        while from < to {
            let middle = usize::midpoint(from, to);
            if words(middle) < (older, last) {
                from = middle + 1;
            } else {
                to = middle;
            }
        }
        let is_known = from < self.after_two.len() && words(from) == (older, last);
        let found =
            is_known.then(|| &self.data[self.after_two[from] as usize..][..4 * place(from)[6] as usize]);
        found.unwrap_or_default().chunks(4).map(|word| (short(word), word[3]))
    }
}

/// What the user has typed so far, in one language.
#[derive(Default)]
pub struct Learned {
    file: PathBuf,
    /// By the word in small letters: how it was written last, and how often.
    words: HashMap<String, (String, u32)>,
    /// By the word before, which is empty at the beginning of a sentence.
    pairs: HashMap<String, HashMap<String, u32>>,
    total: u32,
    is_changed: bool,
}

impl Learned {
    pub fn load(file: &Path) -> Learned {
        let mut learned = Learned { file: file.to_owned(), ..Learned::default() };
        for line in fs::read_to_string(file).unwrap_or_default().lines() {
            let parts: Vec<&str> = line.split('\t').collect();
            match parts[..] {
                ["w", word, form, times] => {
                    let times = times.parse().unwrap_or(0);
                    learned.total += times;
                    learned.words.insert(word.to_owned(), (form.to_owned(), times));
                }
                ["p", first, second, times] => {
                    let follow = learned.pairs.entry(first.to_owned()).or_default();
                    follow.insert(second.to_owned(), times.parse().unwrap_or(0));
                }
                _ => {}
            }
        }
        learned
    }

    pub fn save(&mut self) -> io::Result<()> {
        if !self.is_changed {
            return Ok(());
        }
        let mut out = String::new();
        for (word, (form, times)) in &self.words {
            out.push_str(&format!("w\t{word}\t{form}\t{times}\n"));
        }
        for (first, follow) in &self.pairs {
            for (second, times) in follow {
                out.push_str(&format!("p\t{first}\t{second}\t{times}\n"));
            }
        }
        let part = self.file.with_extension("part");
        fs::write(&part, out)?;
        fs::rename(part, &self.file)?;
        self.is_changed = false;
        Ok(())
    }

    fn add(&mut self, before: Option<&str>, word: &str, form: &str) {
        self.total += 1;
        let entry = self.words.entry(word.to_owned()).or_default();
        form.clone_into(&mut entry.0);
        entry.1 += 1;
        if let Some(before) = before {
            *self.pairs.entry(before.to_owned()).or_default().entry(word.to_owned()).or_default() += 1;
        }
        self.is_changed = true;
        if self.words.len() > MOST_WORDS || self.pairs.values().map(HashMap::len).sum::<usize>() > MOST_PAIRS
        {
            self.fade();
        }
    }

    /// Everything counts half, and what was only there once goes.
    fn fade(&mut self) {
        self.words.values_mut().for_each(|entry| entry.1 /= 2);
        self.words.retain(|_, entry| entry.1 > 0);
        self.pairs.values_mut().for_each(|follow| {
            follow.values_mut().for_each(|times| *times /= 2);
            follow.retain(|_, times| *times > 0);
        });
        self.pairs.retain(|_, follow| !follow.is_empty());
        self.total = self.words.values().map(|entry| entry.1).sum();
    }

    /// The words the list of the language does not have, the most used first.
    pub fn own_words(&self, lexicon: &Lexicon, language: &str) -> Vec<String> {
        let mut own: Vec<_> = self
            .words
            .iter()
            .filter(|(word, entry)| entry.1 > 1 && lexicon.find(word, language).is_none())
            .collect();
        own.sort_by(|a, b| b.1.1.cmp(&a.1.1).then(a.0.cmp(b.0)));
        own.into_iter().map(|(_, entry)| entry.0.clone()).collect()
    }

    pub fn forget(&mut self, word: &str, language: &str) {
        let word = lower(word, language);
        if let Some((_, times)) = self.words.remove(&word) {
            self.total -= times.min(self.total);
        }
        self.pairs.remove(&word);
        self.pairs.values_mut().for_each(|follow| {
            follow.remove(&word);
        });
        self.is_changed = true;
    }
}

/// What may be meant.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Guess {
    /// What is being typed, as it is.
    pub typed: String,
    /// The likeliest first. `typed` itself is never among them.
    pub words: Vec<String>,
    /// What `typed` should surely be, because it is no word at all.
    pub fix: Option<String>,
}

/// Where the cursor is: the word that is being typed, and the two before it.
struct Place<'a> {
    typed: &'a str,
    /// `Some("")` at the beginning of a sentence, and `None` after something that is no word.
    before: Option<&'a str>,
    /// The word before that one, in the same way.
    older: Option<&'a str>,
}

fn is_part(letter: char) -> bool {
    letter.is_alphabetic() || letter == '\'' || letter == '’'
}

fn place(text: &str) -> Place<'_> {
    let rest = text.trim_end_matches(is_part);
    let typed = text[rest.len()..].trim_start_matches(['\'', '’']);
    let (before, rest) = last_word(rest);
    let older = before.filter(|word| !word.is_empty()).and_then(|_| last_word(rest).0);
    Place { typed, before, older }
}

/// The word a text ends with, as in [`Place::before`], and the text without it.
fn last_word(text: &str) -> (Option<&str>, &str) {
    let text = text.trim_end_matches([' ', '\u{a0}']);
    let start = text.trim_end_matches(is_part).len();
    match text.chars().next_back() {
        None | Some('.' | '!' | '?' | '…' | '\n') => (Some(""), text),
        Some(last) if is_part(last) => (Some(&text[start..]), &text[..start]),
        _ => (None, text),
    }
}

/// One language somebody types in.
pub struct Tongue<'a> {
    pub language: &'a str,
    pub lexicon: &'a Lexicon,
    pub learned: &'a Learned,
}

/// A second language has to be clearly better to come first, unless the word before was one of its own.
const FOREIGN: f32 = 1.4;

/// A word with its score.
type Scored = (f32, String);

/// What may be meant in any of these languages. The first one is the main one.
pub fn guess(tongues: &[Tongue], text: &str) -> Guess {
    let here = place(text);
    let Place { typed, before, .. } = here;
    let Some(main) = tongues.first() else { return Guess::default() };
    let mut all: Vec<(f32, String)> = Vec::new();
    let mut fix: Option<Scored> = None;
    let mut is_known = false;
    for (at, tongue) in tongues.iter().enumerate() {
        let knows = |tongue: &Tongue, word: &str| {
            tongue.lexicon.find(&lower(word, tongue.language), tongue.language).is_some()
        };
        let is_at_home =
            before.is_some_and(|word| !word.is_empty() && knows(tongue, word) && !knows(main, word));
        let less = if at == 0 || is_at_home { 0.0 } else { FOREIGN };
        let (words, own_fix) = guess_in(tongue, &here);
        is_known |= !typed.is_empty() && knows(tongue, typed);
        for (score, word) in words {
            match all.iter_mut().find(|(_, other)| lower(other, main.language) == lower(&word, main.language))
            {
                Some(other) => other.0 = other.0.max(score - less),
                None => all.push((score - less, word)),
            }
        }
        if let Some((score, word)) = own_fix
            && fix.as_ref().is_none_or(|best| score - less > best.0)
        {
            fix = Some((score - less, word));
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    Guess {
        typed: typed.to_owned(),
        words: all.into_iter().map(|(_, word)| word).take(3).collect(),
        // What is a word in one of them is no slip in another.
        fix: fix.filter(|_| !is_known).map(|(_, word)| word),
    }
}

/// So many words of one language are looked for.
const MOST_GUESSES: usize = 6;
/// A slip costs at least this.
const LEAST_SLIP: f32 = 2.8;
/// How rare a word may be that takes the place of another by itself.
const SURE: u8 = 130;

/// Looks for the words somebody may be typing.
struct Search<'a> {
    /// What is typed, in small letters, and the same without its marks.
    typed: &'a str,
    start: &'a [u8],
    language: &'a str,
    is_known: bool,
    is_begun: bool,
    /// The best so far, with their scores, their small letters and how they are written.
    best: Vec<(f32, String, String)>,
    fix: Option<Scored>,
}

impl Search<'_> {
    /// Whether a word with this score would be among the best.
    fn admits(&self, score: f32) -> bool {
        self.best.len() < MOST_GUESSES || score >= self.best[MOST_GUESSES - 1].0
    }

    fn is_better_fix(&self, score: f32) -> bool {
        self.fix.as_ref().is_none_or(|best| score > best.0)
    }

    /// Whether these letters can be what is typed, or what was meant.
    fn is_near(&self, letters: &[u8]) -> bool {
        letters.starts_with(self.start) || (self.start.len() > 2 && may_begin(self.start, letters))
    }

    /// Whether a word can still be something, without a look at its letters. It is about those of the list, and there
    /// are many.
    fn is_worth_it(&self, entry: &Entry, likely: f32) -> bool {
        let can_be_fix = !self.is_known
            && (entry.plain_len as usize == self.start.len() || (!self.is_begun && entry.rare < SURE));
        entry.plain_len > 0 && (self.admits(likely) || (can_be_fix && self.is_better_fix(likely)))
    }

    /// `rare` is only there for a word of the list. Only such a one can take the place of what is typed by itself.
    fn weigh(&mut self, letters: &[u8], form: &str, rare: Option<u8>, likely: impl FnOnce() -> f32) {
        if letters.starts_with(self.start) {
            let cost = marks(self.typed, form, self.language);
            let score = likely() - cost;
            let is_same = rare.is_some() && letters.len() == self.start.len() && cost < 3.0;
            if is_same && !self.is_known && self.is_better_fix(score) {
                self.fix = Some((score, form.to_owned()));
            }
            self.offer(form, score);
            return;
        }
        // A word only this user has may be a slip itself, so nothing is taken for it.
        let Some(rare) = rare else { return };
        if self.start.len() < 3 || letters.len() + 1 < self.start.len() || !may_begin(self.start, letters) {
            return;
        }
        let most = if self.start.len() < 6 { 5.5 } else { 9.0 };
        // Each letter that is not in the word is a slip, which is seen sooner than where it belongs.
        let there = set(&letters[..letters.len().min(self.start.len() + 2)]);
        if (set(self.start) & !there).count_ones() as f32 * LEAST_SLIP > most {
            return;
        }
        let likely = likely();
        let can_be_fix = !self.is_known && !self.is_begun && rare < SURE;
        let least = likely - LEAST_SLIP;
        if !self.admits(least) && !(can_be_fix && self.is_better_fix(least)) {
            return;
        }
        let Some((slips, used)) = slips(self.start, letters, most) else { return };
        let is_longer = letters.len() > used;
        let score = likely - slips - if is_longer { 1.5 } else { 0.0 };
        if can_be_fix && !is_longer && slips < 5.0 && self.is_better_fix(score) {
            self.fix = Some((score, form.to_owned()));
        }
        self.offer(form, score);
    }

    fn offer(&mut self, form: &str, score: f32) {
        if !self.admits(score) {
            return;
        }
        let word = lower(form, self.language);
        if word == self.typed {
            return;
        }
        if let Some(at) = self.best.iter().position(|(_, other, _)| *other == word) {
            if score <= self.best[at].0 {
                return;
            }
            self.best.remove(at);
        }
        let at = self.best.partition_point(|(other, _, name)| (*other, form) > (score, name.as_str()));
        self.best.insert(at, (score, word, form.to_owned()));
        self.best.truncate(MOST_GUESSES);
    }
}

/// The likeliest words of one language with their scores, and what `typed` should surely be.
fn guess_in(tongue: &Tongue, here: &Place) -> (Vec<Scored>, Option<Scored>) {
    let &Place { typed, before, older } = here;
    let &Tongue { language, lexicon, learned } = tongue;
    let small = lower(typed, language);
    let before = before.map(|word| lower(word, language));
    let older = older.map(|word| lower(word, language));
    let scorer = Scorer::new(lexicon, learned, older.as_deref(), before.as_deref(), language);
    let start = plain(&small);
    let mut search = Search {
        typed: &small,
        start: &start,
        language,
        is_known: lexicon.find(&small, language).is_some()
            || learned.words.get(&small).is_some_and(|entry| entry.1 > 2),
        // The beginning of a word is no slip, even if the word never comes.
        is_begun: !lexicon.range(&start).is_empty(),
        best: Vec::new(),
        fix: None,
    };
    if typed.is_empty() {
        for at in scorer.known_here().chain(lexicon.common.iter().copied()) {
            search.offer(lexicon.word(at), scorer.of(at));
        }
        for (word, form) in scorer.learned_after() {
            search.offer(form, scorer.of_learned(word));
        }
    } else {
        // First what is likely here and what the user has typed before. With these at hand, a look at how rare a word
        // is rules out most of the list.
        for at in scorer.known_here() {
            let entry = &lexicon.entries[at as usize];
            search.weigh(lexicon.plain(entry), lexicon.word(at), Some(entry.rare), || scorer.of(at));
        }
        for (word, (form, times)) in &learned.words {
            // Once can be a slip of the finger.
            if *times > 1 {
                let rare = || lexicon.find(word, language).map(|at| lexicon.entries[at as usize].rare);
                let letters = plain(word);
                if search.is_near(&letters) {
                    search.weigh(&letters, form, rare(), || scorer.of_learned(word));
                }
            }
        }
        let mut look = |range: std::ops::Range<usize>| {
            for (at, entry) in range.clone().zip(&lexicon.entries[range]) {
                let likely = scorer.alone(entry.rare);
                if search.is_worth_it(entry, likely) {
                    search.weigh(lexicon.plain(entry), lexicon.word(at as u32), Some(entry.rare), || likely);
                }
            }
        };
        look(lexicon.range(&start));
        if let [first, second, _, ..] = start[..] {
            // These are the words for which `may_begin` is true, but without a look at all others.
            look(lexicon.range(&[first]));
            if second != first {
                look(lexicon.range(&[second]));
            }
            for letter in (b'a'..=b'z').filter(|letter| *letter != first && *letter != second) {
                look(lexicon.range(&[letter, first]));
                if second != first && is_near(first, letter) {
                    look(lexicon.range(&[letter, second]));
                }
            }
        }
    }
    let Search { best, fix, .. } = search;
    // The user knows best how a word is written: for most, `umut` is hope, but for some it is a friend.
    let written = |word: String, form: String| match learned.words.get(&word) {
        Some((own, times)) if *times > 1 => own.clone(),
        _ => form,
    };
    let mut words: Vec<_> =
        best.into_iter().map(|(score, word, form)| (score, written(word, form))).collect();
    words.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let shape = |word: &str| shaped(word, typed, before.as_deref(), language);
    let words = words.iter().map(|(score, word)| (*score, shape(word))).collect();
    (words, fix.map(|(score, word)| (score, shape(&word))))
}

/// The words a finger may have gone through without being lifted, the likeliest first.
pub fn glide(
    tongues: &[Tongue],
    text: &str,
    keys: &crate::glide::Keys,
    path: &[f32],
    is_large: bool,
) -> Vec<String> {
    let Place { before, older, .. } = place(text);
    let mut all: Vec<(f32, String)> = Vec::new();
    for (at, &Tongue { language, lexicon, learned }) in tongues.iter().enumerate() {
        let before = before.map(|word| lower(word, language));
        let older = older.map(|word| lower(word, language));
        let scorer = Scorer::new(lexicon, learned, older.as_deref(), before.as_deref(), language);
        for (score, word) in crate::glide::read(lexicon, &scorer, keys, path, language) {
            let word = match learned.words.get(&lower(&word, language)) {
                Some((own, times)) if *times > 1 => own.clone(),
                _ => word,
            };
            let word = if is_large { shaped(&word, "A", None, language) } else { word };
            if !all.iter().any(|(_, other)| *other == word) {
                all.push((if at == 0 { score } else { score - 0.5 * FOREIGN }, word));
            }
        }
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    all.into_iter().map(|(_, word)| word).take(4).collect()
}

/// The word before the cursor is finished. `text` ends with it.
pub fn learn(learned: &mut Learned, text: &str, language: &str) {
    let Place { typed, before, .. } = place(text.trim_end());
    let length = typed.chars().count();
    if !(2..=24).contains(&length) {
        return;
    }
    let small = lower(typed, language);
    // At the beginning of a sentence, a large letter says nothing about the word.
    let form = if before == Some("") && typed.chars().skip(1).all(char::is_lowercase) {
        learned.words.get(&small).map_or_else(|| small.clone(), |entry| entry.0.clone())
    } else {
        typed.to_owned()
    };
    let before = before.map(|word| lower(word, language));
    learned.add(before.as_deref(), &small, &form);
}

/// Whether the last word of the text is one of this language.
pub fn knows_last(lexicon: &Lexicon, text: &str, language: &str) -> bool {
    let Place { typed, .. } = place(text.trim_end());
    !typed.is_empty() && lexicon.find(&lower(typed, language), language).is_some()
}

/// How much a word counts by itself, and where two words before it are known.
const ALONE: f32 = 0.3;
const ALONE_OF_THREE: f32 = 0.2;

/// How likely a word is at this place.
pub struct Scorer<'a> {
    lexicon: &'a Lexicon,
    learned: &'a Learned,
    language: &'a str,
    pairs: HashMap<u32, u8>,
    after_two: HashMap<u32, u8>,
    own_pairs: Option<&'a HashMap<String, u32>>,
    own_total: f32,
    /// What the share of a word alone counts for here, as a logarithm.
    alone: f32,
}

impl<'a> Scorer<'a> {
    /// `before` is the word before this place and `older` the one before that, as in [`Place`].
    pub fn new(
        lexicon: &'a Lexicon,
        learned: &'a Learned,
        older: Option<&str>,
        before: Option<&str>,
        language: &'a str,
    ) -> Self {
        let find = |word: &str| if word.is_empty() { Some(0) } else { lexicon.find(word, language) };
        let at = before.and_then(find);
        let both = older.and_then(find).zip(at);
        let own_pairs = before.and_then(|word| learned.pairs.get(word));
        let after_two: HashMap<_, _> =
            both.map(|(older, last)| lexicon.after_two(older, last).collect()).unwrap_or_default();
        Scorer {
            alone: if after_two.is_empty() { ALONE } else { ALONE_OF_THREE }.ln(),
            lexicon,
            learned,
            language,
            pairs: at.map(|at| lexicon.after(at).collect()).unwrap_or_default(),
            after_two,
            own_pairs,
            own_total: own_pairs.map_or(0, |follow| follow.values().sum()) as f32,
        }
    }

    /// The words that are known to come after the ones before this place.
    pub fn known_here(&self) -> impl Iterator<Item = u32> + '_ {
        self.pairs.keys().chain(self.after_two.keys()).copied()
    }

    /// How likely a word is that only its own number says something about.
    pub fn alone(&self, rare: u8) -> f32 {
        self.alone - f32::from(rare) / SCALE
    }

    fn learned_after(&self) -> impl Iterator<Item = (&'a str, &'a str)> + use<'a> {
        let learned = self.learned;
        self.own_pairs
            .into_iter()
            .flatten()
            .filter_map(move |(word, _)| Some((word.as_str(), learned.words.get(word)?.0.as_str())))
    }

    pub fn of(&self, at: u32) -> f32 {
        let likely = |rare: u8| (-f32::from(rare) / SCALE).exp();
        let alone = likely(self.lexicon.entries[at as usize].rare);
        let after = self.pairs.get(&at).map_or(0.0, |rare| likely(*rare));
        let own = if self.learned.words.is_empty() {
            0.0
        } else {
            self.own(&lower(self.lexicon.word(at), self.language))
        };
        // Two words say more than one, where something is known about them.
        if self.after_two.is_empty() {
            return (ALONE * alone + 0.7 * after + own).ln();
        }
        let after_two = self.after_two.get(&at).map_or(0.0, |rare| likely(*rare));
        (ALONE_OF_THREE * alone + 0.35 * after + 0.45 * after_two + own).ln()
    }

    /// What the user has typed more than once, with how it is written.
    pub fn own_words(&self) -> impl Iterator<Item = (&'a str, &'a str)> + use<'a> {
        self.learned
            .words
            .iter()
            .filter(|(_, entry)| entry.1 > 1)
            .map(|(word, entry)| (word.as_str(), entry.0.as_str()))
    }

    pub fn of_learned(&self, word: &str) -> f32 {
        match self.lexicon.find(word, self.language) {
            Some(at) => self.of(at),
            None => self.own(word).ln(),
        }
    }

    /// The habits of the user count more, the more there are.
    fn own(&self, word: &str) -> f32 {
        let times = self.learned.words.get(word).map_or(0, |entry| entry.1) as f32;
        let after = self.own_pairs.and_then(|follow| follow.get(word)).copied().unwrap_or(0) as f32;
        0.4 * times / (self.learned.total as f32 + 400.0) + 0.8 * after / (self.own_total + 3.0)
    }
}

/// Small letters in the way of a language: in Turkish, an I has no dot.
pub fn lower(text: &str, language: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        match letter {
            'I' if language == "tr" => out.push('ı'),
            'İ' => out.push('i'),
            '’' => out.push('\''),
            _ => out.extend(letter.to_lowercase()),
        }
    }
    out
}

fn upper(letter: char, language: &str) -> String {
    match letter {
        'i' if language == "tr" => "İ".to_owned(),
        'ß' => "ẞ".to_owned(),
        _ => letter.to_uppercase().collect(),
    }
}

/// A letter without its marks, as `plain` in `make.py` has it.
pub fn push_plain(out: &mut Vec<u8>, letter: char) {
    match letter {
        'a'..='z' => out.push(letter as u8),
        'A'..='Z' => out.push(letter.to_ascii_lowercase() as u8),
        'ß' | 'ẞ' => out.extend(b"ss"),
        'æ' | 'Æ' => out.extend(b"ae"),
        'œ' | 'Œ' => out.extend(b"oe"),
        'à'..='å' | 'À'..='Å' | 'ă' | 'ą' | 'ā' => out.push(b'a'),
        'ç' | 'Ç' | 'ć' | 'č' => out.push(b'c'),
        'è'..='ë' | 'È'..='Ë' | 'ē' | 'ę' | 'ė' | 'ě' => out.push(b'e'),
        'ğ' | 'Ğ' => out.push(b'g'),
        'ì'..='ï' | 'Ì'..='Ï' | 'ı' | 'İ' | 'ī' | 'į' => out.push(b'i'),
        'ñ' | 'Ñ' | 'ń' | 'ň' => out.push(b'n'),
        'ò'..='ö' | 'Ò'..='Ö' | 'ø' | 'Ø' | 'ō' | 'ő' => out.push(b'o'),
        'ş' | 'Ş' | 'ś' | 'š' => out.push(b's'),
        'ù'..='ü' | 'Ù'..='Ü' | 'ū' | 'ů' | 'ű' | 'ų' => out.push(b'u'),
        'ý' | 'ÿ' | 'Ý' => out.push(b'y'),
        'ž' | 'ź' | 'ż' => out.push(b'z'),
        _ => {}
    }
}

fn plain(word: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(word.len());
    word.chars().for_each(|letter| push_plain(&mut out, letter));
    out
}

/// Who types an s may mean an ş, but hardly the other way round.
fn marks(typed: &str, word: &str, language: &str) -> f32 {
    let word = lower(word, language);
    typed
        .chars()
        .zip(word.chars())
        .map(|(typed, meant)| match (typed, meant) {
            _ if typed == meant => 0.0,
            ('ı', 'i') => 1.2,
            _ if typed.is_ascii() => 0.8,
            _ => 4.0,
        })
        .sum()
}

/// Which letters there are, one bit for each.
fn set(letters: &[u8]) -> u32 {
    letters.iter().fold(0, |set, letter| set | 1 << (letter & 31))
}

/// The keys around a letter, where a finger lands by mistake. The same for all layouts of ours, or nearly.
fn is_near(a: u8, b: u8) -> bool {
    const ROWS: [&[u8]; 3] = [b"qwertyuiop", b"asdfghjkl", b"zxcvbnm"];
    let spot = |letter: u8| {
        ROWS.iter().enumerate().find_map(|(row, keys)| {
            let at = keys.iter().position(|&key| key == letter)?;
            Some((row as i32, 2 * at as i32 + [0, 1, 3][row]))
        })
    };
    match (spot(a), spot(b)) {
        (Some(a), Some(b)) => (a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 2,
        _ => false,
    }
}

/// Whether the first letters leave any hope, which spares most words the long way.
fn may_begin(typed: &[u8], word: &[u8]) -> bool {
    match (typed, word) {
        ([a, b, ..], [x, y, ..]) => a == x || b == x || a == y || (is_near(*a, *x) && b == y),
        _ => false,
    }
}

/// How much went wrong if somebody meant the beginning of `word`, and how many letters of it are typed.
fn slips(typed: &[u8], word: &[u8], most: f32) -> Option<(f32, usize)> {
    let wide = word.len().min(typed.len() + 2);
    let mut older = [0.0_f32; 32];
    let mut last = [0.0_f32; 32];
    let mut now = [0.0_f32; 32];
    if wide >= last.len() || typed.len() >= last.len() {
        return None;
    }
    for (at, cell) in last.iter_mut().enumerate().take(wide + 1) {
        *cell = at as f32 * 4.5;
    }
    for i in 1..=typed.len() {
        now[0] = i as f32 * 4.5;
        let mut least = now[0];
        for j in 1..=wide {
            let (t, w) = (typed[i - 1], word[j - 1]);
            let swap = if t == w {
                0.0
            } else if is_near(t, w) {
                3.0
            } else {
                5.5
            };
            // The same letter twice, or once too few, happens more easily than another one.
            let extra = if i > 1 && typed[i - 2] == t { 2.8 } else { 4.5 };
            let missing = if j > 1 && word[j - 2] == w { 2.8 } else { 4.5 };
            let mut best = (last[j - 1] + swap).min(last[j] + extra).min(now[j - 1] + missing);
            if i > 1 && j > 1 && t == word[j - 2] && typed[i - 2] == w {
                best = best.min(older[j - 2] + 3.4);
            }
            now[j] = best;
            least = least.min(best);
        }
        if least > most {
            return None;
        }
        older = last;
        last = now;
    }
    let (used, cost) =
        (0..=wide).map(|at| (at, last[at])).min_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))?;
    (cost <= most).then_some((cost, used))
}

/// The word with large letters where the user has begun with them, or where a sentence begins.
fn shaped(word: &str, typed: &str, before: Option<&str>, language: &str) -> String {
    let letters = typed.chars().filter(|letter| letter.is_alphabetic()).count();
    if letters > 1 && typed.chars().filter(|letter| letter.is_alphabetic()).all(char::is_uppercase) {
        return word.chars().map(|letter| upper(letter, language)).collect();
    }
    let is_large = match typed.chars().next() {
        Some(first) => first.is_uppercase(),
        None => before == Some(""),
    };
    let mut rest = word.chars();
    match rest.next() {
        Some(first) if is_large => upper(first, language) + rest.as_str(),
        _ => word.to_owned(),
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A word, how rare it is, and the words after it with how rare they are there.
    type Word<'a> = (&'a str, u8, &'a [(&'a str, u8)]);

    /// A list as `make.py` writes it. The pairs name words by their text.
    fn lexicon(words: &[Word]) -> Lexicon {
        let mut words = words.to_vec();
        words.sort_by_key(|(word, ..)| plain(word));
        let number = |word: &str| words.iter().position(|(other, ..)| *other == word).unwrap() as u32;
        let mut data = b"CYW2".to_vec();
        data.extend((words.len() as u32).to_le_bytes());
        data.extend((words.iter().map(|(.., pairs)| pairs.len()).sum::<usize>() as u32).to_le_bytes());
        // `bu akşam umut` and `çok iş merhaba` are the only three words in a row, in the order of the numbers.
        let is_there = |word: &str| words.iter().any(|(other, ..)| *other == word);
        let mut places: Vec<_> = [["bu", "akşam", "umut"], ["çok", "iş", "merhaba"]]
            .into_iter()
            .filter(|three| three.iter().all(|word| is_there(word)))
            .map(|[older, last, next]| (number(older), number(last), number(next)))
            .collect();
        places.sort_unstable();
        data.extend([places.len() as u32; 2].iter().flat_map(|count| count.to_le_bytes()));
        words
            .iter()
            .for_each(|(word, rare, pairs)| data.extend([word.len() as u8, *rare, pairs.len() as u8]));
        words.iter().for_each(|(word, ..)| data.extend(word.as_bytes()));
        for (second, rare) in words.iter().flat_map(|(.., pairs)| pairs.iter()) {
            data.extend(&number(second).to_le_bytes()[..3]);
            data.push(*rare);
        }
        for (older, last, _) in &places {
            data.extend([older, last].into_iter().flat_map(|word| word.to_le_bytes().into_iter().take(3)));
            data.push(1);
        }
        for (.., next) in places {
            data.extend(&next.to_le_bytes()[..3]);
            data.push(6);
        }
        Lexicon::read(data).unwrap()
    }

    pub fn turkish() -> Lexicon {
        lexicon(&[
            ("", 0, &[("bu", 30), ("umarım", 50)]),
            ("bu", 50, &[("akşam", 30), ("iş", 40)]),
            ("akşam", 80, &[]),
            ("aksam", 150, &[]),
            ("iş", 70, &[]),
            ("umarım", 90, &[]),
            ("umut", 95, &[]),
            ("çok", 50, &[]),
            ("değil", 55, &[]),
            ("merhaba", 85, &[]),
            ("İstanbul", 100, &[]),
            ("yazarken", 110, &[]),
            ("yazarak", 115, &[]),
        ])
    }

    fn guess_tr(lexicon: &Lexicon, learned: &Learned, text: &str) -> Guess {
        guess(&[Tongue { language: "tr", lexicon, learned }], text)
    }

    fn guesses(text: &str) -> Vec<String> {
        guess_tr(&turkish(), &Learned::default(), text).words
    }

    #[test]
    fn a_word_is_finished() {
        assert_eq!(guesses("Um"), ["Umarım", "Umut"]);
        assert_eq!(guesses("yazark"), ["yazarken", "yazarak"]);
        assert_eq!(guesses("UMU")[0], "UMUT");
        assert_eq!(guesses("ist")[0], "İstanbul");
    }

    #[test]
    fn two_words_say_more_than_one() {
        assert_eq!(guesses("bu akşam ")[0], "umut");
        assert_eq!(guesses("Merhaba. Bu akşam ")[0], "umut");
        assert_eq!(guesses("çok iş ")[0], "merhaba");
        assert_ne!(guesses("çok akşam ")[0], "umut");
        assert_ne!(guesses("bu, akşam ")[0], "umut");
        assert_eq!(guesses("bu akşam um")[0], "umut");
        assert_eq!(guesses("çok akşam um")[0], "umarım");
    }

    #[test]
    fn the_word_before_counts() {
        assert_eq!(guesses("bu a")[0], "akşam");
        assert_eq!(guesses("bu ")[..2], ["akşam", "iş"]);
        assert_eq!(guesses("Tamam. ")[0], "Bu");
        assert_eq!(guesses("")[0], "Bu");
    }

    #[test]
    fn marks_can_be_left_out() {
        assert_eq!(guesses("aks")[0], "akşam");
        assert_eq!(guesses("cok"), ["çok"]);
        assert_eq!(guess_tr(&turkish(), &Learned::default(), "degil").fix.as_deref(), Some("değil"));
    }

    #[test]
    fn slips_of_the_finger_are_seen() {
        assert_eq!(guesses("merhsba")[0], "merhaba");
        assert_eq!(guesses("mehraba")[0], "merhaba");
        assert_eq!(guesses("merhab")[0], "merhaba");
        assert_eq!(guess_tr(&turkish(), &Learned::default(), "merhsba").fix.as_deref(), Some("merhaba"));
        // What is a word stays one.
        assert_eq!(guess_tr(&turkish(), &Learned::default(), "aksam").fix, None);
    }

    #[test]
    fn habits_are_learned() {
        let lexicon = turkish();
        let mut learned = Learned::default();
        for _ in 0..3 {
            learn(&mut learned, "selam Umut ", "tr");
            learn(&mut learned, "bu Kadıköy", "tr");
        }
        assert_eq!(guess_tr(&lexicon, &learned, "selam ").words[0], "Umut");
        assert_eq!(guess_tr(&lexicon, &learned, "selam um").words[0], "Umut");
        assert_eq!(guess_tr(&lexicon, &learned, "bu ").words[0], "Kadıköy");
        assert_eq!(guess_tr(&lexicon, &learned, "kadi").words[0], "Kadıköy");
        assert_eq!(learned.own_words(&lexicon, "tr"), ["Kadıköy"]);
        learned.forget("Kadıköy", "tr");
        assert!(learned.own_words(&lexicon, "tr").is_empty());
        assert_ne!(guess_tr(&lexicon, &learned, "bu ").words[0], "Kadıköy");
    }

    #[test]
    fn one_slip_is_not_a_habit() {
        let mut learned = Learned::default();
        learn(&mut learned, "Yapmaso", "tr");
        assert!(guess_tr(&turkish(), &learned, "yapm").words.is_empty());
    }

    #[test]
    fn habits_survive() {
        let folder = std::env::temp_dir().join(format!("copyard-words-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("learned.tr");
        let mut learned = Learned::load(&file);
        learn(&mut learned, "selam Umut", "tr");
        learn(&mut learned, "selam Umut", "tr");
        learned.save().unwrap();
        assert_eq!(guess_tr(&turkish(), &Learned::load(&file), "selam ").words[0], "Umut");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn two_languages_go_together() {
        let english = lexicon(&[
            ("", 0, &[]),
            ("meeting", 90, &[("tomorrow", 40)]),
            ("tomorrow", 80, &[]),
            ("the", 40, &[("meeting", 60)]),
        ]);
        let (turkish, learned) = (turkish(), Learned::default());
        let both = [
            Tongue { language: "tr", lexicon: &turkish, learned: &learned },
            Tongue { language: "en", lexicon: &english, learned: &learned },
        ];
        assert_eq!(guess(&both, "bu meet").words[0], "meeting");
        assert_eq!(guess(&both, "meeting ").words[0], "tomorrow");
        assert_eq!(guess(&both, "bu ").words[0], "akşam");
        assert_eq!(guess(&both, "the").fix, None);
    }

    #[test]
    fn a_broken_list_is_refused() {
        assert!(Lexicon::read(b"CYW2\x05\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0".to_vec()).is_none());
        assert!(Lexicon::read(Vec::new()).is_none());
    }
}
