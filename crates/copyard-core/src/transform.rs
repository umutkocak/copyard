//! Things to do with the text of a clip before pasting it.

use std::borrow::Cow;
use std::collections::HashSet;
use std::fmt::Write;
use std::ops::Range;

use serde::de::IgnoredAny;

use crate::{classify, mark, search, t};

#[cfg(test)]
mod tests;

/// One text action. [`Transform::ALL`] has them in the order menus show them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Transform {
    Trim,
    Upper,
    Lower,
    Title,
    Sentence,
    Camel,
    Snake,
    Kebab,
    CollapseSpaces,
    RemoveEmptyLines,
    JoinLines,
    SortLines,
    ReverseLines,
    UniqueLines,
    NumberLines,
    Quote,
    Unquote,
    FormatJson,
    MinifyJson,
    UrlEncode,
    UrlDecode,
    Base64Encode,
    Base64Decode,
    HtmlToText,
    StripTracking,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum TransformError {
    #[error("{}", t!("This text is not valid JSON"))]
    Json,
    #[error("{}", t!("This text is not valid Base64"))]
    Base64,
    #[error("{}", t!("This text is not a valid encoded URL"))]
    Url,
    #[error("{}", t!("This text has no link"))]
    NoLink,
}

/// Up to this size, [`Transform::suits`] tries the action to see whether it changes
/// anything. For longer texts a look at them has to do.
const TRY_BYTES: usize = 20 * 1024;

impl Transform {
    /// Every action, one section after the other.
    pub const ALL: &'static [Transform] = &[
        Transform::Upper,
        Transform::Lower,
        Transform::Title,
        Transform::Sentence,
        Transform::Camel,
        Transform::Snake,
        Transform::Kebab,
        Transform::JoinLines,
        Transform::SortLines,
        Transform::ReverseLines,
        Transform::UniqueLines,
        Transform::NumberLines,
        Transform::Trim,
        Transform::CollapseSpaces,
        Transform::RemoveEmptyLines,
        Transform::StripTracking,
        Transform::Quote,
        Transform::Unquote,
        Transform::FormatJson,
        Transform::MinifyJson,
        Transform::UrlEncode,
        Transform::UrlDecode,
        Transform::Base64Encode,
        Transform::Base64Decode,
        Transform::HtmlToText,
    ];

    /// The words in the menu, for example "Remove empty lines".
    pub fn label(self) -> &'static str {
        match self {
            Transform::Trim => mark!("Trim both ends"),
            Transform::Upper => mark!("Upper case"),
            Transform::Lower => mark!("Lower case"),
            Transform::Title => mark!("Title case"),
            Transform::Sentence => mark!("Sentence case"),
            Transform::Camel => mark!("Camel case"),
            Transform::Snake => mark!("Snake case"),
            Transform::Kebab => mark!("Kebab case"),
            Transform::CollapseSpaces => mark!("Remove extra spaces"),
            Transform::RemoveEmptyLines => mark!("Remove empty lines"),
            Transform::JoinLines => mark!("Join lines"),
            Transform::SortLines => mark!("Sort lines"),
            Transform::ReverseLines => mark!("Reverse lines"),
            Transform::UniqueLines => mark!("Remove duplicate lines"),
            Transform::NumberLines => mark!("Number lines"),
            Transform::Quote => mark!("Add quotes"),
            Transform::Unquote => mark!("Remove quotes"),
            Transform::FormatJson => mark!("Format JSON"),
            Transform::MinifyJson => mark!("Minify JSON"),
            Transform::UrlEncode => mark!("URL encode"),
            Transform::UrlDecode => mark!("URL decode"),
            Transform::Base64Encode => mark!("Base64 encode"),
            Transform::Base64Decode => mark!("Base64 decode"),
            Transform::HtmlToText => mark!("HTML to text"),
            Transform::StripTracking => mark!("Remove link tracking"),
        }
    }

    /// The menu section: "Case", "Lines", "Clean up", "Convert".
    pub fn section(self) -> &'static str {
        match self {
            Transform::Upper
            | Transform::Lower
            | Transform::Title
            | Transform::Sentence
            | Transform::Camel
            | Transform::Snake
            | Transform::Kebab => mark!("Case"),
            Transform::JoinLines
            | Transform::SortLines
            | Transform::ReverseLines
            | Transform::UniqueLines
            | Transform::NumberLines => mark!("Lines"),
            Transform::Trim
            | Transform::CollapseSpaces
            | Transform::RemoveEmptyLines
            | Transform::StripTracking => mark!("Clean up"),
            Transform::Quote
            | Transform::Unquote
            | Transform::FormatJson
            | Transform::MinifyJson
            | Transform::UrlEncode
            | Transform::UrlDecode
            | Transform::Base64Encode
            | Transform::Base64Decode
            | Transform::HtmlToText => mark!("Convert"),
        }
    }

    pub fn apply(self, text: &str) -> Result<String, TransformError> {
        let result = match self {
            Transform::Trim => text.trim().to_owned(),
            Transform::Upper => upper(text, is_turkish(text)),
            Transform::Lower => lower(text, is_turkish(text)),
            Transform::Title => title_case(text),
            Transform::Sentence => sentence_case(text),
            Transform::Camel => rename_lines(text, camel_case),
            Transform::Snake => rename_lines(text, |words, turkish| lower(&words.join("_"), turkish)),
            Transform::Kebab => rename_lines(text, |words, turkish| lower(&words.join("-"), turkish)),
            Transform::CollapseSpaces => on_lines(text, collapse_spaces),
            Transform::RemoveEmptyLines => on_lines(text, |lines| lines.retain(|line| !is_blank(line))),
            Transform::JoinLines => join_lines(text),
            Transform::SortLines => on_lines(text, |lines| sort_lines(lines, is_turkish(text))),
            Transform::ReverseLines => on_lines(text, |lines| lines.reverse()),
            Transform::UniqueLines => on_lines(text, unique_lines),
            Transform::NumberLines => on_lines(text, number_lines),
            Transform::Quote => format!("\"{}\"", text.trim().replace('"', "\\\"")),
            Transform::Unquote => unquote(text),
            Transform::FormatJson => format_json(valid_json(text)?),
            Transform::MinifyJson => JsonTokens(valid_json(text)?).collect(),
            Transform::UrlEncode => url_encode(text),
            Transform::UrlDecode => url_decode(text).ok_or(TransformError::Url)?,
            Transform::Base64Encode => base64_encode(text.as_bytes()),
            Transform::Base64Decode => base64_decode(text).ok_or(TransformError::Base64)?,
            Transform::HtmlToText => html_to_text(text),
            Transform::StripTracking => strip_tracking(text).ok_or(TransformError::NoLink)?,
        };
        Ok(result)
    }

    /// Whether the action makes sense for this text, so menus can stay short.
    pub fn suits(self, text: &str) -> bool {
        let is_short = text.len() <= TRY_BYTES;
        let looks_right = match self {
            Transform::Upper | Transform::Lower | Transform::Sentence => !is_address(text),
            Transform::Title => is_one_line(text) && text.len() <= 300 && !is_address(text),
            Transform::Camel | Transform::Snake | Transform::Kebab => {
                let has_words = text.contains(char::is_alphabetic) && !is_address(text);
                is_one_line(text) && text.len() <= 100 && has_words
            }
            Transform::JoinLines
            | Transform::SortLines
            | Transform::ReverseLines
            | Transform::UniqueLines
            | Transform::NumberLines => text.lines().filter(|line| !is_blank(line)).nth(1).is_some(),
            Transform::Trim => text.trim().len() < text.len(),
            Transform::CollapseSpaces => is_short || text.contains("  "),
            Transform::RemoveEmptyLines => text.lines().any(is_blank),
            Transform::StripTracking => text.contains('?') && (is_short || text.contains("://")),
            Transform::Quote => {
                is_one_line(text) && text.len() <= 2000 && !is_blank(text) && unquote(text) == text
            }
            Transform::Unquote => text.trim_start().starts_with(['"', '\'', '`', '“', '„', '‘', '«', '>']),
            Transform::FormatJson | Transform::MinifyJson => {
                let text = text.trim();
                text.starts_with('{') && text.ends_with('}') || text.starts_with('[') && text.ends_with(']')
            }
            Transform::UrlEncode => is_one_line(text) && text.len() <= 2000,
            Transform::UrlDecode => text.split('%').nth(1).is_some_and(|part| escaped_byte(part).is_some()),
            Transform::Base64Encode => !is_blank(text),
            Transform::Base64Decode => is_like_base64(text),
            Transform::HtmlToText => has_markup(text),
        };
        looks_right && (!is_short || self.apply(text).is_ok_and(|result| result != text))
    }
}

