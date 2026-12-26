//! Addresses, links, colours, paths, and the numbers that name something.

use super::{
    digits, ends,
    labels::{Label, Labels, is_code_word},
    run, spaces, window, word,
};
use crate::{
    Kind,
    classify::{classify, is_email, is_link, parse_color},
};

/// An address without what stands around it: not `mailto:`, no brackets.
pub(super) fn email(text: &str) -> Option<usize> {
    const LONGEST_NAME: usize = 64;
    let is_name = |c: char| c.is_alphanumeric() || matches!(c, '.' | '_' | '%' | '+' | '-');
    let name = run(window(text, LONGEST_NAME + 1), is_name);
    let host = text[name..].strip_prefix('@')?;
    let host = &host[..run(host, |c| c.is_alphanumeric() || matches!(c, '.' | '-'))];
    let end = name + 1 + host.trim_end_matches(['.', '-']).len();
    // `git@example.com:name/project` is where a program finds its code.
    let is_remote = text[end..].strip_prefix(':').is_some_and(|rest| rest.starts_with(char::is_alphanumeric));
    (is_email(&text[..end]) && !is_remote).then_some(end)
}

/// A link up to the end of the word, without the signs that belong to the sentence.
pub(super) fn link(text: &str) -> Option<usize> {
    const LONGEST: usize = 2048;
    let scheme = run(window(text, 32), |c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    let has_scheme = text[scheme..].starts_with("://");
    let near = window(text, if has_scheme { LONGEST } else { 256 });
    let length = run(near, |c| {
        let ends_all = c.is_whitespace() || matches!(c, '"' | '<' | '>' | '“' | '”' | '«' | '»' | '`' | '|');
        !ends_all && (has_scheme || !matches!(c, ',' | ';' | '(' | ')' | '[' | ']' | '{' | '}'))
    });
    let is_cut = length == near.len() && near.len() < text.len();
    let word = without_signs(without_ending(&near[..length]));
    (!is_cut && word.contains('.') && is_link(word)).then_some(word.len())
}

/// Leaves out the Turkish ending in `example.com'dan`.
fn without_ending(word: &str) -> &str {
    match word.rfind(['\'', '’']) {
        Some(at) if word.len() - at < 8 && word[at..].chars().skip(1).all(char::is_lowercase) => &word[..at],
        _ => word,
    }
}

/// Leaves out the end of the sentence, and everything from a bracket or a quote on that was
/// opened before the link: `[docs](https://example.com)`, `href='https://example.com'/>`.
fn without_signs(word: &str) -> &str {
    const BRACKETS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('{', '}')];
    let mut open = [0; 3];
    let mut end = word.len();
    for (at, c) in word.char_indices() {
        if let Some(kind) = BRACKETS.iter().position(|(opening, _)| *opening == c) {
            open[kind] += 1;
        } else if let Some(kind) = BRACKETS.iter().position(|(_, closing)| *closing == c) {
            open[kind] -= 1;
        }
        let is_quote = c == '\'' && !word[at + 1..].starts_with(char::is_alphanumeric);
        if is_quote || open.contains(&-1) {
            end = at;
            break;
        }
    }
    word[..end].trim_end_matches(['.', ',', ';', ':', '!', '?', '\'', '’', '*', '_', '…'])
}

// Colours

/// `#1A73E8`. `#add` and `#facade` are tags.
pub(super) fn hex_color(text: &str) -> Option<usize> {
    let length = 1 + run(&text[1..], |c| c.is_ascii_hexdigit());
    let hex = &text[1..length];
    let is_plain =
        hex.bytes().any(|byte| byte.is_ascii_digit()) || hex.bytes().all(|byte| byte == hex.as_bytes()[0]);
    let is_color = is_plain && matches!(length, 4 | 7 | 9) && classify(&text[..length]).kind == Kind::Color;
    (is_color && ends(&text[length..])).then_some(length)
}

/// `rgb(26, 115, 232)`, `hsl(214 82% 51%)`.
pub(super) fn color_function(text: &str) -> Option<usize> {
    let name = run(window(text, 8), |c| c.is_ascii_alphabetic());
    if !text[name..].starts_with('(') {
        return None;
    }
    let end = name + window(&text[name..], 60).find(')')? + 1;
    parse_color(&text[..end]).map(|_| end)
}

// Paths

/// The folders at the top of a Mac or a Linux system. Anything else after a slash is
/// rather a part of an address, or "and/or".
const TOP_FOLDERS: &[&str] = &[
    "Applications",
    "Library",
    "Users",
    "Volumes",
    "bin",
    "dev",
    "etc",
    "home",
    "lib",
    "media",
    "mnt",
    "opt",
    "private",
    "proc",
    "root",
    "sbin",
    "srv",
    "tmp",
    "usr",
    "var",
];

