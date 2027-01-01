//! Finds the parts of a text that are useful on their own, such as the phone number in a
//! message. Rules only, like in [`crate::classify`], and a missed piece is better than a
//! wrong one.

mod dates;
mod labels;
mod numbers;
#[cfg(test)]
mod tests;
mod words;

use std::{collections::HashSet, ops::Range};

use crate::{Kind, classify::classify, mark, search::fold};
use labels::Labels;

/// What a piece is, in the order in which people look for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PieceKind {
    /// Something to type in once: to sign in, to confirm, for a discount.
    Code,
    Iban,
    Phone,
    Email,
    Link,
    /// The number of an order, an invoice, a ticket or a parcel.
    Reference,
    Amount,
    Date,
    Time,
    Color,
    Path,
}

impl PieceKind {
    pub fn label(self) -> &'static str {
        match self {
            PieceKind::Code => mark!("Code"),
            PieceKind::Iban => mark!("IBAN"),
            PieceKind::Phone => mark!("Phone number"),
            PieceKind::Email => mark!("Email address"),
            PieceKind::Link => mark!("Link"),
            PieceKind::Reference => mark!("Reference"),
            PieceKind::Amount => mark!("Amount"),
            PieceKind::Date => mark!("Date"),
            PieceKind::Time => mark!("Time"),
            PieceKind::Color => mark!("Color"),
            PieceKind::Path => mark!("File path"),
        }
    }

    /// How many different ones a text may have. A price list has more, and nobody looks
    /// for one of them here.
    fn limit(self, in_code: bool) -> usize {
        match self {
            _ if in_code => 4,
            PieceKind::Iban | PieceKind::Phone | PieceKind::Email | PieceKind::Link => MOST,
            _ => 6,
        }
    }
}

/// A part of a text that can be pasted on its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub kind: PieceKind,
    /// Where it stands in the text, in bytes.
    pub range: Range<usize>,
    /// As it is written there.
    pub text: String,
    /// What a form wants instead, where that differs: an IBAN without its spaces.
    pub plain: Option<String>,
}

impl Piece {
    pub fn to_paste(&self) -> &str {
        self.plain.as_deref().unwrap_or(&self.text)
    }
}

/// How many characters are looked at. It bounds the work for a text of any length.
const READ: usize = 20_000;

/// How many pieces a text gives at most.
const MOST: usize = 12;

/// The useful parts of a text, the best ones first. None for a text that is nothing but
/// one of them, because then the clip itself is what to paste.
pub fn pieces(text: &str) -> Vec<Piece> {
    let text = text.char_indices().nth(READ).map_or(text, |(end, _)| &text[..end]);
    let mut found = scan(text);
    if found.is_empty() || is_all_of(text, &found) {
        return Vec::new();
    }
    let in_code = classify(text).kind == Kind::Code;
    if in_code {
        found.retain(|found| belongs_in_code(&found.piece));
    }
    choose(found, in_code)
}

struct Found {
    piece: Piece,
    /// Whether the words before it say what it is.
    named: bool,
}

/// Goes through the text once. No rule looks further than a few words ahead, so the time
/// grows with the length of the text and with nothing else.
fn scan(text: &str) -> Vec<Found> {
    let mut found = Vec::new();
    let mut labels = Labels::default();
    let mut at = 0;
    while let Some(c) = text[at..].chars().next() {
        let rest = &text[at..];
        if may_start(&text[..at], c)
            && let Some((kind, length)) = recognise(rest, c, &labels)
        {
            let range = at..at + length;
            let written = &text[range.clone()];
            let piece = Piece { kind, range, text: written.to_owned(), plain: plain(kind, written) };
            found.push(Found { piece, named: labels.name(kind) });
            labels.value();
            at += length;
        } else if c.is_alphanumeric() {
            let word = &rest[..run(rest, char::is_alphanumeric)];
            labels.word(word);
            at += word.len();
        } else {
            labels.sign(c);
            at += c.len_utf8();
        }
    }
    found
}

/// What stands at the start of `text`, and how many bytes of it.
fn recognise(text: &str, first: char, labels: &Labels) -> Option<(PieceKind, usize)> {
    use PieceKind::*;
    let near = window(text, 320);
    let rules: &[(PieceKind, &dyn Fn() -> Option<usize>)] = match first {
        '#' => &[(Reference, &|| words::ticket(near, labels)), (Color, &|| words::hex_color(near))],
        '+' | '(' => &[(Phone, &|| numbers::phone(near, labels))],
        '/' | '~' | '\\' => &[(Path, &|| words::path(near))],
        _ if numbers::is_currency_sign(first) => &[(Amount, &|| numbers::amount(near))],
        _ if first.is_ascii_digit() => &[
            (Email, &|| words::email(near)),
            (Link, &|| words::link(text)),
            (Phone, &|| numbers::phone(near, labels)),
            (Date, &|| dates::date(near, labels)),
            (Amount, &|| numbers::amount(near)),
            (Time, &|| dates::time(near, labels)),
            (Code, &|| words::code(near, labels)),
            (Reference, &|| words::reference(near, labels)),
        ],
        _ if first.is_alphabetic() => &[
            (Email, &|| words::email(near)),
            (Link, &|| words::link(text)),
            (Path, &|| words::path(near)),
            (Iban, &|| numbers::iban(near)),
            (Color, &|| words::color_function(near)),
            (Date, &|| dates::month_first(near)),
            (Amount, &|| numbers::amount(near)),
            (Code, &|| words::code(near, labels)),
            (Reference, &|| words::reference(near, labels)),
        ],
        _ => &[],
    };
    rules.iter().find_map(|(kind, rule)| Some((*kind, rule()?)))
}

