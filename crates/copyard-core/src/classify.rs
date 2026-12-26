//! Recognises what a piece of text is. Rules only, no model: it runs on every copy and
//! has to finish in well under a millisecond.

mod code;
mod rules;
#[cfg(test)]
mod tests;

use crate::Kind;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Classification {
    pub kind: Kind,
    /// Display name of the programming language, for [`Kind::Code`]: "Rust", "SQL", "JSON".
    pub language: Option<&'static str>,
}

/// How many bytes are looked at. Enough for every rule, and it bounds the work per copy.
const HEAD_BYTES: usize = 8 * 1024;

/// Looks at the text (only its beginning, for long texts) and says what it is.
pub fn classify(text: &str) -> Classification {
    let (head, cut) = head(text);
    if let Some(kind) = plain_kind(head, cut) {
        return Classification { kind, language: None };
    }
    match code::detect(head, cut) {
        Some(language) => Classification { kind: Kind::Code, language },
        None => Classification { kind: Kind::Text, language: None },
    }
}

/// The start of the text without the space around it, and whether anything was left out.
fn head(text: &str) -> (&str, bool) {
    let text = text.trim_matches(is_invisible);
    if text.len() <= HEAD_BYTES {
        return (text, false);
    }
    let head = &text[..text.floor_char_boundary(HEAD_BYTES)];
    // Half a word at the end could be taken for something else.
    let end = head.rfind(char::is_whitespace).unwrap_or(head.len());
    (&head[..end], true)
}

/// Whitespace, and the marks that contact and chat apps put around numbers and names.
fn is_invisible(c: char) -> bool {
    c.is_whitespace()
        || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

/// Everything that is not code.
fn plain_kind(text: &str, cut: bool) -> Option<Kind> {
    if text.is_empty() {
        return Some(Kind::Text);
    }
    if !cut && parse_color(text).is_some() && !is_ticket_number(text) {
        return Some(Kind::Color);
    }
    if text.split_whitespace().all(|word| is_link(word.trim_end_matches([',', ';']))) {
        return Some(Kind::Link);
    }
    let mut addresses =
        text.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';')).filter(|word| !word.is_empty());
    if addresses.clone().next().is_some() && addresses.all(is_email) {
        return Some(Kind::Email);
    }
    if !cut
        && text
            .lines()
            .map(|line| line.trim_matches(is_invisible))
            .filter(|line| !line.is_empty())
            .all(is_phone)
    {
        return Some(Kind::Phone);
    }
    None
}

/// `#123` and `#12345678` name a ticket or an order far more often than a colour. Six
/// digits, and three equal ones such as `#333`, are colours.
fn is_ticket_number(text: &str) -> bool {
    let digits = text.trim_start_matches('#');
    let repeats = digits.bytes().all(|byte| Some(byte) == digits.bytes().next());
    digits.bytes().all(|byte| byte.is_ascii_digit()) && digits.len() != 6 && !repeats
}

/// Endings that make a word such as `github.com` a link on their own.
const ENDINGS: &[&str] = &[
    "ae", "ai", "app", "ar", "au", "az", "bg", "biz", "blog", "br", "ca", "ch", "cloud", "cn", "co", "com",
    "cy", "cz", "de", "dev", "dk", "edu", "ee", "eg", "es", "eu", "fi", "fr", "ge", "gg", "gov", "gr", "hk",
    "hr", "hu", "ie", "il", "io", "iq", "ir", "jp", "kr", "kz", "lt", "lu", "lv", "mil", "mx", "net", "nl",
    "nz", "online", "org", "ph", "qa", "ro", "ru", "sa", "se", "sg", "shop", "sk", "tech", "th", "tr", "tv",
    "tw", "ua", "uk", "uz", "vn", "xyz", "za",
];

/// Endings that are also words, file types or fields in code (`main.rs`, `readme.md`,
/// `user.name`, `log.in`). They need a path behind them: `docs.rs/serde`.
const UNSURE_ENDINGS: &[&str] = &[
    "ac", "ag", "agency", "am", "art", "as", "at", "ba", "be", "cat", "cc", "cl", "click", "club", "design",
    "digital", "do", "email", "fm", "fun", "fyi", "games", "gd", "gl", "group", "guide", "host", "id", "im",
    "in", "info", "ink", "is", "it", "la", "land", "life", "link", "live", "ly", "md", "me", "media", "mk",
    "ml", "ms", "my", "name", "network", "news", "ng", "no", "page", "pl", "pro", "ps", "pt", "pub", "pw",
    "py", "rs", "run", "sc", "sh", "si", "site", "so", "social", "software", "space", "st", "store",
    "studio", "su", "team", "to", "today", "tools", "top", "us", "vc", "video", "vip", "website", "wiki",
    "work", "works", "world", "ws", "wtf", "zone",
];

