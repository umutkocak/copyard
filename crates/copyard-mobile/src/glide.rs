//! Reads a word out of the way a finger takes over the keys, without being lifted.
//!
//! The ideal way of a word goes in straight lines from the middle of one key to the next. The way of the finger is
//! laid on these lines piece by piece, in their order, where it costs least: it should be near the line, go in its
//! direction and pass the letter at its end. The word that costs least is meant, unless another one is much more
//! likely at this place.
//!
//! The weights below were found with 3,600 swipes real people have given to the corpus of swipe.futo.org. Of 1,800
//! others, which had no part in that, 91 of 100 are read right at once, and 97 are among the first three.

use crate::words::{Lexicon, Scorer, lower, push_plain};

type Point = (f32, f32);

/// The way is looked at in steps of this length. All lengths are tenths of the width of the letters, as fingers are
/// as unsteady on narrow keys as on wide ones.
const STEP: f32 = 0.4;
const MOST_STEPS: usize = 200;
/// What a step costs beside the line, and what it costs in another direction.
const BESIDE: f32 = 0.16;
const ASTRAY: f32 = 1.12;
/// What it costs to pass a letter in some distance. One looks where one begins, but hardly where one ends.
const FIRST: f32 = 3.9;
const PASSED: f32 = 1.2;
const LAST: f32 = 1.1;
/// How much it counts that a word is likely.
const LIKELY: f32 = 0.6;
/// How far from the first and from the last letter a finger may be.
const REACH: f32 = 2.0;
/// Nobody means a word that costs more than this for each step.
const MOST_COST: f32 = 0.9;
/// The letters up to here: Latin with all its marks.
const LETTERS: u32 = 0x180;
/// So many words are found.
const WORDS: usize = 6;

/// Where the letters are.
pub struct Keys {
    letters: Vec<(char, Point)>,
    unit: f32,
}

impl Keys {
    /// `places` has x and y of each letter in pixels, and a key is `width` wide.
    pub fn new(letters: &str, places: &[f32], width: f32) -> Keys {
        let places = places.as_chunks().0;
        let (from, to) =
            places.iter().fold((f32::MAX, f32::MIN), |(from, to), [x, _]| (from.min(*x), to.max(*x)));
        let unit = ((to - from + width) / 10.0).max(1.0);
        let points = places.iter().map(|[x, y]| (x / unit, y / unit));
        Keys { letters: letters.chars().zip(points).collect(), unit }
    }

    fn find(&self, letter: char) -> Option<usize> {
        let find = |letter: char| self.letters.iter().position(|(other, _)| *other == letter);
        find(letter).or_else(|| {
            // An é is on the e, if it has no key of its own.
            let mut plain = Vec::new();
            push_plain(&mut plain, letter);
            find(char::from(*plain.first()?))
        })
    }

    /// The same for a letter that may be a large one.
    fn find_any(&self, letter: char, language: &str) -> Option<usize> {
        let small = lower(letter.encode_utf8(&mut [0; 4]), language);
        letter.is_alphabetic().then(|| self.find(small.chars().next()?)).flatten()
    }

    /// The letters of some keys without their marks, each once.
    fn plain(&self, some: &[bool]) -> Vec<u8> {
        let mut plain = Vec::new();
        for ((letter, _), _) in self.letters.iter().zip(some).filter(|(_, is_there)| **is_there) {
            push_plain(&mut plain, *letter);
        }
        plain.sort_unstable();
        plain.dedup();
        plain
    }

    /// The keys that are near enough to be meant.
    fn near(&self, at: Point) -> Vec<bool> {
        self.letters.iter().map(|(_, key)| square(*key, at) < REACH * REACH).collect()
    }
}