fn is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

fn is_one_line(text: &str) -> bool {
    !text.trim().contains('\n')
}

/// Links and e-mail addresses, which stop working when their letters change.
fn is_address(text: &str) -> bool {
    let text = text.trim();
    classify::is_link(text) || classify::is_email(text)
}

/// Whether to pair `i` with `İ` and `ı` with `I`.
fn is_turkish(text: &str) -> bool {
    let has = |letters: &str| text.contains(|c: char| !c.is_ascii() && letters.contains(c));
    if has("ğĞıİ") {
        return true;
    }
    if has("şŞ") {
        // Romanian, Kurdish and Turkmen have it too, next to letters that Turkish lacks.
        return !has("ăĂţŢêÊäÄňŇ");
    }
    if !has("çÇöÖüÜ") {
        return false;
    }
    // French, German and many others share these three, so more has to speak for Turkish.
    let small = text.to_lowercase();
    let is_foreign = |c: char| !c.is_ascii() && "àáãäåæèéêëìíïñòóõøœùúýßőű".contains(c);
    if small.contains(is_foreign) {
        return false;
    }
    // Where `ç` stands for a soft c, it is never needed before these vowels.
    ["çe", "çi", "çö", "çü"].iter().any(|start| small.contains(start))
        || small.split(|c: char| !c.is_alphabetic()).any(|word| TURKISH_WORDS.contains(&word))
}

/// Frequent words that are not written like a word of the languages that share `ç`, `ö`
/// and `ü`.
const TURKISH_WORDS: &[&str] = &[
    "ancak",
    "bir",
    "biri",
    "birlikte",
    "bizim",
    "bu",
    "buna",
    "bunu",
    "bunun",
    "böyle",
    "bölüm",
    "bütün",
    "büyük",
    "daha",
    "dört",
    "dünya",
    "düzenle",
    "evet",
    "gibi",
    "gönder",
    "göre",
    "görüntü",
    "gün",
    "güncel",
    "günler",
    "güzel",
    "hiç",
    "ile",
    "iyi",
    "kadar",
    "kendi",
    "kötü",
    "küçük",
    "lütfen",
    "mümkün",
    "müzik",
    "neden",
    "olan",
    "olarak",
    "oldu",
    "olur",
    "onun",
    "ödeme",
    "önce",
    "önemli",
    "öyle",
    "özel",
    "senin",
    "sizin",
    "sonra",
    "süre",
    "sürüm",
    "tüm",
    "türk",
    "türkiye",
    "türkçe",
    "ve",
    "veya",
    "yeni",
    "yok",
    "yüz",
    "yüzde",
    "çocuk",
    "çok",
    "çünkü",
    "ücretsiz",
    "üç",
    "ülke",
    "ürün",
    "ürünler",
    "üzere",
    "üzerinde",
];