/// Whether one word is a link: with a scheme, or starting with a host such as `github.com`.
pub(crate) fn is_link(word: &str) -> bool {
    host_in(word).is_some()
}

/// The host of a link without `www.`, for the line under the title.
pub fn link_host(text: &str) -> Option<&str> {
    let word = text.trim_matches(is_invisible).split_whitespace().next()?;
    let host = host_in(word)?;
    let host = without_www(host).unwrap_or(host);
    (!host.is_empty()).then_some(host)
}

/// The host of a link, or an empty one for links without, such as `file:///tmp`. `None`
/// when the word is no link.
fn host_in(word: &str) -> Option<&str> {
    if word.contains(|c: char| c.is_whitespace() || matches!(c, '"' | '<' | '>')) {
        return None;
    }
    if word.starts_with("magnet:?") {
        return Some("");
    }
    let (scheme, rest) = word.split_once("://").filter(|(scheme, _)| is_scheme(scheme)).unwrap_or(("", word));
    let (authority, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    if scheme.is_empty() {
        let host = without_port(authority);
        return is_known_host(host, path).then_some(host);
    }
    let host = without_port(authority.rsplit_once('@').map_or(authority, |(_, host)| host));
    if ["http", "https", "ftp"].iter().any(|web| scheme.eq_ignore_ascii_case(web)) {
        return is_host(host).then_some(host);
    }
    let names_host = is_host(host) && host.contains('.');
    (!rest.is_empty()).then_some(if names_host { host } else { "" })
}

fn is_scheme(scheme: &str) -> bool {
    scheme.len() > 1
        && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'))
}

fn without_port(authority: &str) -> &str {
    match authority.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.bytes().all(|byte| byte.is_ascii_digit()) => host,
        _ => authority,
    }
}

fn without_www(host: &str) -> Option<&str> {
    let (www, rest) = host.split_at_checked(4)?;
    (www.eq_ignore_ascii_case("www.") && rest.contains('.')).then_some(rest)
}

fn is_host(host: &str) -> bool {
    let is_label = |label: &str| {
        !label.is_empty() && label.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
    };
    host.strip_suffix('.').unwrap_or(host).split('.').all(is_label)
        || host.starts_with('[') && host.ends_with(']')
}

/// Whether a host without a scheme is one, and not a file, a field or a package name.
fn is_known_host(host: &str, path: &str) -> bool {
    let Some((_, ending)) = host.rsplit_once('.') else {
        return false;
    };
    if !is_host(host) || host.starts_with('-') {
        return false;
    }
    if without_www(host).is_some() {
        return ending.chars().all(char::is_alphabetic);
    }
    // `com.example.app` is the name of a program.
    if matches!(host.split('.').next(), Some("com" | "net" | "org")) {
        return false;
    }
    // Names are written `GitHub.com`, but `ASP.NET` and `System.IO` are something else.
    let may_have_capitals = matches!(ending, "com" | "edu" | "gov" | "net" | "org" | "tr");
    (may_have_capitals || !host.contains(char::is_uppercase))
        && (ENDINGS.contains(&ending)
            || UNSURE_ENDINGS.contains(&ending) && path.len() > 1 && path.starts_with('/'))
}

/// Whether one word is an e-mail address, also as a `mailto:` link.
pub(crate) fn is_email(word: &str) -> bool {
    let address = match word.strip_prefix("mailto:") {
        Some(link) => link.split('?').next().unwrap_or_default(),
        None => word,
    };
    let Some((name, host)) = address.split_once('@') else {
        return false;
    };
    let is_name = !name.is_empty()
        && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '%' | '+' | '-' | '\''))
        && !name.starts_with('.')
        && !name.ends_with('.');
    let ending = host.rsplit_once('.').map_or("", |(_, ending)| ending);
    // `logo@2x.png` and `getty@tty1.service` are files.
    let is_file =
        matches!(ending, "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" | "service" | "timer" | "socket");
    is_name && is_host(host) && ending.len() > 1 && ending.chars().all(char::is_alphabetic) && !is_file
}

