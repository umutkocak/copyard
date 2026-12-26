//! Dates and times of day.

use super::{
    digits, ends,
    labels::{Label, Labels},
    spaces, word,
};

/// `15.01.2027`, `2027-01-15`, `15 January 2027`, `15 January`.
pub(super) fn date(text: &str, labels: &Labels) -> Option<usize> {
    numeric(text, labels).or_else(|| day_first(text))
}

fn numeric(text: &str, labels: &Labels) -> Option<usize> {
    let first = digits(text);
    let separator = text[first..].chars().next().filter(|c| matches!(c, '.' | '/' | '-'))?;
    let second = digits(&text[first + 1..]);
    let third_at = first + 1 + second + 1;
    if !text[first + 1 + second..].starts_with(separator) {
        return None;
    }
    let third = digits(&text[third_at..]);
    let end = third_at + third;
    let part = |start: usize, length: usize| text[start..start + length].parse::<u32>().unwrap_or(0);
    let parts = (part(0, first.min(4)), part(first + 1, second.min(4)), part(third_at, third.min(4)));
    let is_date = match (first, second, third) {
        (4, 1..=2, 1..=2) => is_year(parts.0) && is_month(parts.1) && is_day(parts.2),
        (1..=2, 1..=2, 4) => is_year(parts.2) && is_day_and_month(parts.0, parts.1, separator),
        // Versions look the same: 10.12.24.
        (1..=2, 1..=2, 2) => {
            is_day_and_month(parts.0, parts.1, separator)
                && match separator {
                    '.' => first == 2 && second == 2 && labels.last() != Some(Label::Version),
                    '/' => true,
                    _ => false,
                }
        }
        _ => false,
    };
    (is_date && ends(&text[end..]) && !is_log_time(&text[end..])).then_some(end)
}

fn is_year(year: u32) -> bool {
    (1900..2100).contains(&year)
}

fn is_month(month: u32) -> bool {
    (1..=12).contains(&month)
}

fn is_day(day: u32) -> bool {
    (1..=31).contains(&day)
}

/// The day comes first, except in American dates.
fn is_day_and_month(first: u32, second: u32, separator: char) -> bool {
    is_day(first) && is_month(second) || separator == '/' && is_month(first) && is_day(second)
}

/// A time with seconds right after a date belongs to the line of a log.
fn is_log_time(rest: &str) -> bool {
    let time = rest.trim_start_matches([' ', ',']).as_bytes();
    matches!(time, [_, _, b':', _, _, b':', second, ..] if second.is_ascii_digit())
}

/// `15 January 2027`, `15. Januar`, `15th of January 2027`, `15 de enero de 2027`,
/// `15-17 January`.
fn day_first(text: &str) -> Option<usize> {
    let mut at = day(text)?;
    let dash = run_of_dash(&text[at..]);
    if dash > 0
        && let Some(second) = day(&text[at + dash..])
    {
        at += dash + second;
    }
    at += gap(&text[at..])?;
    for filler in ["of ", "de "] {
        at += if text[at..].starts_with(filler) { filler.len() } else { 0 };
    }
    let (name, length) = word(&text[at..]);
    let month = month(&name)?;
    let is_capital = text[at..].starts_with(char::is_uppercase);
    at += length;
    if let Some(year) = year(&text[at..]) {
        return Some(at + year);
    }
    let is_date = month == Month::Sure || month == Month::Capital && is_capital;
    (is_date && !text[at..].starts_with(char::is_alphanumeric)).then_some(at)
}

/// `January 15, 2027`, `Jan 15`.
pub(super) fn month_first(text: &str) -> Option<usize> {
    if !text.starts_with(char::is_uppercase) {
        return None;
    }
    let (name, length) = word(text);
    if month(&name)? == Month::WithYear {
        return None;
    }
    let mut at = length + text[length..].starts_with('.') as usize;
    at += gap(&text[at..])?;
    at += day(&text[at..])?;
    if let Some(year) = year(&text[at..]) {
        return Some(at + year);
    }
    ends(&text[at..]).then_some(at)
}

/// A day of the month with its ending: `15`, `15.`, `15th`, `1er`.
fn day(text: &str) -> Option<usize> {
    let length = digits(text);
    if !(1..=2).contains(&length) || !is_day(text[..length].parse().ok()?) {
        return None;
    }
    let endings = ["st", "nd", "rd", "th", "er", "º", "ª", "."];
    let ending = endings.iter().find(|ending| text[length..].starts_with(**ending));
    // `15.30` is a time or a price.
    let ending = ending.filter(|ending| digits(&text[length + ending.len()..]) == 0);
    Some(length + ending.map_or(0, |ending| ending.len()))
}

fn run_of_dash(text: &str) -> usize {
    let gap = spaces(text);
    let dash = text[gap..].chars().next().filter(|c| matches!(c, '-' | '–'));
    dash.map_or(0, |dash| {
        let end = gap + dash.len_utf8();
        end + spaces(&text[end..])
    })
}