/// The likeliest words for the way of a finger, the best first.
pub fn read(
    lexicon: &Lexicon,
    scorer: &Scorer,
    keys: &Keys,
    path: &[f32],
    language: &str,
) -> Vec<(f32, String)> {
    let steps = steps(path, keys.unit);
    let (Some(first), Some(last)) = (steps.first(), steps.last()) else { return Vec::new() };
    let (begins, ends) = (keys.near(first.0), keys.near(last.0));
    let (first_letters, last_letters) = (keys.plain(&begins), keys.plain(&ends));
    let mut reader = Reader {
        begins,
        ends,
        finger: Finger::new(keys, &steps),
        known: (0..LETTERS).map(|number| keys.find_any(char::from_u32(number)?, language)).collect(),
        way: Vec::new(),
        rows: Vec::new(),
        depth: 0,
        found: Vec::new(),
    };
    // What the user has typed before and what is likely here comes first, and then what is common everywhere. With good
    // words at hand from the beginning, most of the others are soon out.
    for (word, form) in scorer.own_words() {
        reader.offer(form, || scorer.of_learned(word));
    }
    for at in scorer.known_here() {
        reader.offer(lexicon.word(at), || scorer.of(at));
    }
    for is_common in [true, false] {
        for &letter in &first_letters {
            for at in lexicon.range(&[letter]).map(|at| at as u32) {
                if lexicon.is_common(at) == is_common && last_letters.contains(&lexicon.last_letter(at)) {
                    reader.offer(lexicon.word(at), || scorer.alone(lexicon.rare(at)));
                }
            }
        }
    }
    reader.found
}

/// What the way up to a letter costs, if the finger passes the letter at a step, for each of them.
struct Row {
    letter: usize,
    costs: Vec<f32>,
    least: f32,
    /// What it costs if this is the last letter.
    end: f32,
}

struct Reader<'a> {
    begins: Vec<bool>,
    ends: Vec<bool>,
    finger: Finger<'a>,
    /// The key of each letter by its number in Unicode, as far as the languages with a list go. `None` for what has no
    /// key.
    known: Vec<Option<usize>>,
    way: Vec<usize>,
    /// One for each letter of the last word. Words with the same beginning follow each other, so they share it.
    rows: Vec<Row>,
    depth: usize,
    found: Vec<(f32, String)>,
}

impl Reader<'_> {
    fn offer(&mut self, word: &str, likely: impl FnOnce() -> f32) {
        let letters = word.chars().filter(|letter| letter.is_alphabetic());
        self.way.clear();
        for letter in letters {
            let Some(key) = self.known.get(letter as usize).copied().flatten() else { return };
            // Nobody stops for the same letter twice.
            if self.way.last() != Some(&key) {
                self.way.push(key);
            }
        }
        if self.way.len() < 2 || !self.begins[self.way[0]] || !self.ends[self.way[self.way.len() - 1]] {
            return;
        }
        let worst = if self.found.len() < WORDS { f32::MIN } else { self.found[WORDS - 1].0 };
        let likely = LIKELY * likely();
        // The ends alone may already cost too much.
        let most = likely - worst - self.finger.last(self.way[self.way.len() - 1]);
        if self.finger.first(self.way[0]) > most {
            return;
        }
        let Some(cost) = self.cost(most) else { return };
        let score = likely - cost;
        if score <= worst || self.found.iter().any(|(_, other)| other == word) {
            return;
        }
        let at = self.found.partition_point(|(other, _)| *other >= score);
        self.found.insert(at, (score, word.to_owned()));
        self.found.truncate(WORDS);
    }

    /// What the way of a word costs, unless it is clear on the way that it is more than `most` without its end.
    fn cost(&mut self, most: f32) -> Option<f32> {
        let rows = self.rows[..self.depth].iter().map(|row| row.letter);
        self.depth = rows.zip(&self.way).take_while(|(row, key)| row == *key).count();
        while self.depth < self.way.len() {
            let letter = self.way[self.depth];
            if self.rows.len() == self.depth {
                self.rows.push(Row { letter, costs: vec![0.0; self.finger.count], least: 0.0, end: 0.0 });
            }
            let (before, after) = self.rows.split_at_mut(self.depth);
            match before.last() {
                None => self.finger.begin(&mut after[0], letter),
                Some(before) if before.least > most => return None,
                Some(before) => self.finger.follow(before, &mut after[0], letter),
            }
            self.depth += 1;
        }
        let cost = self.rows[self.depth - 1].end;
        (cost < MOST_COST * self.finger.count as f32 + 4.0).then_some(cost)
    }
}