/// Whether a line is a phone number: with a `+`, or grouped the way people write them.
/// Digits alone do not count, they could be any number.
fn is_phone(line: &str) -> bool {
    let number = line.strip_prefix("tel:").unwrap_or(line);
    let is_separator = |c: char| matches!(c, ' ' | '\u{a0}' | '-' | '\u{2011}' | '.' | '/' | '(' | ')');
    let local = number.strip_prefix('+').unwrap_or(number);
    if number.len() > 40 || !local.chars().all(|c| c.is_ascii_digit() || is_separator(c)) {
        return false;
    }
    let groups: Vec<&str> = local.split(is_separator).filter(|group| !group.is_empty()).collect();
    let lengths: Vec<usize> = groups.iter().map(|group| group.len()).collect();
    let digits: usize = lengths.iter().sum();
    if groups.len() > 7 || groups.last().is_none_or(|last| last.len() < 2) {
        return false;
    }
    if number.starts_with('+') {
        let enough = if groups.len() == 1 { 10 } else { 9 };
        return (enough..=15).contains(&digits) && !local.starts_with('0');
    }
    if is_date_or_amount(local, &lengths) {
        return false;
    }
    if let Some(country) = local.strip_prefix("00") {
        let spaced = !local.contains(['-', '.', '/']);
        return spaced
            && groups.len() > 2
            && (11..=17).contains(&digits)
            && !country.trim_start().starts_with('0');
    }
    if local.contains('(') {
        return has_area_in_brackets(local) && (9..=12).contains(&digits);
    }
    is_national(&groups, &lengths, digits) && has_even_separators(local)
}

/// `1.250.000`, and `2024-01-15` with whatever follows.
fn is_date_or_amount(number: &str, lengths: &[usize]) -> bool {
    let thousands = number.contains('.') && lengths[0] < 4 && lengths[1..].iter().all(|length| *length == 3);
    thousands || matches!(lengths, [4, 2, 2, ..] | [2, 2, 4, ..])
}

/// `(0212) 555 12 34`, `0 (212) …` and `1 (800) …`.
fn has_area_in_brackets(number: &str) -> bool {
    let Some((before, rest)) = number.split_once('(') else {
        return false;
    };
    let Some((area, rest)) = rest.split_once(')') else {
        return false;
    };
    matches!(before.trim(), "" | "0" | "1" | "7" | "8")
        && (2..=5).contains(&area.len())
        && area.bytes().all(|byte| byte.is_ascii_digit())
        && !rest.contains(['(', ')'])
}

/// Dots, slashes and dashes are not mixed inside one number, except for `030/1234-56`.
fn has_even_separators(number: &str) -> bool {
    !number.contains('.') || !number.contains([' ', '\u{a0}', '-', '/', '\u{2011}'])
}

/// The groupings that are used for phone numbers and hardly for anything else.
fn is_national(groups: &[&str], lengths: &[usize], digits: usize) -> bool {
    let starts = |group: &str, digits: &[char]| group.starts_with(digits);
    match lengths {
        // 01 23 45 67 89, but not lottery numbers.
        [2, 2, 2, ..] => lengths.len() == 5 && digits == 10 && starts(groups[0], &['0']),
        // 415-555-0132 and 532 123 4567
        [3, 3, 4] => {
            let area = !starts(groups[0], &['0', '1']);
            area && (!starts(groups[1], &['0', '1']) || starts(groups[0], &['3', '5']))
                || starts(groups[0], &['0'])
        }
        // 1-800-555-0199
        [1, 3, 3, 4] => matches!(groups[0], "0" | "1") && !starts(groups[1], &['0', '1']),
        // 0 212 555 12 34 and 8 912 345 67 89
        [1, 3, 3, 2, 2] => matches!(groups[0], "0" | "7" | "8"),
        // 212 555 12 34 and 612 34 56 78
        [3, 3, 2, 2] | [3, 2, 2, 2] => !starts(groups[0], &['0', '1']),
        // 444 0 123 and 444 12 34
        [3, 1, 3] | [3, 2, 2] => groups[0] == "444",
        // 138 1234 5678 and 090-1234-5678
        [3, 4, 4] => starts(groups[0], &['0', '1']),
        // 11 91234-5678
        [2, 5, 4] => true,
        // 0123-4567-8901 is a serial number.
        [4, 4, 4] => false,
        // 0212 555 12 34, 020 7946 0958, 030 123456
        [area, _, ..] => {
            *area > 1 && starts(groups[0], &['0']) && (9..=12).contains(&digits) && lengths.len() <= 5
        }
        _ => false,
    }
}

/// A colour written as text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