fn upper(text: &str, turkish: bool) -> String {
    if turkish { text.replace('i', "İ").to_uppercase() } else { text.to_uppercase() }
}

fn lower(text: &str, turkish: bool) -> String {
    if turkish { text.replace('I', "ı").replace('İ', "i").to_lowercase() } else { text.to_lowercase() }
}

/// Makes the first letter a capital and leaves the rest alone, also when a quote or
/// bracket comes first.
fn capitalize(word: &str, turkish: bool) -> String {
    let Some((at, first)) = word.char_indices().find(|(_, c)| c.is_alphanumeric()) else {
        return word.to_owned();
    };
    let (before, rest) = word.split_at(at);
    let (first, rest) = rest.split_at(first.len_utf8());
    format!("{before}{}{rest}", upper(first, turkish))
}

/// Short words that stay small inside a title.
const SMALL_WORDS: &[&str] = &[
    "a", "an", "and", "as", "at", "but", "by", "for", "from", "if", "in", "into", "nor", "of", "on", "or",
    "per", "the", "to", "via", "vs", "with",
];
const TURKISH_SMALL_WORDS: &[&str] = &["da", "de", "ile", "ki", "mi", "mu", "mü", "mı", "ve", "veya", "ya"];

fn title_case(text: &str) -> String {
    let case = Case::of(text);
    let small_words = if case.turkish { TURKISH_SMALL_WORDS } else { SMALL_WORDS };
    let mut result = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let end = line.trim_end().len();
        let mut starts = true;
        let mut at = 0;
        for piece in line.split_inclusive(char::is_whitespace) {
            at += piece.len();
            let word = piece.trim_end();
            // English titles end with a capital as well.
            let ends = at >= end && !case.turkish;
            result += &case.each_part(word, |part, first, last| {
                let core = part.trim_matches(|c: char| !c.is_alphanumeric());
                let edge = first && starts || last && ends;
                if !edge && small_words.contains(&core) {
                    part.to_owned()
                } else {
                    capitalize(part, case.turkish)
                }
            });
            result += &piece[word.len()..];
            if word.contains(char::is_alphanumeric) {
                starts = word.ends_with(':') || ends_sentence(word);
            }
        }
    }
    result
}

fn sentence_case(text: &str) -> String {
    let case = Case::of(text);
    let mut result = String::with_capacity(text.len());
    let mut starts = true;
    for piece in text.split_inclusive(char::is_whitespace) {
        let word = piece.trim_end();
        let small = case.each_part(word, |part, _, _| part.to_owned());
        let is_i = !case.turkish && (small == "i" || small.starts_with("i'") || small.starts_with("i’"));
        if (starts || is_i) && !is_fixed(word) && !small.contains(char::is_uppercase) {
            result += &capitalize(&small, case.turkish);
        } else {
            result += &small;
        }
        if word.contains(char::is_alphanumeric) {
            starts = ends_sentence(word);
        }
        starts |= piece.ends_with('\n');
        result += &piece[word.len()..];
    }
    result
}

/// How the letters of a text pair up, and whether its capitals mean anything.
struct Case {
    turkish: bool,
    all_capitals: bool,
}

impl Case {
    fn of(text: &str) -> Case {
        Case { turkish: is_turkish(text), all_capitals: !text.contains(char::is_lowercase) }
    }

    /// Lower-cases a word and rewrites each part between hyphens and slashes with
    /// `write(part, is_first, is_last)`. Names such as `iPhone`, `NASA` and `node.js`
    /// come back as they are.
    fn each_part(&self, word: &str, write: impl Fn(&str, bool, bool) -> String) -> String {
        if is_fixed(word) {
            return word.to_owned();
        }
        let mut result = String::with_capacity(word.len());
        let mut at = 0;
        for piece in word.split_inclusive(['-', '/', '–', '—']) {
            let part = piece.trim_end_matches(['-', '/', '–', '—']);
            let first = at == 0;
            at += piece.len();
            if !self.all_capitals && has_inner_capital(part) {
                result += part;
            } else {
                result += &write(&lower(part, self.turkish), first, at == word.len());
            }
            result += &piece[part.len()..];
        }
        result
    }
}

/// Addresses and dotted names: `https://…`, `me@example.com`, `node.js`.
fn is_fixed(word: &str) -> bool {
    let word = word.trim_end_matches(|c: char| !c.is_alphanumeric());
    word.contains("://") || word.contains('@') || word.contains('.') && !word.contains("..")
}

fn has_inner_capital(word: &str) -> bool {
    word.chars().skip_while(|c| !c.is_alphanumeric()).skip(1).any(char::is_uppercase)
}

const ABBREVIATIONS: &[&str] = &[
    "approx.", "apt.", "av.", "bkz.", "cad.", "co.", "dr.", "etc.", "inc.", "jr.", "ltd.", "mah.", "mr.",
    "mrs.", "ms.", "no.", "örn.", "prof.", "sn.", "sok.", "sr.", "st.", "tel.", "vb.", "vs.",
];

fn ends_sentence(word: &str) -> bool {
    let word = word.trim_end_matches(['"', '\'', ')', ']', '”', '’', '»']);
    if word.ends_with(['!', '?']) {
        return true;
    }
    if !word.ends_with('.') || word.ends_with("..") {
        return false;
    }
    let start = word.trim_start_matches(|c: char| !c.is_alphanumeric());
    // `J.` and `p.m.`
    let is_letter = |part: &str| part.starts_with(char::is_alphabetic) && part.chars().count() == 1;
    let is_initials = start.split_terminator('.').all(is_letter);
    !is_initials && !ABBREVIATIONS.contains(&start.to_lowercase().as_str())
}