/// The way of a finger, with what its steps cost for the letters and for the lines between them.
struct Finger<'a> {
    keys: &'a Keys,
    steps: &'a [(Point, Point)],
    count: usize,
    /// For each letter all steps.
    passed: Vec<f32>,
    /// The same for each line from one letter to another, as soon as a word needs it.
    lines: Vec<Option<Box<[f32]>>>,
}

impl<'a> Finger<'a> {
    fn new(keys: &'a Keys, steps: &'a [(Point, Point)]) -> Self {
        let cost = |key: Point| steps.iter().map(move |(at, _)| PASSED * square(*at, key));
        let passed = keys.letters.iter().flat_map(|(_, key)| cost(*key)).collect();
        Finger { keys, steps, count: steps.len(), passed, lines: vec![None; keys.letters.len().pow(2)] }
    }

    fn first(&self, letter: usize) -> f32 {
        FIRST * square(self.steps[0].0, self.keys.letters[letter].1)
    }

    fn last(&self, letter: usize) -> f32 {
        LAST * square(self.steps[self.count - 1].0, self.keys.letters[letter].1)
    }

    fn begin(&self, row: &mut Row, letter: usize) {
        row.letter = letter;
        // So much that it never comes down again, and still a number one can add to.
        row.costs.fill(f32::MAX / 4.0);
        row.costs[0] = self.first(letter);
        row.least = row.costs[0];
    }

    fn follow(&mut self, before: &Row, row: &mut Row, letter: usize) {
        let place = before.letter * self.keys.letters.len() + letter;
        let line = self.lines[place].get_or_insert_with(|| {
            line(self.steps, self.keys.letters[before.letter].1, self.keys.letters[letter].1)
        });
        let passed = &self.passed[letter * self.count..][..self.count];
        let (mut cost, mut least) = (f32::MAX / 4.0, f32::MAX);
        for (((after, before), line), passed) in row.costs.iter_mut().zip(&before.costs).zip(line).zip(passed)
        {
            // Either the finger is still on the line, or it begins it here.
            cost = (cost + *line).min(*before);
            *after = cost + passed;
            least = least.min(*after);
        }
        row.letter = letter;
        row.least = least;
        row.end = cost + self.last(letter);
    }
}

/// What each step costs on the line between two keys.
fn line(steps: &[(Point, Point)], from: Point, to: Point) -> Box<[f32]> {
    let long = square(from, to).sqrt().max(0.001);
    let (x, y) = ((to.0 - from.0) / long, (to.1 - from.1) / long);
    let cost = |(at, goes): &(Point, Point)| {
        let along = ((at.0 - from.0) * x + (at.1 - from.1) * y).clamp(0.0, long);
        BESIDE * square(*at, (from.0 + along * x, from.1 + along * y))
            + ASTRAY * (1.0 - goes.0 * x - goes.1 * y)
    };
    steps.iter().map(cost).collect()
}

