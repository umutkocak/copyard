//! Phone numbers, bank accounts and amounts of money.

use super::{
    digits, ends,
    labels::{Label, Labels},
    spaces, word,
};
use crate::{Kind, classify::classify};

// Phone numbers

/// What a clip on its own is a phone number for, and in a message also `05321234567` and any
/// number of that length that is called one.
pub(super) fn phone(text: &str, labels: &Labels) -> Option<usize> {
    let written = &text[..phone_like(text)];
    let count = written.bytes().filter(u8::is_ascii_digit).count();
    let named = labels.last() == Some(Label::Phone);
    if !(9..=15).contains(&count) && !(named && count == 7) || !ends_phone(&text[written.len()..]) {
        return None;
    }
    let bare = written.len() == count;
    let is_mobile = bare && count == 11 && written.starts_with("05") && !labels.lead_to(Label::Reference);
    let is_phone = is_mobile
        || named && (bare && count > 9 || !bare && count != 9)
        || !bare && classify(written).kind == Kind::Phone;
    is_phone.then_some(written.len())
}

/// The digits at the start with the signs that people put between them.
fn phone_like(text: &str) -> usize {
    let (mut end, mut at) = (0, 0);
    let mut last = ' ';
    for c in text.chars().take(32) {
        let fits = match c {
            '0'..='9' => true,
            '+' => at == 0,
            // Two signs in a row only around brackets: `0 (212) 555`.
            ' ' | '\u{a0}' | '-' | '\u{2011}' | '.' | '/' | '(' | ')' => {
                last.is_ascii_digit()
                    || matches!((last, c), (' ', '(') | (')', ' ' | '-'))
                    || at == 0
                    || last == '+'
            }
            _ => false,
        };
        if !fits {
            break;
        }
        at += c.len_utf8();
        last = c;
        if c.is_ascii_digit() {
            end = at;
        }
    }
    end
}

/// More digits after it make it a row of a table.
fn ends_phone(rest: &str) -> bool {
    let next = rest.trim_start_matches([' ', '\u{a0}']);
    ends(rest.trim_start_matches(',')) && !next.starts_with(|c: char| c.is_ascii_digit())
}

// Bank accounts

/// How long an IBAN is in each country.
const IBAN_LENGTHS: &[(&str, usize)] = &[
    ("AE", 23),
    ("AL", 28),
    ("AT", 20),
    ("AZ", 28),
    ("BA", 20),
    ("BE", 16),
    ("BG", 22),
    ("BH", 22),
    ("BY", 28),
    ("CH", 21),
    ("CY", 28),
    ("CZ", 24),
    ("DE", 22),
    ("DK", 18),
    ("EE", 20),
    ("EG", 29),
    ("ES", 24),
    ("FI", 18),
    ("FR", 27),
    ("GB", 22),
    ("GE", 22),
    ("GR", 27),
    ("HR", 21),
    ("HU", 28),
    ("IE", 22),
    ("IL", 23),
    ("IQ", 23),
    ("IT", 27),
    ("JO", 30),
    ("KW", 30),
    ("KZ", 20),
    ("LB", 28),
    ("LI", 21),
    ("LT", 20),
    ("LU", 20),
    ("LV", 21),
    ("MC", 27),
    ("MD", 24),
    ("ME", 22),
    ("MK", 19),
    ("MT", 31),
    ("NL", 18),
    ("NO", 15),
    ("PL", 28),
    ("PT", 25),
    ("QA", 29),
    ("RO", 24),
    ("RS", 22),
    ("SA", 24),
    ("SE", 24),
    ("SI", 19),
    ("SK", 24),
    ("SM", 27),
    ("TR", 26),
    ("UA", 29),
    ("XK", 20),
];

/// An account number with the right length and the right check digits, with or without
/// spaces.
pub(super) fn iban(text: &str) -> Option<usize> {
    let country = text.get(..2)?.to_ascii_uppercase();
    let (_, length) = IBAN_LENGTHS.iter().find(|(name, _)| *name == country)?;
    let mut account = Vec::with_capacity(*length);
    let mut after_space = false;
    for (at, c) in text.char_indices() {
        match c {
            _ if c.is_ascii_alphanumeric() => account.push(c.to_ascii_uppercase() as u8),
            ' ' | '\u{a0}' if !after_space => {}
            _ => return None,
        }
        after_space = !c.is_ascii_alphanumeric();
        if account.len() == *length {
            let end = at + 1;
            return (has_check_digits(&account) && ends(&text[end..])).then_some(end);
        }
    }
    None
}