/// Turns every line into one name built from its words. Lines without words stay.
fn rename_lines(text: &str, name: impl Fn(&[String], bool) -> String) -> String {
    let turkish = is_turkish(text);
    let lines = text.lines().map(|line| {
        let words = split_words(line);
        if words.is_empty() { Cow::Borrowed(line) } else { Cow::Owned(name(&words, turkish)) }
    });
    lines.collect::<Vec<_>>().join("\n")
}

fn camel_case(words: &[String], turkish: bool) -> String {
    let small = words.iter().map(|word| lower(word, turkish));
    let parts = small.enumerate().map(|(at, word)| if at == 0 { word } else { capitalize(&word, turkish) });
    parts.collect()
}

/// Splits at spaces and punctuation, and where the case shows a new word: `fooBar`,
/// `HTTPServer`, `utf8String`. Digits stay with the letters they touch, and apostrophes
/// disappear.
fn split_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut before = None;
    let mut letters = text.chars().filter(|c| !matches!(c, '\'' | '’')).peekable();
    while let Some(c) = letters.next() {
        let next_is_small = letters.peek().is_some_and(|next| next.is_lowercase());
        let new_word = c.is_uppercase()
            && before.is_some_and(|before: char| {
                before.is_lowercase() || before.is_alphanumeric() && next_is_small
            });
        let part_of_word = c.is_alphanumeric() || search::is_mark(c);
        if (new_word || !part_of_word) && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
        if part_of_word {
            word.push(c);
        }
        before = part_of_word.then_some(c);
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// Runs `change` on the lines. A line break at the very end stays at the end.
fn on_lines<'a>(text: &'a str, change: impl FnOnce(&mut Vec<Cow<'a, str>>)) -> String {
    let mut lines = text.lines().map(Cow::Borrowed).collect();
    change(&mut lines);
    let mut result = lines.join("\n");
    if text.ends_with('\n') && !result.is_empty() {
        result.push('\n');
    }
    result
}

fn collapse_spaces(lines: &mut Vec<Cow<str>>) {
    for line in lines {
        *line = Cow::Owned(line.split_whitespace().collect::<Vec<_>>().join(" "));
    }
}

fn join_lines(text: &str) -> String {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    lines.collect::<Vec<_>>().join(" ")
}

/// Alphabetical, without regard to case. Numbers inside count as numbers, so `item 2`
/// comes before `item 10`. Blank lines go last.
fn sort_lines(lines: &mut [Cow<str>], turkish: bool) {
    lines.sort_by_cached_key(|line| (is_blank(line), sort_key(line, turkish)));
}

/// Pairs of a base letter and its place among the letters that share it: Turkish puts
/// `ç` after `c` and `ı` before `i`, while elsewhere an accent does not matter.
fn sort_key(line: &str, turkish: bool) -> Vec<(char, usize)> {
    let line = lower(line, turkish);
    let mut key = Vec::with_capacity(line.len());
    let mut rest = line.as_str();
    while let Some(c) = rest.chars().next() {
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        let (piece, after) = rest.split_at(digits.max(c.len_utf8()));
        rest = after;
        if digits > 0 {
            // The longer number is the larger one, once leading zeros are gone.
            let number = piece.trim_start_matches('0');
            key.push(('0', number.len()));
            key.extend(number.chars().map(|digit| (digit, 0)));
        } else {
            let later = turkish && matches!(c, 'ç' | 'ğ' | 'i' | 'ö' | 'ş' | 'ü');
            key.extend(search::fold(piece).chars().map(|letter| (letter, usize::from(later))));
        }
    }
    key
}

fn unique_lines(lines: &mut Vec<Cow<str>>) {
    let mut seen = HashSet::new();
    lines.retain(|line| is_blank(line) || seen.insert(line.clone()));
}

fn number_lines(lines: &mut Vec<Cow<str>>) {
    let mut number = 0;
    for line in lines.iter_mut().filter(|line| !is_blank(line)) {
        number += 1;
        *line = Cow::Owned(format!("{number}. {line}"));
    }
}

/// Removes the quotes around the text, or around every line, or the `>` marks an e-mail
/// puts before quoted lines.
fn unquote(text: &str) -> String {
    let lines = || text.lines().filter(|line| !is_blank(line));
    if !is_blank(text) && lines().all(|line| line.starts_with('>')) {
        let unmarked = text.lines().map(|line| {
            let line = line.strip_prefix('>').unwrap_or(line);
            line.strip_prefix(' ').unwrap_or(line)
        });
        return unmarked.collect::<Vec<_>>().join("\n");
    }
    if let Some(inner) = inside_quotes(text) {
        return inner;
    }
    let unquoted: Option<Vec<String>> = text
        .lines()
        .map(|line| if is_blank(line) { Some(String::new()) } else { inside_quotes(line) })
        .collect();
    unquoted.map_or_else(|| text.to_owned(), |lines| lines.join("\n"))
}

/// The text between a pair of quotes that belong together.
fn inside_quotes(text: &str) -> Option<String> {
    const PAIRS: &[(char, char)] =
        &[('"', '"'), ('\'', '\''), ('`', '`'), ('“', '”'), ('„', '“'), ('„', '”'), ('‘', '’'), ('«', '»')];
    PAIRS.iter().find_map(|&(open, close)| {
        let inner = text.trim().strip_prefix(open)?.strip_suffix(close)?;
        let escaped = format!("\\{close}");
        let ends_inside = inner.ends_with('\\') || has_loose_quote(&inner.replace(&escaped, ""), open, close);
        (!ends_inside).then(|| inner.replace(&escaped, &close.to_string()))
    })
}

/// Whether one of the quotes shows up other than as an apostrophe.
fn has_loose_quote(text: &str, open: char, close: char) -> bool {
    text.match_indices([open, close]).any(|(at, quote)| {
        let in_word = text[..at].ends_with(char::is_alphabetic)
            && text[at + quote.len()..].starts_with(char::is_alphabetic);
        !(in_word && matches!(quote, "'" | "’"))
    })
}

fn valid_json(text: &str) -> Result<&str, TransformError> {
    serde_json::from_str::<IgnoredAny>(text).map(|_| text).map_err(|_| TransformError::Json)
}

/// Rewrites only the space between the parts of valid JSON. Parsing and printing it could
/// reorder keys and round large numbers.
fn format_json(text: &str) -> String {
    // Checking does not limit the depth. Without a limit here, 100,000 brackets would become
    // gigabytes of space.
    const MAX_INDENT: usize = 64;
    let new_line = |result: &mut String, depth: usize| {
        result.push('\n');
        result.extend(std::iter::repeat_n("  ", depth.min(MAX_INDENT)));
    };
    let mut result = String::with_capacity(text.len() * 2);
    let mut depth = 0;
    let mut tokens = JsonTokens(text).peekable();
    while let Some(token) = tokens.next() {
        match token {
            "{" | "[" => {
                result += token;
                if let Some(close) = tokens.next_if(|next| matches!(*next, "}" | "]")) {
                    result += close;
                } else {
                    depth += 1;
                    new_line(&mut result, depth);
                }
            }
            "}" | "]" => {
                depth -= 1;
                new_line(&mut result, depth);
                result += token;
            }
            "," => {
                result += token;
                new_line(&mut result, depth);
            }
            ":" => result += ": ",
            _ => result += token,
        }
    }
    result
}

/// Strings, numbers, words and punctuation of valid JSON, without the space in between.
struct JsonTokens<'a>(&'a str);

