//! Reads a word out of the way a finger takes over the keys, without being lifted.
//!
//! Every word has an ideal way, from the middle of one key to the next. The word whose way is most like the one of
//! the finger is meant, unless another one is much more likely at this place.

use crate::words::{Lexicon, Scorer, lower, push_plain};

/// How many points of a way are compared.
const POINTS: usize = 40;

type Point = (f32, f32);

/// Where the letters are. All lengths are widths of a key.
pub struct Keys {
    letters: Vec<(char, Point)>,
}

impl Keys {
    /// `places` has x and y of each letter in pixels.
    pub fn new(letters: &str, places: &[f32], width: f32) -> Keys {
        let points = places.as_chunks().0.iter().map(|[x, y]| (x / width, y / width));
        Keys { letters: letters.chars().zip(points).collect() }
    }

    fn place(&self, letter: char) -> Option<Point> {
        let find = |letter: char| self.letters.iter().find(|(other, _)| *other == letter).map(|(_, at)| *at);
        find(letter).or_else(|| {
            // An é is on the e, if it has no key of its own.
            let mut plain = Vec::new();
            push_plain(&mut plain, letter);
            find(char::from(*plain.first()?))
        })
    }

    /// The ideal way of a word. Nobody stops for the same letter twice.
    fn way(&self, word: &str) -> Option<Vec<Point>> {
        let mut way: Vec<Point> = Vec::with_capacity(word.len());
        for letter in word.chars().filter(|letter| letter.is_alphabetic()) {
            let at = self.place(letter)?;
            if way.last() != Some(&at) {
                way.push(at);
            }
        }
        (!way.is_empty()).then_some(way)
    }
}

/// The likeliest words for the way of a finger, the best first.
pub fn read(
    lexicon: &Lexicon,
    scorer: &Scorer,
    keys: &Keys,
    path: &[f32],
    width: f32,
    language: &str,
) -> Vec<(f32, String)> {
    let finger: Vec<Point> = path.as_chunks().0.iter().map(|[x, y]| (x / width, y / width)).collect();
    let (Some(&start), Some(&end)) = (finger.first(), finger.last()) else { return Vec::new() };
    let long = length(&finger);
    let drawn = spread(&finger, long);
    let centered = center(&drawn);
    let mut found: Vec<(f32, String)> = Vec::new();
    let mut first_letters: Vec<u8> = Vec::new();
    for (letter, at) in &keys.letters {
        if distance(*at, start) < 1.5 {
            push_plain(&mut first_letters, *letter);
        }
    }
    first_letters.sort_unstable();
    first_letters.dedup();
    let mut offer = |word: &str, score: f32| {
        let Some(way) = keys.way(&lower(word, language)) else { return };
        let (from, to) = (way[0], way[way.len() - 1]);
        if way.len() < 2 || distance(from, start) > 1.5 || distance(to, end) > 1.6 {
            return;
        }
        let ideal = length(&way);
        // Fingers cut corners, but they do not go half the way or twice.
        if ideal < 0.62 * long - 0.6 || ideal > 1.45 * long + 0.9 {
            return;
        }
        let points = spread(&way, ideal);
        let far = mean(&drawn, &points);
        if far > 1.15 {
            return;
        }
        let shape = mean(&centered, &center(&points));
        let ends = distance(from, start).powi(2) + distance(to, end).powi(2);
        let unlike =
            9.0 * far * far + 11.0 * shape * shape + 1.1 * ends + 0.7 * (ideal - long).abs() / long.max(1.0);
        // Measured with 3,000 common words and an unsteady finger: 90 of 100 are right at once, and nearly all
        // are among the first four.
        found.push((0.55 * score - 0.65 * unlike, word.to_owned()));
    };
    for letter in first_letters {
        for at in lexicon.range(&[letter]) {
            offer(lexicon.word(at as u32), scorer.of(at as u32));
        }
    }
    for (word, form) in scorer.own_words() {
        offer(form, scorer.of_learned(word));
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.truncate(6);
    found
}

fn distance(a: Point, b: Point) -> f32 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

fn length(way: &[Point]) -> f32 {
    way.windows(2).map(|pair| distance(pair[0], pair[1])).sum()
}

/// As many points as always, with the same distance from each to the next.
fn spread(way: &[Point], long: f32) -> [Point; POINTS] {
    let mut out = [way[0]; POINTS];
    let step = long / (POINTS - 1) as f32;
    if step <= 0.0 {
        return out;
    }
    let (mut at, mut left) = (1, step);
    let mut here = way[0];
    for pair in way.windows(2) {
        let to = pair[1];
        loop {
            let rest = distance(here, to);
            if rest < left || at >= POINTS - 1 {
                left -= rest.min(left);
                here = to;
                break;
            }
            let share = left / rest;
            here = (here.0 + share * (to.0 - here.0), here.1 + share * (to.1 - here.1));
            out[at] = here;
            at += 1;
            left = step;
        }
    }
    for point in &mut out[at..] {
        *point = way[way.len() - 1];
    }
    out
}

/// The same way around the middle, so that only its shape counts.
fn center(points: &[Point; POINTS]) -> [Point; POINTS] {
    let sum = points.iter().fold((0.0, 0.0), |sum, at| (sum.0 + at.0, sum.1 + at.1));
    let middle = (sum.0 / POINTS as f32, sum.1 / POINTS as f32);
    points.map(|at| (at.0 - middle.0, at.1 - middle.1))
}

fn mean(a: &[Point; POINTS], b: &[Point; POINTS]) -> f32 {
    a.iter().zip(b).map(|(a, b)| distance(*a, *b)).sum::<f32>() / POINTS as f32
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
        let (letters, places) = keys();
        let (lexicon, learned) = (turkish(), Learned::default());
        let scorer = Scorer::new(&lexicon, &learned, None, before, "tr");
        let keys = Keys::new(&letters.iter().collect::<String>(), &places, 100.0);
        read(&lexicon, &scorer, &keys, &finger(word), 100.0, "tr")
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

    #[test]
    fn nonsense_is_nothing() {
        assert_eq!(read_word("qpqpqp", None), "");
    }
}