/// At least one space.
fn gap(text: &str) -> Option<usize> {
    Some(spaces(text)).filter(|length| *length > 0)
}

/// ` 2027`, `, 2027` and ` de 2027` after a month.
fn year(text: &str) -> Option<usize> {
    let mut at = text.starts_with(['.', ',']) as usize;
    at += gap(&text[at..])?;
    for filler in ["de ", "del "] {
        at += if text[at..].starts_with(filler) { filler.len() } else { 0 };
    }
    let end = at + 4;
    let is_year = digits(&text[at..]) == 4 && text[at..end].parse().is_ok_and(is_year);
    (is_year && !text[end..].starts_with(char::is_alphanumeric)).then_some(end)
}

/// How sure the name of a month is one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Month {
    Sure,
    /// Also another word, so it needs a capital letter or a year: "may", "mars".
    Capital,
    /// Short Turkish names. "Ara" is "call" far more often than December.
    WithYear,
}

fn month(folded: &str) -> Option<Month> {
    Some(match folded {
        "ocak" | "subat" | "mart" | "nisan" | "mayis" | "haziran" | "temmuz" | "agustos" | "eylul"
        | "ekim" | "kasim" | "aralik" => Month::Sure,
        "january" | "february" | "april" | "june" | "july" | "august" | "september" | "october"
        | "november" | "december" => Month::Sure,
        "januar" | "februar" | "marz" | "juni" | "juli" | "oktober" | "dezember" => Month::Sure,
        "janvier" | "fevrier" | "avril" | "juin" | "juillet" | "aout" | "septembre" | "octobre"
        | "novembre" | "decembre" => Month::Sure,
        "enero" | "febrero" | "marzo" | "abril" | "mayo" | "junio" | "julio" | "agosto" | "septiembre"
        | "octubre" | "noviembre" | "diciembre" => Month::Sure,
        "march" | "may" | "mai" | "mars" => Month::Capital,
        "jan" | "feb" | "mar" | "apr" | "jun" | "jul" | "aug" | "sep" | "sept" | "oct" | "nov" | "dec"
        | "okt" | "dez" | "janv" | "fevr" | "avr" | "juil" | "ene" | "abr" | "ago" | "dic" => Month::Capital,
        "oca" | "sub" | "nis" | "haz" | "tem" | "agu" | "eyl" | "eki" | "kas" | "ara" => Month::WithYear,
        _ => return None,
    })
}

/// `14:30`, `9:30 am`, `2 pm`, `14.30 Uhr`, `14h30`, and from one to the other:
/// `10:00–12:00`.
pub(super) fn time(text: &str, labels: &Labels) -> Option<usize> {
    let (mut end, mut sure) = clock(text)?;
    let named = matches!(labels.last(), Some(Label::Time)) && labels.lead_to(Label::Time);
    let dash = run_of_dash(&text[end..]);
    if dash > 0
        && let Some((length, _)) = clock(&text[end + dash..])
    {
        end += dash + length;
        sure = sure || !text[..end].contains('.');
    }
    let with_colon = text[..end].contains(':');
    let sure = sure || named && end > 2 || with_colon && labels.lead_to(Label::At);
    (sure && ends(&text[end..])).then_some(end)
}

/// One time of day, and whether it can be nothing else.
fn clock(text: &str) -> Option<(usize, bool)> {
    let hour_length = digits(text);
    let hour: u32 = text[..hour_length.min(3)].parse().ok()?;
    if hour_length > 2 || hour > 24 {
        return None;
    }
    let sign = text[hour_length..].chars().next().filter(|c| matches!(c, ':' | '.' | 'h'));
    let minutes = sign.and_then(|_| {
        let minutes = &text[hour_length + 1..];
        (digits(minutes) == 2)
            .then(|| minutes[..2].parse::<u32>().ok())
            .flatten()
            .filter(|minutes| *minutes < 60)
    });
    let mut end = hour_length + minutes.map_or(0, |_| 3);
    let half = half_of_day(&text[end..], hour);
    end += half;
    let sure = half > 0
        || match (sign, minutes) {
            // `4:30` is a time, `1:20` a scale.
            (Some(':'), Some(minutes)) => hour_length == 2 || minutes % 15 == 0,
            (Some('h'), Some(_)) => true,
            _ => false,
        };
    (half > 0 || minutes.is_some()).then_some((end, sure))
}

/// ` am`, `pm`, ` p.m.` and ` Uhr`.
fn half_of_day(text: &str, hour: u32) -> usize {
    let gap = spaces(text);
    let rest = &text[gap..];
    let endings: &[&str] =
        if hour <= 12 { &["a.m.", "p.m.", "am", "pm", "AM", "PM", "Uhr"] } else { &["Uhr"] };
    let ending = endings.iter().find(|ending| {
        rest.strip_prefix(**ending).is_some_and(|rest| !rest.starts_with(char::is_alphanumeric))
    });
    ending.map_or(0, |ending| gap + ending.len())
}