impl<'a> Iterator for JsonTokens<'a> {
    type Item = &'a str;

    fn next(&mut self) -> Option<&'a str> {
        let text = self.0.trim_start_matches(is_json_space);
        let end = match text.bytes().next()? {
            b'"' => string_end(text),
            b'{' | b'}' | b'[' | b']' | b',' | b':' => 1,
            _ => text.find(|c| is_json_space(c) || matches!(c, ',' | ']' | '}')).unwrap_or(text.len()),
        };
        let (token, rest) = text.split_at(end);
        self.0 = rest;
        Some(token)
    }
}

fn is_json_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

fn string_end(text: &str) -> usize {
    let mut escaped = false;
    for (at, byte) in text.bytes().enumerate().skip(1) {
        match byte {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b'"' => return at + 1,
            _ => {}
        }
    }
    text.len()
}

fn url_encode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

fn url_decode(text: &str) -> Option<String> {
    let mut parts = text.split('%');
    let mut decoded = parts.next()?.as_bytes().to_vec();
    for part in parts {
        decoded.push(escaped_byte(part)?);
        decoded.extend_from_slice(&part.as_bytes()[2..]);
    }
    String::from_utf8(decoded).ok()
}

/// The byte that the two digits behind a `%` stand for.
fn escaped_byte(text: &str) -> Option<u8> {
    let code = text.get(..2).filter(|code| code.bytes().all(|byte| byte.is_ascii_hexdigit()))?;
    u8::from_str_radix(code, 16).ok()
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64_encode(bytes: &[u8]) -> String {
    let mut encoded = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let byte = |at: usize| u32::from(chunk.get(at).copied().unwrap_or(0));
        let bits = byte(0) << 16 | byte(1) << 8 | byte(2);
        for at in 0..4 {
            let digit = BASE64[(bits >> (18 - 6 * at)) as usize & 63];
            encoded.push(if at <= chunk.len() { char::from(digit) } else { '=' });
        }
    }
    encoded
}

/// Takes the standard and the URL alphabet, with or without padding, also broken into
/// lines. `None` when the result would not be text.
fn base64_decode(text: &str) -> Option<String> {
    let digits: String = text.trim().lines().collect();
    let digits = digits.trim_end_matches('=').as_bytes();
    let mut decoded = Vec::with_capacity(digits.len() / 4 * 3 + 3);
    for chunk in digits.chunks(4) {
        if chunk.len() == 1 {
            return None;
        }
        let mut bits = 0;
        for at in 0..4 {
            bits = bits << 6 | chunk.get(at).map_or(Some(0), |digit| base64_value(*digit))?;
        }
        decoded.extend_from_slice(&bits.to_be_bytes()[1..chunk.len()]);
    }
    let text = String::from_utf8(decoded).ok()?;
    let is_text = !text.contains(|c: char| c.is_control() && !matches!(c, '\n' | '\r' | '\t'));
    is_text.then_some(text)
}

/// Whether decoding is worth a try. Short ones are far more often ordinary words.
fn is_like_base64(text: &str) -> bool {
    let text = text.trim();
    let is_part = |byte: u8| base64_value(byte).is_some() || matches!(byte, b'=' | b'\r' | b'\n');
    text.len() >= 8 && text.bytes().take(200).all(is_part)
}

fn base64_value(digit: u8) -> Option<u32> {
    let value = match digit {
        b'A'..=b'Z' => digit - b'A',
        b'a'..=b'z' => digit - b'a' + 26,
        b'0'..=b'9' => digit - b'0' + 52,
        b'+' | b'-' => 62,
        b'/' | b'_' => 63,
        _ => return None,
    };
    Some(u32::from(value))
}

/// Whether there is a tag or an entity to turn into text. `Vec<String>` has neither, so
/// only end tags and the ones that need no end tag count.
fn has_markup(text: &str) -> bool {
    let mut tags = text
        .match_indices('<')
        .map(|(at, _)| &text[at..])
        .filter(|rest| !rest.starts_with("<!"))
        .filter_map(Tag::parse);
    tags.any(|tag| tag.closing || matches!(tag.name.as_str(), "br" | "hr" | "img" | "li" | "p" | "td" | "tr"))
        || text.match_indices('&').any(|(at, _)| entity(&text[at..]).is_some())
}