/// Whether something can begin after `before`, and not only go on: no piece starts inside
/// a word, a longer number or a file name.
fn may_start(before: &str, c: char) -> bool {
    let mut before = before.chars().rev();
    match before.next() {
        None => true,
        // `Tel.0532 123 45 67`, but not `1.2.3`.
        Some('.') => matches!(c, '0'..='9' | '+') && before.next().is_some_and(char::is_alphabetic),
        // Nor in the middle of `1:02:33` and `41.0082,28.9784`.
        Some(':' | ',') => !(c.is_ascii_digit() && before.next().is_some_and(|c| c.is_ascii_digit())),
        Some('-' | '_' | '/' | '\\' | '+' | '#' | '%' | '&' | '@' | '~') => false,
        Some(last) => !last.is_alphanumeric() && !numbers::is_currency_sign(last),
    }
}

/// What a form wants instead of the text as it is written.
fn plain(kind: PieceKind, written: &str) -> Option<String> {
    let plain: String = match kind {
        PieceKind::Iban => written.chars().filter(|c| !c.is_whitespace()).collect(),
        // `123 456` and `G-482913` are typed in as digits.
        PieceKind::Code if !written.trim_start_matches("G-").contains(char::is_alphabetic) => {
            written.chars().filter(char::is_ascii_digit).collect()
        }
        _ => return None,
    };
    let plain = plain.to_ascii_uppercase();
    (plain != written).then_some(plain)
}

/// Whether the text is one piece and nothing else that could be read.
fn is_all_of(text: &str, found: &[Found]) -> bool {
    let [only] = found else {
        return false;
    };
    let Range { start, end } = only.piece.range;
    !text[..start].contains(char::is_alphanumeric) && !text[end..].contains(char::is_alphanumeric)
}

/// Dates, amounts and numbers in code mean something to the program and to nobody else.
fn belongs_in_code(piece: &Piece) -> bool {
    match piece.kind {
        PieceKind::Email | PieceKind::Iban | PieceKind::Color => true,
        PieceKind::Link => piece.text.contains("://"),
        PieceKind::Phone => piece.text.starts_with('+'),
        _ => false,
    }
}

/// Leaves every piece once, drops what the text is full of, and puts the best ones first.
fn choose(mut found: Vec<Found>, in_code: bool) -> Vec<Piece> {
    let mut seen = HashSet::new();
    found.retain(|found| seen.insert((found.piece.kind, value(&found.piece))));
    let too_many = |kind: PieceKind, named: bool| {
        let same = found.iter().filter(|other| other.piece.kind == kind && (!named || other.named));
        same.count() > kind.limit(in_code)
    };
    let kinds: HashSet<_> = found.iter().map(|found| (found.piece.kind, found.named)).collect();
    let dropped: HashSet<_> = kinds.into_iter().filter(|(kind, named)| too_many(*kind, *named)).collect();
    found.retain(|found| !dropped.contains(&(found.piece.kind, found.named)));
    // The sort is stable, so pieces of one kind keep the order they have in the text. Only a
    // total goes before the prices it is made of.
    found.sort_by_key(|found| (found.piece.kind, found.piece.kind == PieceKind::Amount && !found.named));
    found.truncate(MOST);
    found.into_iter().map(|found| found.piece).collect()
}

/// The same for two ways to write one thing: `+90 532 …` and `0532 …`.
fn value(piece: &Piece) -> String {
    if piece.kind == PieceKind::Phone {
        let digits: String = piece.text.chars().filter(char::is_ascii_digit).collect();
        return digits[digits.len().saturating_sub(10)..].to_owned();
    }
    fold(piece.to_paste().trim_end_matches('/'))
}

// What the rules read with

/// The start of the text, so that no rule looks further.
fn window(text: &str, bytes: usize) -> &str {
    &text[..text.floor_char_boundary(bytes)]
}

/// How many bytes at the start consist of characters that fit.
fn run(text: &str, fits: impl Fn(char) -> bool) -> usize {
    text.find(|c| !fits(c)).unwrap_or(text.len())
}

fn digits(text: &str) -> usize {
    run(text, |c| c.is_ascii_digit())
}

/// Spaces that stay on the line. There may be none.
fn spaces(text: &str) -> usize {
    run(text, |c| matches!(c, ' ' | '\u{a0}' | '\u{202f}'))
}

/// The letters at the start, the way the search sees them: `MÄRZ` is `marz`.
fn word(text: &str) -> (String, usize) {
    let length = run(window(text, 40), char::is_alphabetic);
    (fold(&text[..length]), length)
}

/// Whether a value may end before `rest`: not in the middle of a word, a version, a hash or
/// a longer number.
fn ends(rest: &str) -> bool {
    let mut rest = rest.chars();
    match rest.next() {
        Some('.' | ',' | ':' | '-' | '/' | '+' | '=' | '&' | '#') => {
            !rest.next().is_some_and(char::is_alphanumeric)
        }
        Some(c) => !c.is_alphanumeric() && !matches!(c, '_' | '%' | '\\' | '@' | '°'),
        None => true,
    }
}