/// The rule from ISO 13616: with the first four signs moved to the end and letters read as
/// 10 to 35, the number leaves 1 when divided by 97.
fn has_check_digits(account: &[u8]) -> bool {
    let (start, rest) = account.split_at(4);
    let left = rest.iter().chain(start).fold(0u32, |left, sign| match sign {
        b'0'..=b'9' => (left * 10 + u32::from(sign - b'0')) % 97,
        _ => (left * 100 + u32::from(sign - b'A') + 10) % 97,
    });
    start[2..].iter().all(u8::is_ascii_digit) && left == 1
}

// Amounts

pub(super) fn is_currency_sign(c: char) -> bool {
    matches!(c, '$' | '€' | '£' | '₺' | '¥' | '₹' | '₽' | '₩' | '₪' | '₴' | '₫')
}

/// Codes that are written in capitals only, because many are also words.
const CURRENCIES: &[&str] = &[
    "TRY", "CHF", "JPY", "CAD", "AUD", "NZD", "SEK", "NOK", "DKK", "PLN", "CZK", "HUF", "RON", "BGN", "RUB",
    "UAH", "AZN", "INR", "CNY", "KRW", "AED", "SAR", "QAR", "ILS", "EGP", "BRL", "MXN", "ZAR", "SGD", "HKD",
];

/// The sign, the code or the name of a currency at the start.
fn currency(text: &str) -> Option<usize> {
    let first = text.chars().next()?;
    if is_currency_sign(first) {
        return Some(first.len_utf8());
    }
    let (folded, length) = word(text);
    let known = matches!(
        folded.as_str(),
        "tl" | "usd"
            | "eur"
            | "gbp"
            | "lira"
            | "dolar"
            | "dollar"
            | "dollars"
            | "euro"
            | "euros"
            | "avro"
            | "sterlin"
    );
    (known || CURRENCIES.contains(&&text[..length])).then_some(length)
}

/// `₺950`, `$1.2M`, `1.250,00 TL`, `EUR 45`, `1.5 million USD`. Nobody needs a button for a
/// single digit, and `$1` is rather a place in a script.
pub(super) fn amount(text: &str) -> Option<usize> {
    let before = currency(text);
    let start = before.map_or(0, |length| length + spaces(&text[length..]));
    let length = number(&text[start..])?;
    // `CAD41` and `AED8` are more often a part of something longer.
    let least = if before == Some(start) && text.starts_with(char::is_alphabetic) { 3 } else { 2 };
    let mut end = start + length;
    let size = size_word(&text[end..]);
    if size == 0 && length < least {
        return None;
    }
    end += size;
    let gap = spaces(&text[end..]);
    let after = currency(&text[end + gap..]);
    if let Some(length) = after {
        end += gap + length;
    }
    let rest = &text[end..];
    let goes_on = rest.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '%' | '_' | '{'))
        || rest.starts_with(['.', ',']) && digits(&rest[1..]) > 0;
    ((before.is_some() || after.is_some()) && !goes_on).then_some(end)
}

/// A number the way people write amounts: `950`, `1.250,00`, `41,200.5`, `12 500`.
fn number(text: &str) -> Option<usize> {
    let first = digits(text);
    if !(1..=12).contains(&first) {
        return None;
    }
    let mut end = first;
    let mut separator = None;
    while first <= 3
        && let Some(c) = text[end..].chars().next()
        && matches!(c, '.' | ',' | '\'' | '’' | ' ' | '\u{a0}' | '\u{202f}')
        && separator.is_none_or(|separator| separator == c)
        && digits(&text[end + c.len_utf8()..]) == 3
    {
        separator = Some(c);
        end += c.len_utf8() + 3;
    }
    if text[end..].starts_with(['.', ',']) {
        let cents = digits(&text[end + 1..]);
        if (1..=2).contains(&cents) {
            end += 1 + cents;
        }
    }
    Some(end)
}

/// `k`, `M`, `bn` right behind a number, or ` million` and ` bin`.
fn size_word(text: &str) -> usize {
    let gap = spaces(text);
    let (folded, length) = word(&text[gap..]);
    let is_size = match folded.as_str() {
        "k" | "m" | "bn" => gap == 0,
        "bin" | "milyon" | "milyar" | "million" | "billion" | "mio" | "mrd" => true,
        _ => false,
    };
    if is_size { gap + length } else { 0 }
}