fn html_to_text(html: &str) -> String {
    let mut text = PlainText::default();
    let mut rest = html;
    let mut has_tags = false;
    while let Some(at) = rest.find('<') {
        text.push(&rest[..at]);
        rest = &rest[at..];
        let Some(tag) = Tag::parse(rest) else {
            text.push("<");
            rest = &rest[1..];
            continue;
        };
        has_tags = true;
        rest = tag.after;
        if !tag.closing && matches!(tag.name.as_str(), "script" | "style" | "template" | "title") {
            rest = skip_element(&tag.name, rest).unwrap_or_default();
        } else {
            text.tag(&tag);
        }
        if tag.name == "pre" {
            // A page does not show this line break.
            rest = rest.strip_prefix('\n').unwrap_or(rest);
        }
    }
    text.push(rest);
    if has_tags {
        text.result.trim_start_matches('\n').trim_end_matches(['\n', ' ']).to_owned()
    } else {
        // It was no HTML, so its line breaks mean something.
        decode_entities(html).into_owned()
    }
}

/// What follows the end tag of the element that was just opened.
fn skip_element<'a>(name: &str, text: &'a str) -> Option<&'a str> {
    let mut end_tags = text.match_indices("</").filter_map(|(at, _)| Tag::parse(&text[at..]));
    end_tags.find(|tag| tag.name == name).map(|tag| tag.after)
}

struct Tag<'a> {
    /// Lower case. Empty for comments and declarations.
    name: String,
    closing: bool,
    after: &'a str,
}

impl<'a> Tag<'a> {
    /// Reads the tag, comment or declaration at the start of `text`.
    fn parse(text: &'a str) -> Option<Tag<'a>> {
        if let Some(comment) = text.strip_prefix("<!--") {
            let after = comment.split_once("-->").map_or("", |(_, after)| after);
            return Some(Tag { name: String::new(), closing: false, after });
        }
        let inner = text.strip_prefix('<')?;
        let closing = inner.starts_with('/');
        let inner = inner.strip_prefix('/').unwrap_or(inner);
        let length = inner
            .find(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '-' | ':'))
            .unwrap_or(inner.len());
        let name = inner[..length].to_ascii_lowercase();
        let rest = &inner[length..];
        // `<me@example.com>` and `<https://example.com>` are no tags.
        let is_tag = name.starts_with(|c: char| c.is_ascii_alphabetic())
            && (rest.starts_with(|c: char| c == '>' || c.is_whitespace()) || rest.starts_with("/>"));
        if !is_tag && !inner.starts_with(['!', '?']) {
            return None;
        }
        // An attribute value may hold a `>`. A `<` that is in none starts another tag, so this
        // was not one. Looking further would take ages in a text full of loose `<`.
        let mut quote = None;
        let end = rest.char_indices().find(|(_, c)| {
            match quote {
                Some(open) if *c == open => quote = None,
                None if matches!(c, '"' | '\'') => quote = Some(*c),
                None => return matches!(c, '<' | '>'),
                Some(_) => {}
            }
            false
        });
        let (end, _) = end.filter(|(_, c)| *c == '>')?;
        Some(Tag { name, closing, after: &rest[end + 1..] })
    }
}

/// Collects text the way a page shows it: runs of space become one, blocks get their own
/// line, cells are parted by tabs.
#[derive(Default)]
struct PlainText {
    result: String,
    space: bool,
    preformatted: bool,
    cells: usize,
    in_cell: bool,
}

impl PlainText {
    fn push(&mut self, html: &str) {
        for c in decode_entities(html).chars() {
            if matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}') && !self.preformatted {
                self.space = true;
                continue;
            }
            if self.space && !self.at_start() {
                self.result.push(' ');
            }
            self.space = false;
            self.result.push(if c == '\u{a0}' { ' ' } else { c });
        }
    }

    fn at_start(&self) -> bool {
        self.result.is_empty() || self.result.ends_with(['\n', '\t'])
    }

    fn tag(&mut self, tag: &Tag) {
        match tag.name.as_str() {
            "br" if !self.in_cell => {
                self.result.push('\n');
                self.space = false;
            }
            "tr" | "table" => {
                self.in_cell = false;
                self.new_line();
                self.cells = 0;
            }
            "td" | "th" => {
                if !tag.closing {
                    if self.cells > 0 {
                        self.result.push('\t');
                    }
                    self.cells += 1;
                }
                self.in_cell = !tag.closing;
                self.space = false;
            }
            "pre" => {
                self.new_line();
                self.preformatted = !tag.closing;
            }
            "address" | "article" | "aside" | "blockquote" | "br" | "dd" | "div" | "dl" | "dt"
            | "fieldset" | "figcaption" | "figure" | "footer" | "form" | "h1" | "h2" | "h3" | "h4" | "h5"
            | "h6" | "header" | "hr" | "li" | "main" | "nav" | "ol" | "option" | "p" | "section" | "ul" => {
                self.new_line()
            }
            _ => {}
        }
    }

    fn new_line(&mut self) {
        if self.in_cell {
            self.space = true;
            return;
        }
        if !self.result.is_empty() && !self.result.ends_with('\n') {
            self.result.push('\n');
        }
        self.space = false;
    }
}

fn decode_entities(html: &str) -> Cow<'_, str> {
    if !html.contains('&') {
        return Cow::Borrowed(html);
    }
    let mut decoded = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(at) = rest.find('&') {
        decoded += &rest[..at];
        rest = &rest[at..];
        let (c, length) = entity(rest).unwrap_or(('&', 1));
        decoded.push(c);
        rest = &rest[length..];
    }
    Cow::Owned(decoded + rest)
}