/// The way in steps of the same length, each with the direction the finger goes in there.
fn steps(path: &[f32], unit: f32) -> Vec<(Point, Point)> {
    let way: Vec<Point> = path.as_chunks().0.iter().map(|[x, y]| (x / unit, y / unit)).collect();
    let long: f32 = way.windows(2).map(|pair| square(pair[0], pair[1]).sqrt()).sum();
    if long < STEP {
        return Vec::new();
    }
    let count = ((long / STEP) as usize + 2).min(MOST_STEPS);
    let step = long / (count - 1) as f32;
    let mut points = vec![way[0]];
    let mut left = step;
    for pair in way.windows(2) {
        let (mut here, to) = (pair[0], pair[1]);
        let mut rest = square(here, to).sqrt();
        while rest >= left && points.len() < count - 1 {
            let share = left / rest;
            here = (here.0 + share * (to.0 - here.0), here.1 + share * (to.1 - here.1));
            points.push(here);
            rest -= left;
            left = step;
        }
        left -= rest;
    }
    points.push(way[way.len() - 1]);
    let goes = |at: usize| {
        let (from, to) = (points[at.saturating_sub(1)], points[(at + 1).min(points.len() - 1)]);
        let long = square(from, to).sqrt().max(0.001);
        ((to.0 - from.0) / long, (to.1 - from.1) / long)
    };
    points.iter().enumerate().map(|(at, point)| (*point, goes(at))).collect()
}

fn square(a: Point, b: Point) -> f32 {
    (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::{Learned, tests::turkish};

    /// The Turkish layout with keys that are 100 wide and 140 high.
    fn keys() -> (Vec<char>, Vec<f32>) {
        let rows = [("qwertyuıopğü", 50.0), ("asdfghjklşi", 100.0), ("zxcvbnmöç", 200.0)];
        let mut letters = Vec::new();
        let mut places = Vec::new();
        for (row, (keys, left)) in rows.iter().enumerate() {
            for (at, key) in keys.chars().enumerate() {
                letters.push(key);
                places.extend([left + 100.0 * at as f32, 70.0 + 140.0 * row as f32]);
            }
        }
        (letters, places)
    }

    /// A finger that goes to each letter, a little beside it.
    fn finger(word: &str) -> Vec<f32> {
        let (letters, places) = keys();
        let mut path: Vec<f32> = Vec::new();
        for (count, letter) in word.chars().enumerate() {
            let at = letters.iter().position(|key| *key == letter).unwrap();
            let (x, y) = (
                places[2 * at] + [14.0, -18.0, 9.0][count % 3],
                places[2 * at + 1] + [-16.0, 20.0][count % 2],
            );
            if let [.., from_x, from_y] = path[..] {
                path.extend((1..8).flat_map(|step| {
                    let share = step as f32 / 8.0;
                    [from_x + share * (x - from_x), from_y + share * (y - from_y)]
                }));
            }
            path.extend([x, y]);
        }
        path
    }

    fn read_word(word: &str, before: Option<&str>) -> String {
        read_in(&turkish(), word, before)
    }

    fn read_in(lexicon: &Lexicon, word: &str, before: Option<&str>) -> String {
        let (letters, places) = keys();
        let learned = Learned::default();
        let scorer = Scorer::new(lexicon, &learned, None, before, "tr");
        let keys = Keys::new(&letters.iter().collect::<String>(), &places, 100.0);
        read(lexicon, &scorer, &keys, &finger(word), "tr")
            .first()
            .map(|(_, word)| word.clone())
            .unwrap_or_default()
    }

    #[test]
    fn a_way_is_read() {
        for word in ["merhaba", "umarım", "umut", "değil", "yazarken", "çok", "akşam", "bu"] {
            assert_eq!(read_word(word, None), word);
        }
        assert_eq!(read_word("istanbul", None), "İstanbul");
    }

    /// With the list of the keyboard, where `koloni` and `lobi` are near.
    #[test]
    fn everyday_words_are_read() {
        let list = concat!(env!("CARGO_MANIFEST_DIR"), "/../../android/app/src/main/res/raw/words_tr.bin");
        let lexicon = Lexicon::load(list.as_ref()).unwrap();
        for word in
            ["kombi", "koloni", "petek", "fatura", "kargo", "teşekkürler", "konjonktürel", "whatsapptan"]
        {
            assert_eq!(read_in(&lexicon, word, None), word);
        }
    }

    #[test]
    fn nonsense_is_nothing() {
        assert_eq!(read_word("qpqpqp", None), "");
    }
}
