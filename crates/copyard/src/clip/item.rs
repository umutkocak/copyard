use std::ops::Range;

use copyard_core::{ClipRow, Kind, classify, search};
use gpui::{Hsla, Rgba, SharedString};

use super::{
    highlight::{self, Token},
    when::Local,
    words,
};

/// Lines of code a card can show below its headline.
const CODE_LINES: usize = 6;

/// A clip with everything about its look that does not change while it is on screen, so
/// drawing a frame only puts the parts together.
#[derive(Clone)]
pub struct Item {
    pub row: ClipRow,
    pub head: Piece,
    /// The text below the headline. Code has a piece for every line, because it is cut at
    /// the edge and other text wraps.
    pub body: Vec<Piece>,
    /// The body in a few words, when there is only one line for the clip.
    pub tail: SharedString,
    pub facts: SharedString,
    /// The site it was copied from, unless the clip says so itself.
    pub site: Option<Piece>,
    pub swatch: Option<Hsla>,
    /// The local day it was last used, see [`Local::day`].
    pub day: i64,
}

/// A text with the places that are coloured as code and those that match the search.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Piece {
    pub text: SharedString,
    pub code: Vec<(Range<usize>, Token)>,
    pub matches: Vec<Range<usize>>,
}

impl Piece {
    fn new(text: &str, code: Vec<(Range<usize>, Token)>, search: &str) -> Piece {
        let matches = if search.is_empty() { Vec::new() } else { search::matches(text, search) };
        Piece { text: text.to_owned().into(), code, matches }
    }

    /// One piece for every line of `code`. The colours come from looking at all of it.
    fn lines(code: &str, language: Option<&str>, search: &str) -> Vec<Piece> {
        let colors = highlight::highlight(code, language);
        let mut start = 0;
        let pieces = code.split('\n').take(CODE_LINES + 1).map(|line| {
            let place = start..start + line.len();
            start = place.end + 1;
            let inside = colors.iter().filter_map(|(range, token)| {
                let (from, to) = (range.start.max(place.start), range.end.min(place.end));
                (from < to).then(|| (from - place.start..to - place.start, *token))
            });
            Piece::new(line, inside.collect(), search)
        });
        pieces.collect()
    }
}

impl Item {
    /// `search` is the text part of the query that found the clip.
    pub fn new(row: ClipRow, search: &str) -> Item {
        let words = words::words(&row);
        let search = if row.sensitive { "" } else { search };
        let plain = |text: &str| Piece::new(text, Vec::new(), search);
        let language = row.language.as_deref();
        let (head, body) = match row.kind {
            Kind::Code if row.sensitive => (plain(&words.head), Vec::new()),
            // A name is not code, but what follows it is.
            Kind::Code if row.title.is_some() => {
                (plain(&words.head), Piece::lines(&words.body, language, search))
            }
            Kind::Code => {
                let mut lines = Piece::lines(&format!("{}\n{}", words.head, words.body), language, search);
                let body = if words.body.is_empty() { Vec::new() } else { lines.split_off(1) };
                (lines.swap_remove(0), body)
            }
            _ if words.body.is_empty() => (plain(&words.head), Vec::new()),
            _ => (plain(&words.head), vec![plain(&words.body)]),
        };
        let color = (row.kind == Kind::Color).then(|| classify::parse_color(&row.preview)).flatten();
        Item {
            head,
            body,
            tail: words::tail(&row, &words).into(),
            facts: words::facts(&row).join(" · ").into(),
            site: words::site(&row).map(plain),
            swatch: color.map(self::color),
            day: Local::new(row.used_at).day,
            row,
        }
    }

    /// The name for messages and for what hangs at the pointer.
    pub fn name(&self) -> SharedString {
        if self.head.text.is_empty() { self.facts.clone() } else { self.head.text.clone() }
    }
}

pub fn color(color: classify::Rgba) -> Hsla {
    let part = |value: u8| f32::from(value) / 255.;
    Rgba { r: part(color.r), g: part(color.g), b: part(color.b), a: part(color.a) }.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_of_code_keeps_its_colours() {
        let code = "let a = \"x\";\nlet b = 2;";
        let whole = highlight::highlight(code, Some("Rust"));
        let lines = Piece::lines(code, Some("Rust"), "");
        assert_eq!(
            lines.iter().map(|line| line.text.as_ref()).collect::<Vec<_>>(),
            ["let a = \"x\";", "let b = 2;"]
        );
        let second = lines[1].code.iter().map(|(range, token)| (range.start + 13..range.end + 13, *token));
        assert!(second.clone().count() > 0);
        assert!(second.clone().all(|colored| whole.contains(&colored)));
    }

    #[test]
    fn a_text_over_two_lines_is_coloured_in_both() {
        let lines = Piece::lines("/* one\ntwo */", Some("Rust"), "");
        assert!(lines.iter().all(|line| line.code == [(0..6, Token::Comment)]));
    }
}