/// The character an entity such as `&amp;` or `&#8217;` stands for, and its length.
fn entity(text: &str) -> Option<(char, usize)> {
    let name = &text[1..text.bytes().take(12).position(|byte| byte == b';')?];
    let c = if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => number.parse(),
        };
        numbered_char(code.ok()?)
    } else {
        named_char(name)?
    };
    Some((c, name.len() + 2))
}

fn numbered_char(code: u32) -> char {
    // Pages that count in Windows-1252 write quotes and dashes with these numbers.
    const WINDOWS: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
        '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    match code {
        0x80..=0x9f => WINDOWS[code as usize - 0x80],
        0 => char::REPLACEMENT_CHARACTER,
        _ => char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER),
    }
}

fn named_char(name: &str) -> Option<char> {
    /// The names of U+00A0 to U+00FF, in order.
    const LATIN: &str = "nbsp iexcl cent pound curren yen brvbar sect uml copy ordf laquo not shy reg macr \
        deg plusmn sup2 sup3 acute micro para middot cedil sup1 ordm raquo frac14 frac12 frac34 iquest \
        Agrave Aacute Acirc Atilde Auml Aring AElig Ccedil Egrave Eacute Ecirc Euml Igrave Iacute Icirc Iuml \
        ETH Ntilde Ograve Oacute Ocirc Otilde Ouml times Oslash Ugrave Uacute Ucirc Uuml Yacute THORN szlig \
        agrave aacute acirc atilde auml aring aelig ccedil egrave eacute ecirc euml igrave iacute icirc iuml \
        eth ntilde ograve oacute ocirc otilde ouml divide oslash ugrave uacute ucirc uuml yacute thorn yuml";
    const OTHERS: &[(&str, char)] = &[
        ("amp", '&'),
        ("lt", '<'),
        ("gt", '>'),
        ("quot", '"'),
        ("apos", '\''),
        ("ndash", '–'),
        ("mdash", '—'),
        ("lsquo", '‘'),
        ("rsquo", '’'),
        ("sbquo", '‚'),
        ("ldquo", '“'),
        ("rdquo", '”'),
        ("bdquo", '„'),
        ("lsaquo", '‹'),
        ("rsaquo", '›'),
        ("hellip", '…'),
        ("bull", '•'),
        ("euro", '€'),
        ("trade", '™'),
        ("larr", '←'),
        ("uarr", '↑'),
        ("rarr", '→'),
        ("darr", '↓'),
        ("harr", '↔'),
        ("minus", '−'),
        ("ne", '≠'),
        ("le", '≤'),
        ("ge", '≥'),
        ("asymp", '≈'),
        ("infin", '∞'),
        ("ensp", '\u{2002}'),
        ("emsp", '\u{2003}'),
        ("thinsp", '\u{2009}'),
        ("zwnj", '\u{200c}'),
        ("zwj", '\u{200d}'),
        ("OElig", 'Œ'),
        ("oelig", 'œ'),
        ("Scaron", 'Š'),
        ("scaron", 'š'),
        ("Gbreve", 'Ğ'),
        ("gbreve", 'ğ'),
        ("Idot", 'İ'),
        ("inodot", 'ı'),
        ("imath", 'ı'),
        ("Scedil", 'Ş'),
        ("scedil", 'ş'),
    ];
    let other = OTHERS.iter().find(|(other, _)| *other == name).map(|(_, c)| *c);
    let latin =
        || LATIN.split_ascii_whitespace().zip('\u{a0}'..).find(|(latin, _)| *latin == name).map(|(_, c)| c);
    other.or_else(latin)
}

/// Query parameters that only tell where a click came from. A `*` at the end stands for
/// any ending.
const TRACKERS: &[&str] = &[
    "utm_*",
    "mtm_*",
    "hsa_*",
    "vero_*",
    "oly_*",
    "adjust_*",
    "__hs*",
    "_hs*",
    "mc_cid",
    "mc_eid",
    "mc_tc",
    "pk_campaign",
    "pk_content",
    "pk_keyword",
    "pk_kwd",
    "pk_medium",
    "pk_source",
    "gclid",
    "gclsrc",
    "gbraid",
    "wbraid",
    "dclid",
    "gad_source",
    "gad_campaignid",
    "srsltid",
    "_ga",
    "_gl",
    "fbclid",
    "fb_action_ids",
    "fb_action_types",
    "fb_ref",
    "fb_source",
    "mibextid",
    "igsh",
    "igshid",
    "twclid",
    "ttclid",
    "msclkid",
    "yclid",
    "ysclid",
    "_openstat",
    "li_fat_id",
    "epik",
    "ef_id",
    "s_cid",
    "s_kwcid",
    "mkt_tok",
    "ref_src",
    "ref_url",
    "rb_clickid",
    "wickedid",
    "_branch_match_id",
    "_branch_referrer",
    "guccounter",
    "guce_referrer",
    "guce_referrer_sig",
    "_trkparms",
    "_trksid",
    "spm",
    "wt_mc",
    "wt.mc_id",
];