/// Reads `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb()`, `rgba()`, `hsl()`, `hsla()` and `oklch()`.
/// Named colours do not count: "red" is a word first.
pub fn parse_color(text: &str) -> Option<Rgba> {
    let text = text.trim();
    if let Some(hex) = text.strip_prefix('#') {
        return parse_hex(hex);
    }
    let (name, arguments) = text.strip_suffix(')')?.split_once('(')?;
    let ([first, second, third], alpha) = color_arguments(arguments)?;
    let [r, g, b] = match name.to_ascii_lowercase().as_str() {
        "rgb" | "rgba" => [first, second, third].map(|value| Some(number(value, 255.0)? / 255.0)),
        "hsl" | "hsla" => {
            hsl(degrees(first)?, number(second, 100.0)? / 100.0, number(third, 100.0)? / 100.0).map(Some)
        }
        "oklch" => oklch(number(first, 1.0)?, number(second, 0.4)?, degrees(third)?).map(Some),
        _ => return None,
    };
    let a = alpha.map_or(Some(1.0), |alpha| number(alpha, 1.0))?;
    let byte = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    Some(Rgba { r: byte(r?), g: byte(g?), b: byte(b?), a: byte(a) })
}

fn parse_hex(hex: &str) -> Option<Rgba> {
    if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    let [r, g, b, a] = match hex.len() {
        3 => [value >> 8 & 15, value >> 4 & 15, value & 15, 15].map(|digit| digit as u8 * 17),
        6 => (value << 8 | 255).to_be_bytes(),
        8 => value.to_be_bytes(),
        _ => return None,
    };
    Some(Rgba { r, g, b, a })
}

/// Takes `1, 2, 3, 0.5` and `1 2 3 / 50%` apart into three values and the alpha.
fn color_arguments(text: &str) -> Option<([&str; 3], Option<&str>)> {
    let (values, alpha) = text.split_once('/').map_or((text, None), |(values, alpha)| (values, Some(alpha)));
    let parts: Vec<&str> =
        if values.contains(',') { values.split(',').collect() } else { values.split_whitespace().collect() };
    match (parts.as_slice(), alpha) {
        (&[first, second, third], alpha) => Some(([first, second, third], alpha)),
        (&[first, second, third, alpha], None) if values.contains(',') => {
            Some(([first, second, third], Some(alpha)))
        }
        _ => None,
    }
}

/// A number, or a percentage of `whole`.
fn number(text: &str, whole: f32) -> Option<f32> {
    let text = text.trim();
    if text.eq_ignore_ascii_case("none") {
        return Some(0.0);
    }
    if let Some(percent) = text.strip_suffix('%') {
        return Some(plain_number(percent)? / 100.0 * whole);
    }
    plain_number(text)
}

/// Like `parse`, but not for words such as `inf`.
fn plain_number(text: &str) -> Option<f32> {
    let is_number =
        text.bytes().all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'-' | b'+' | b'e' | b'E'));
    text.parse().ok().filter(|_| is_number)
}

fn degrees(text: &str) -> Option<f32> {
    let text = text.trim().to_ascii_lowercase();
    for (unit, degrees) in
        [("deg", 1.0), ("grad", 0.9), ("rad", 180.0 / std::f32::consts::PI), ("turn", 360.0)]
    {
        if let Some(value) = text.strip_suffix(unit) {
            return Some(plain_number(value)? * degrees);
        }
    }
    number(&text, 360.0)
}

fn hsl(hue: f32, saturation: f32, lightness: f32) -> [f32; 3] {
    let saturation = saturation.clamp(0.0, 1.0);
    let lightness = lightness.clamp(0.0, 1.0);
    let reach = saturation * lightness.min(1.0 - lightness);
    [0.0, 8.0, 4.0].map(|offset| {
        let k = (offset + hue / 30.0).rem_euclid(12.0);
        lightness - reach * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)
    })
}

/// The conversion from the CSS Color specification: OKLCH to OKLab to linear to sRGB.
fn oklch(lightness: f32, chroma: f32, hue: f32) -> [f32; 3] {
    let (sin, cos) = hue.to_radians().sin_cos();
    let (a, b) = (chroma * cos, chroma * sin);
    let l = (lightness + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (lightness - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (lightness - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    let linear = [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_4 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ];
    linear.map(srgb_curve)
}

fn srgb_curve(value: f32) -> f32 {
    if value <= 0.003_130_8 { 12.92 * value } else { 1.055 * value.powf(1.0 / 2.4) - 0.055 }
}