/// `C:\Users\Ada\a.txt`, `\\server\share`, `~/notes.md`, `/etc/hosts`.
pub(super) fn path(text: &str) -> Option<usize> {
    let drive =
        text.as_bytes().get(..3).is_some_and(|start| start[0].is_ascii_alphabetic() && &start[1..] == b":\\");
    let length = if drive || text.starts_with("\\\\") { windows_path(text) } else { unix_path(text)? };
    let path = without_signs(&text[..length]);
    (path.len() > 3 && path.trim_end_matches(['/', '\\']).len() > 2).then_some(path.len())
}

/// Names may have spaces. A space goes on with the path if another folder follows it, or
/// the ending of a file.
fn windows_path(text: &str) -> usize {
    const ENDINGS: &[&str] = &[
        "csv", "doc", "docx", "exe", "gif", "jpeg", "jpg", "json", "log", "md", "mp3", "mp4", "pdf", "png",
        "ppt", "pptx", "svg", "txt", "xls", "xlsx", "zip",
    ];
    let line = &text[..run(text, |c| !c.is_control() && !matches!(c, '"' | '<' | '>' | '|' | '*' | '?'))];
    let mut end = 0;
    for part in line.split_inclusive(' ') {
        let name = part.trim_end_matches([' ', '.', ',', ')']);
        let has_folder = name.contains('\\') && !name.contains(":\\");
        let ends_file = name.rsplit_once('.').is_some_and(|(_, ending)| ENDINGS.contains(&ending));
        let is_file = line[..end].rsplit('\\').next().is_some_and(|name| name.contains('.'));
        if end > 0 && !has_folder && (is_file || !ends_file) {
            break;
        }
        end += part.len();
    }
    line[..end].trim_end().len()
}

fn unix_path(text: &str) -> Option<usize> {
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '+' | '~' | '@' | '%');
    let length = run(text, is_part);
    let mut parts = text[..length].split('/');
    let known = match parts.next()? {
        "~" => true,
        "" => TOP_FOLDERS.contains(&parts.next()?),
        _ => false,
    };
    (known && parts.next().is_some_and(|name| !name.is_empty())).then_some(length)
}

// Codes

/// What to type in, next to the word that names it: `Your code is 482913`,
/// `482913 is your code`.
pub(super) fn code(text: &str, labels: &Labels) -> Option<usize> {
    let length = code_like(text)?;
    let has_letter = !text.starts_with("G-") && text[..length].contains(char::is_alphabetic);
    (labels.lead_to(Label::Code) || is_named_after(&text[length..], has_letter)).then_some(length)
}