/// Parameters that track only on one site and may matter elsewhere. The first word is the
/// site; a site without a dot is a name with any ending, such as `amazon.de`.
const SITE_TRACKERS: &[(&str, &[&str])] = &[
    ("youtube.com", &["si", "feature", "pp", "ab_channel", "embeds_referring_*", "source_ve_path"]),
    ("youtu.be", &["si", "feature", "pp"]),
    ("spotify.com", &["si", "nd", "dlsi"]),
    ("x.com", &["s", "t", "cxt"]),
    ("twitter.com", &["s", "t", "cxt"]),
    (
        "facebook.com",
        &["__cft__*", "__tn__", "rdid", "share_url", "sfnsn", "extid", "fref", "hc_ref", "paipv", "eav"],
    ),
    (
        "linkedin.com",
        &["trk", "trkemail", "trackingid", "lipi", "lici", "refid", "midtoken", "midsig", "rcm"],
    ),
    ("reddit.com", &["share_id", "rdt", "correlation_id", "ref_campaign", "ref_source"]),
    (
        "tiktok.com",
        &[
            "_r",
            "_t",
            "_d",
            "is_from_webapp",
            "sender_device",
            "sender_web_id",
            "web_id",
            "tt_from",
            "u_code",
        ],
    ),
    (
        "google",
        &[
            "ved", "ei", "sei", "sxsrf", "sca_esv", "sca_upv", "gs_lcp", "gs_lcrp", "gs_lp", "gs_ssp",
            "sclient", "oq", "aqs", "uact", "iflsig", "biw", "bih", "dpr", "usg", "usp", "sourceid", "rlz",
        ],
    ),
    (
        "amazon",
        &[
            "ref_",
            "pd_rd_*",
            "pf_rd_*",
            "qid",
            "sr",
            "crid",
            "sprefix",
            "dib",
            "dib_tag",
            "cv_ct_cx",
            "content-id",
        ],
    ),
    ("aliexpress", &["scm", "algo_*", "btsid", "ws_ab_test", "pdp_npi", "aff_*", "terminal_id"]),
];

/// Takes the trackers out of every link and leaves every other byte alone. `None` when
/// there is no link.
fn strip_tracking(text: &str) -> Option<String> {
    let mut result = String::with_capacity(text.len());
    let mut has_link = false;
    for piece in text.split_inclusive(|c: char| c.is_whitespace() || matches!(c, '"' | '<' | '>' | '`' | '|'))
    {
        let mut rest = piece;
        while let Some(link) = find_link(rest) {
            has_link = true;
            result += &rest[..link.start];
            strip_link(&rest[link.clone()], &mut result);
            rest = &rest[link.end..];
        }
        result += rest;
    }
    has_link.then_some(result)
}

/// Where the first link in a word is, without the brackets and punctuation around it.
fn find_link(word: &str) -> Option<Range<usize>> {
    let start = find_scheme(word).unwrap_or_else(|| {
        word.len() - word.trim_start_matches(['(', '[', '{', '\'', '“', '‘', '«', ',', ';']).len()
    });
    let link = without_loose_end(first_link(&word[start..]));
    classify::is_link(link).then_some(start..start + link.len())
}

/// Where `https://` or `http://` starts.
fn find_scheme(text: &str) -> Option<usize> {
    text.match_indices("://").find_map(|(end, _)| {
        ["https", "http"].iter().find_map(|scheme| {
            let start = end.checked_sub(scheme.len())?;
            text.get(start..end)?.eq_ignore_ascii_case(scheme).then_some(start)
        })
    })
}

/// Cuts `https://one.example,https://two.example` after the first link.
fn first_link(links: &str) -> &str {
    let mut from = 1;
    while let Some(at) = links.get(from..).and_then(find_scheme) {
        let before = &links[..from + at];
        if before.ends_with([',', ';']) {
            return &before[..before.len() - 1];
        }
        from += at + 1;
    }
    links
}

/// Drops the punctuation that follows a link in a sentence, and brackets that were opened
/// in front of it.
fn without_loose_end(link: &str) -> &str {
    const BRACKETS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('{', '}')];
    let mut unopened =
        BRACKETS.map(|(open, close)| link.matches(close).count().saturating_sub(link.matches(open).count()));
    let is_loose = |last: char| match BRACKETS.iter().position(|(_, close)| *close == last) {
        Some(at) if unopened[at] > 0 => {
            unopened[at] -= 1;
            true
        }
        Some(_) => false,
        None => last.is_whitespace() || ".,;:!?'\"<>`|”’»".contains(last),
    };
    link.trim_end_matches(is_loose)
}

/// One link without its trackers.
pub(crate) fn without_trackers(link: &str) -> String {
    let mut result = String::with_capacity(link.len());
    strip_link(link, &mut result);
    result
}

fn strip_link(link: &str, result: &mut String) {
    let (address, fragment) = link.split_at(link.find('#').unwrap_or(link.len()));
    let Some((page, query)) = address.split_once('?') else {
        *result += link;
        return;
    };
    let host = classify::link_host(link).unwrap_or_default().to_ascii_lowercase();
    let site = SITE_TRACKERS.iter().filter(|(site, _)| is_on_site(&host, site)).flat_map(|(_, names)| *names);
    let trackers: Vec<&str> = TRACKERS.iter().chain(site).copied().collect();
    let kept: Vec<&str> = query.split('&').filter(|parameter| !is_tracker(parameter, &trackers)).collect();
    if kept.len() == query.split('&').count() {
        *result += link;
        return;
    }
    *result += page;
    for (at, parameter) in kept.iter().enumerate() {
        result.push(if at == 0 { '?' } else { '&' });
        *result += if at == 0 { without_amp(parameter) } else { parameter };
    }
    *result += fragment;
}

fn is_tracker(parameter: &str, trackers: &[&str]) -> bool {
    let name = without_amp(parameter).split('=').next().unwrap_or_default().to_ascii_lowercase();
    trackers.iter().any(|tracker| match tracker.strip_suffix('*') {
        Some(start) => name.starts_with(start),
        None => name == *tracker,
    })
}

/// Links copied out of HTML source join their parameters with `&amp;`.
fn without_amp(parameter: &str) -> &str {
    parameter.strip_prefix("amp;").unwrap_or(parameter)
}

fn is_on_site(host: &str, site: &str) -> bool {
    if site.contains('.') {
        return host.strip_suffix(site).is_some_and(|before| before.is_empty() || before.ends_with('.'));
    }
    host.split('.').rev().skip(1).take(2).any(|label| label == site)
}