/// `482913`, `123 456`, `G-482913`, `SUMMER20`.
fn code_like(text: &str) -> Option<usize> {
    let count = digits(text);
    if (3..=4).contains(&count) && text[count..].starts_with([' ', '-']) {
        let end = count + 1 + count;
        if digits(&text[count + 1..]) == count && ends(&text[end..]) {
            return Some(end);
        }
    }
    if (4..=8).contains(&count) && ends(&text[count..]) {
        return Some(count);
    }
    let token = &text[..run(text, |c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-')];
    let token = token.trim_end_matches('-');
    let has_digit = token.bytes().any(|byte| byte.is_ascii_digit());
    let has_letter = token.bytes().any(|byte| byte.is_ascii_uppercase());
    (has_digit && has_letter && (4..=16).contains(&token.len()) && ends(&text[token.len()..]))
        .then_some(token.len())
}

/// ` is your Example code`. What `has_letter` can be the name of anything, so it has to be
/// somebody's code.
fn is_named_after(rest: &str, has_letter: bool) -> bool {
    let line = window(rest, 90).split(['\n', '.', '!', ';']).next().unwrap_or_default();
    let words = line.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).take(7);
    let words: Vec<String> = words.map(|text| word(text).0).collect();
    let Some((first, others)) = words.split_first() else {
        return false;
    };
    // `UTF-8 code units` and `Rust 2018 code` name no code. In Turkish the word right after the
    // number can, and its ending tells.
    if ["kod", "sifre", "parola"].iter().any(|name| first.starts_with(name)) {
        return is_code_word(first);
    }
    let leads = matches!(
        first.as_str(),
        "is" | "ist"
            | "es"
            | "est"
            | "as"
            | "als"
            | "dogrulama"
            | "onay"
            | "giris"
            | "guvenlik"
            | "aktivasyon"
            | "tek"
    );
    let is_yours = |word: &String| {
        matches!(word.as_str(), "your" | "ihr" | "dein" | "votre" | "ton" | "su" | "tu")
            || word.ends_with("niz")
            || word.ends_with("nuz")
    };
    leads && others.iter().any(|word| is_code_word(word)) && (!has_letter || others.iter().any(is_yours))
}

// References

/// `#4821`, `#CY-118`.
pub(super) fn ticket(text: &str, labels: &Labels) -> Option<usize> {
    let rest = &text[1..];
    if let Some(length) = capitals_and_number(rest) {
        return Some(1 + length);
    }
    let count = digits(rest);
    let named = labels.name(super::PieceKind::Reference);
    let is_ticket = (3..=10).contains(&count) && ends(&rest[count..]);
    // Six digits are a colour, and so are three equal ones.
    (is_ticket && (named || classify(&text[..=count]).kind != Kind::Color)).then_some(1 + count)
}

/// The number of an order, an invoice or a ticket, by its form or by the words around it.
pub(super) fn reference(text: &str, labels: &Labels) -> Option<usize> {
    named_reference(text, labels)
        .or_else(|| capitals_and_number(text))
        .or_else(|| year_and_number(text))
        .or_else(|| numbered(text))
}

/// `Order no: 48213`, `Invoice 2026-118`, `Booking code K7X9QP`.
fn named_reference(text: &str, labels: &Labels) -> Option<usize> {
    let announced = labels.announce_number();
    let least = match labels.last() {
        Some(Label::Reference) if labels.lead_to(Label::Reference) => {
            if announced {
                3
            } else {
                4
            }
        }
        Some(Label::Number) if labels.lead_to(Label::Number) && announced => 5,
        _ => return None,
    };
    let is_part =
        |c: char| c.is_ascii_digit() || c.is_ascii_uppercase() || matches!(c, '-' | '/' | '.' | '_');
    let token = text[..run(text, is_part)].trim_end_matches(['-', '/', '.', '_']);
    let count = token.bytes().filter(u8::is_ascii_digit).count();
    let has_letter = token.bytes().any(|byte| byte.is_ascii_uppercase());
    let is_code = announced && has_letter && token.len() > 4 && count > 0;
    let is_number = count >= least
        && token.len() <= 32
        && (announced || !is_year(token) && !counts(&text[token.len()..]));
    ((is_number || is_code) && ends(&text[token.len()..])).then_some(token.len())
}

fn is_year(token: &str) -> bool {
    token.len() == 4 && (token.starts_with("19") || token.starts_with("20"))
}

/// Whether the word after a number says that something was counted: `order 5000 units`.
fn counts(rest: &str) -> bool {
    let (folded, _) = word(&rest[spaces(rest)..]);
    matches!(
        folded.as_str(),
        "adet" | "tane" | "units" | "pieces" | "pcs" | "items" | "kg" | "stuck" | "kisi" | "people"
    )
}

/// Names of standards and other things that are no reference: `UTF-16`, `COVID-19`.
const STANDARDS: &[&str] = &[
    "AES", "ANSI", "AVX", "BLAKE", "COVID", "CP", "CRC", "DDR", "DIN", "ECMA", "EN", "FIPS", "FY", "GB",
    "GPT", "GTX", "HDMI", "HMAC", "HTTP", "IEC", "IEEE", "IP", "ISO", "KOI", "MD", "MP", "NIST", "PM", "RFC",
    "RS", "RSA", "RTX", "SARS", "SHA", "SSE", "SSL", "TLS", "TS", "USB", "UTF", "WIN", "WPA",
];

/// `CY-118`, `INV-2026-0042`.
fn capitals_and_number(text: &str) -> Option<usize> {
    let name = run(text, |c| c.is_ascii_uppercase());
    if !(2..=6).contains(&name) || STANDARDS.contains(&&text[..name]) {
        return None;
    }
    let number = text[name..].strip_prefix('-')?;
    let number =
        number[..run(number, |c| c.is_ascii_digit() || matches!(c, '-' | '/'))].trim_end_matches(['-', '/']);
    let end = name + 1 + number.len();
    let count = number.bytes().filter(u8::is_ascii_digit).count();
    let is_number = number.split(['-', '/']).all(|part| !part.is_empty()) && !is_year(number);
    (is_number && (2..=14).contains(&count) && ends(&text[end..])).then_some(end)
}

/// `2026-118` and `2026/0042`, but not `2026-2027`.
fn year_and_number(text: &str) -> Option<usize> {
    let year = digits(text);
    let number = text[year..].strip_prefix(['-', '/'])?;
    let count = digits(number);
    let end = year + 1 + count;
    let is_reference = is_year(&text[..year]) && (3..=8).contains(&count) && !is_year(&number[..count]);
    (is_reference && ends(&text[end..])).then_some(end)
}

/// A number that is followed by a word for "numbered", as Turkish says it of orders.
fn numbered(text: &str) -> Option<usize> {
    let count = digits(text);
    let (next, _) = word(&text[count + spaces(&text[count..])..]);
    (count >= 3 && matches!(next.as_str(), "numarali" | "nolu")).then_some(count)
}
