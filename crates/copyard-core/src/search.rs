//! Search text: folding, the small query language, and where the matches are.

use std::{cmp::Reverse, ops::Range};

use crate::{App, Group, Kind, KindSet, Millis, Query, Scope};

const HOUR: Millis = 60 * 60 * 1000;

/// Text the way the index stores it: lower case, without accents, and with every Turkish
/// i (`İ I ı i`) as `i`, so `ISTANBUL`, `istanbul` and `İstanbul` all find each other.
///
/// Each input `char` folds to exactly one output `char`, so positions carry over.
pub fn fold(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    let mut folded = String::with_capacity(text.len());
    folded.extend(text.chars().map(fold_char));
    folded
}

fn fold_char(c: char) -> char {
    if c.is_ascii() {
        return c.to_ascii_lowercase();
    }
    // `İ` is the only letter with a longer lower case: `i` and a separate dot.
    let lower = c.to_lowercase().next().unwrap_or(c);
    base_letter(lower)
}

/// The plain letter under a lower-case Latin letter with an accent, stroke or hook.
///
/// Unicode lists capitals and small letters in turn, so the ranges run over some capitals
/// as well. Those never get here.
fn base_letter(c: char) -> char {
    match c {
        'à'..='å' | 'ā'..='ą' | 'ǎ' | 'ǟ'..='ǡ' | 'ǻ' | 'ȁ'..='ȃ' | 'ȧ' | 'ḁ' | 'ẚ' | 'ạ'..='ặ' => {
            'a'
        }
        'ƀ' | 'ḃ'..='ḇ' => 'b',
        'ç' | 'ć'..='č' | 'ḉ' => 'c',
        'ð' | 'ď'..='đ' | 'ḋ'..='ḓ' => 'd',
        'è'..='ë' | 'ē'..='ě' | 'ȅ'..='ȇ' | 'ȩ' | 'ḕ'..='ḝ' | 'ẹ'..='ệ' => 'e',
        'ḟ' => 'f',
        'ĝ'..='ģ' | 'ǥ'..='ǧ' | 'ǵ' | 'ḡ' => 'g',
        'ĥ'..='ħ' | 'ȟ' | 'ḣ'..='ḫ' | 'ẖ' => 'h',
        'ì'..='ï' | 'ĩ'..='ı' | 'ǐ' | 'ȉ'..='ȋ' | 'ḭ'..='ḯ' | 'ỉ'..='ị' => 'i',
        'ĵ' | 'ǰ' => 'j',
        'ķ' | 'ǩ' | 'ḱ'..='ḵ' => 'k',
        'ĺ'..='ł' | 'ḷ'..='ḽ' => 'l',
        'ḿ'..='ṃ' => 'm',
        'ñ' | 'ń'..='ŉ' | 'ǹ' | 'ṅ'..='ṋ' => 'n',
        'ò'..='ö'
        | 'ø'
        | 'ō'..='ő'
        | 'ơ'
        | 'ǒ'
        | 'ǫ'..='ǭ'
        | 'ǿ'
        | 'ȍ'..='ȏ'
        | 'ȫ'..='ȱ'
        | 'ṍ'..='ṓ'
        | 'ọ'..='ợ' => 'o',
        'ṕ'..='ṗ' => 'p',
        'ŕ'..='ř' | 'ȑ'..='ȓ' | 'ṙ'..='ṟ' => 'r',
        'ś'..='š' | 'ſ' | 'ș' | 'ṡ'..='ṩ' => 's',
        'ţ'..='ŧ' | 'ț' | 'ṫ'..='ṱ' | 'ẗ' => 't',
        'ù'..='ü' | 'ũ'..='ų' | 'ư' | 'ǔ'..='ǜ' | 'ȕ'..='ȗ' | 'ṳ'..='ṻ' | 'ụ'..='ự' => 'u',
        'ṽ'..='ṿ' => 'v',
        'ŵ' | 'ẁ'..='ẉ' | 'ẘ' => 'w',
        'ẋ'..='ẍ' => 'x',
        'ý' | 'ÿ' | 'ŷ' | 'ȳ' | 'ẏ' | 'ẙ' | 'ỳ'..='ỹ' => 'y',
        'ź'..='ž' | 'ẑ'..='ẕ' => 'z',
        // The two Greek small sigmas are one letter.
        'ς' => 'σ',
        _ => c,
    }
}

/// Turns what the user typed into a query.
///
/// Understands `type:image`, `app:chrome`, `in:work`, `is:pinned` and `since:7d`
/// (also `today`, `yesterday`, `12h`, `4w`). A part that names nothing known stays part
/// of the search text.
///
/// Names may be shortened to their start, or to the start of one of their words. When
/// `app:`, `since:` or a scope is given twice, the last one counts. What is not given
/// comes from `base`.
pub fn parse(input: &str, base: &Query, apps: &[App], groups: &[Group], now: Millis) -> Query {
    let mut query = Query { text: String::new(), kinds: KindSet::EMPTY, ..base.clone() };
    let mut rest = input;
    while let Some((part, after)) = split_part(rest) {
        rest = after;
        let understood = split_filter(part)
            .and_then(|(filter, value)| apply(&mut query, filter, &value, apps, groups, now));
        if understood.is_none() {
            if !query.text.is_empty() {
                query.text.push(' ');
            }
            query.text.push_str(part);
        }
    }
    if query.kinds.is_empty() {
        query.kinds = base.kinds;
    }
    query
}

/// Puts one filter into the query. `None` when its value names nothing known.
fn apply(
    query: &mut Query,
    filter: Filter,
    value: &str,
    apps: &[App],
    groups: &[Group],
    now: Millis,
) -> Option<()> {
    match filter {
        Filter::Type => query.kinds = KindSet(query.kinds.0 | kinds_named(value)?.0),
        Filter::App => query.app = Some(best_named(apps, value, |app| (&app.name, app.count))?.id),
        Filter::In => {
            query.scope = Scope::Group(best_named(groups, value, |group| (&group.name, 0))?.id);
        }
        Filter::Is => query.scope = "pinned".starts_with(value).then_some(Scope::Pinned)?,
        Filter::Since => {
            query.since = Some(since(value, now)?);
            // The end belongs to the time span of the base query.
            query.until = None;
        }
    }
    Some(())
}

enum Filter {
    Type,
    App,
    In,
    Is,
    Since,
}

impl Filter {
    fn named(name: &str) -> Option<Filter> {
        match fold(name).as_str() {
            "type" => Some(Filter::Type),
            "app" => Some(Filter::App),
            "in" => Some(Filter::In),
            "is" => Some(Filter::Is),
            "since" => Some(Filter::Since),
            _ => None,
        }
    }
}

/// Takes the next part off the input: a word, or a filter with a quoted value. A quote
/// that is still open while the user types runs to the end.
fn split_part(input: &str) -> Option<(&str, &str)> {
    let input = input.trim();
    let word = input.find(char::is_whitespace).unwrap_or(input.len());
    if word == 0 {
        return None;
    }
    let end = quoted_value(&input[..word]).map_or(word, |value| {
        let close = input[value..].char_indices().find(|(_, c)| is_quote(*c));
        close.map_or(input.len(), |(at, quote)| value + at + quote.len_utf8())
    });
    Some(input.split_at(end))
}

/// Where the value of `word` starts, if `word` is a filter whose value opens with a quote.
fn quoted_value(word: &str) -> Option<usize> {
    let (name, value) = word.split_once(':')?;
    Filter::named(name)?;
    let quote = value.chars().next().filter(|c| is_quote(*c))?;
    Some(name.len() + 1 + quote.len_utf8())
}

fn split_filter(part: &str) -> Option<(Filter, String)> {
    let (name, value) = part.split_once(':')?;
    let value = fold_without_marks(value.trim_matches(is_quote).trim());
    if value.is_empty() {
        return None;
    }
    Some((Filter::named(name)?, value))
}

/// Straight quotes, and the curly ones some keyboards put in by themselves.
fn is_quote(c: char) -> bool {
    matches!(c, '"' | '“' | '”')
}

/// Every kind whose name starts with `value`. Also takes the plural, as in `type:links`.
fn kinds_named(value: &str) -> Option<KindSet> {
    let named = |kind: &Kind| {
        let label = fold(kind.label());
        label.starts_with(value) || value.strip_suffix('s') == Some(&label)
    };
    let kinds: Vec<Kind> = Kind::ALL.into_iter().filter(named).collect();
    (!kinds.is_empty()).then(|| KindSet::of(&kinds))
}

/// The item whose name fits `value` best. Equal fits go to the higher weight, then to the
/// earlier item.
fn best_named<'a, T>(items: &'a [T], value: &str, name: impl Fn(&T) -> (&str, u32)) -> Option<&'a T> {
    items
        .iter()
        .filter_map(|item| {
            let (name, weight) = name(item);
            Some(((fit(&fold_without_marks(name), value)?, Reverse(weight)), item))
        })
        .min_by_key(|(order, _)| *order)
        .map(|(_, item)| item)
}

/// How well a folded name fits: 0 for the whole name, 1 for its start, 2 for the start of
/// a later word, so `chrome` finds "Google Chrome".
fn fit(name: &str, value: &str) -> Option<u8> {
    if name == value {
        return Some(0);
    }
    if name.starts_with(value) {
        return Some(1);
    }
    let starts_word = |at: usize| !name[..at].ends_with(char::is_alphanumeric);
    name.match_indices(value).any(|(at, _)| starts_word(at)).then_some(2)
}

fn since(value: &str, now: Millis) -> Option<Millis> {
    if "today".starts_with(value) {
        return Some(midnight(now, 0));
    }
    if "yesterday".starts_with(value) {
        return Some(midnight(now, 1));
    }
    let (count, unit) = value.split_at_checked(value.len().checked_sub(1)?)?;
    let hours = match unit {
        "h" => 1,
        "d" => 24,
        "w" => 7 * 24,
        _ => return None,
    };
    let count = Millis::from(count.parse::<u32>().ok()?);
    now.checked_sub(count * hours * HOUR)
}

/// The start of the local day of `now`, or of the day `days_back` days earlier.
///
/// The standard library knows no time zones. SQLite does, on every platform, and it is
/// part of this crate anyway.
fn midnight(now: Millis, days_back: u32) -> Millis {
    let seconds = rusqlite::Connection::open_in_memory().and_then(|calendar| {
        calendar.query_row(
            "SELECT CAST(strftime('%s', ?1, 'unixepoch', 'localtime', 'start of day', ?2, 'utc') AS INTEGER)",
            (now.div_euclid(1000), format!("-{days_back} days")),
            |row| row.get::<_, Millis>(0),
        )
    });
    seconds.map_or_else(
        |error| {
            log::warn!("could not tell the local time: {error}");
            now - Millis::from(days_back + 1) * 24 * HOUR
        },
        |seconds| seconds * 1000,
    )
}

/// Byte ranges in `text` that match the words of `query`, sorted and not overlapping.
///
/// Matches that touch come back as one range. Accents typed or stored as separate
/// combining marks do not get in the way.
pub fn matches(text: &str, query: &str) -> Vec<Range<usize>> {
    let folded = fold_without_marks(text);
    let mut found: Vec<Range<usize>> = fold_without_marks(query)
        .split_whitespace()
        .flat_map(|word| folded.match_indices(word))
        .map(|(start, hit)| start..start + hit.len())
        .collect();
    found.sort_unstable_by_key(|range| range.start);
    found.dedup_by(|next, range| {
        let joined = next.start <= range.end;
        if joined {
            range.end = range.end.max(next.end);
        }
        joined
    });
    if !text.is_ascii() {
        to_original(&mut found, &folded, text);
    }
    found
}

/// The same as [`fold`], but without the accents that are characters of their own. macOS, PDF
/// files and some web pages write them like that. For comparing: positions do not carry over.
pub fn fold_without_marks(text: &str) -> String {
    let mut folded = fold(text);
    if !text.is_ascii() {
        folded.retain(|c| !is_mark(c));
    }
    folded
}

/// Accents stored as characters of their own, after the letter they belong to.
pub(crate) fn is_mark(c: char) -> bool {
    matches!(c, '\u{300}'..='\u{36f}')
}

/// Moves ranges from the folded text to the original one. Both hold the same letters in
/// the same order, but some take a different number of bytes.
fn to_original(ranges: &mut [Range<usize>], folded: &str, text: &str) {
    let folded_letters = folded.char_indices().map(|(at, _)| at);
    let letters = text.char_indices().filter(|(_, c)| !is_mark(*c)).map(|(at, _)| at);
    let mut pairs = folded_letters.zip(letters);
    let mut locate = |wanted: usize| pairs.find(|(at, _)| *at == wanted).map_or(text.len(), |(_, at)| at);
    for range in ranges {
        *range = locate(range.start)..locate(range.end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AppId, GroupColor, GroupId};

    const NOW: Millis = 1_766_700_000_000;
    const DAY: Millis = 24 * HOUR;

    #[test]
    fn folds_case_and_accents() {
        for (text, folded) in [
            ("", ""),
            ("Hello World 42", "hello world 42"),
            ("ISTANBUL istanbul İstanbul ıstanbul", "istanbul istanbul istanbul istanbul"),
            ("ÇĞİÖŞÜ çğıöşü", "cgiosu cgiosu"),
            ("Crème Brûlée à la façon de Zoë", "creme brulee a la facon de zoe"),
            ("Łódź, Ærø, Đà Nẵng, Åland", "lodz, æro, da nang, aland"),
            ("Straße STRAẞE", "straße straße"),
            ("ΟΔΟΣ οδός", "οδοσ οδόσ"),
            ("Привет МИР", "привет мир"),
            ("日本語 👍🏽", "日本語 👍🏽"),
        ] {
            assert_eq!(fold(text), folded);
        }
    }

    #[test]
    fn folding_keeps_the_number_of_chars() {
        for text in ["İIıi", "ßẞ", "ﬁﬂ œÆ ǅ", "e\u{301}e\u{327} I\u{307}", "👨‍👩‍👧 🇹🇷", "ŉ ǰ ΐ և"]
        {
            assert_eq!(fold(text).chars().count(), text.chars().count(), "{text}");
        }
        for c in ('\0'..='\u{1ffff}').filter(|c| !c.is_ascii()) {
            let folded = fold(&c.to_string());
            assert_eq!(folded.chars().count(), 1, "{c:?}");
            assert_eq!(fold(&folded), folded, "{c:?} folds further the second time");
        }
    }

    fn app(id: i64, name: &str, count: u32) -> App {
        App { id: AppId(id), key: name.into(), name: name.into(), count }
    }

    fn group(id: i64, name: &str) -> Group {
        Group {
            id: GroupId(id),
            name: name.into(),
            color: GroupColor::Blue,
            parent: None,
            position: 0,
            count: 0,
            auto: false,
        }
    }

    fn parsed(input: &str) -> Query {
        parsed_from(input, &Query::default())
    }

    fn parsed_from(input: &str, base: &Query) -> Query {
        let apps = [
            app(1, "Google Chrome", 40),
            app(2, "Visual Studio Code", 12),
            app(3, "Codex", 90),
            app(4, "İş Takip", 2),
            app(5, "Chromium", 3),
            app(6, "Code", 1),
        ];
        let groups =
            [group(1, "Work"), group(2, "Work notes"), group(3, "Çalışma"), group(4, "Side project")];
        parse(input, base, &apps, &groups, NOW)
    }

    fn text(text: &str) -> Query {
        Query { text: text.to_owned(), ..Query::default() }
    }

    #[test]
    fn plain_words_stay_search_text() {
        for (input, expected) in [
            ("", ""),
            ("  hello   world ", "hello world"),
            ("https://example.com/a:b 12:30", "https://example.com/a:b 12:30"),
            ("say \"hello  world\"", "say \"hello world\""),
            ("{\"a\":\"b c\"}", "{\"a\":\"b c\"}"),
            ("çok güzel: evet", "çok güzel: evet"),
        ] {
            assert_eq!(parsed(input), text(expected), "{input}");
        }
    }

    #[test]
    fn kinds_match_by_prefix_and_add_up() {
        for (input, kinds) in [
            ("type:image", &[Kind::Image][..]),
            ("TYPE:Im", &[Kind::Image]),
            ("type:images", &[Kind::Image]),
            ("type:file", &[Kind::Files]),
            ("type:co", &[Kind::Color, Kind::Code]),
            ("type:link type:email", &[Kind::Link, Kind::Email]),
            ("type:\"code\"", &[Kind::Code]),
            ("TYPE:LİNK", &[Kind::Link]),
        ] {
            let expected = Query { kinds: KindSet::of(kinds), ..Query::default() };
            assert_eq!(parsed(input), expected, "{input}");
        }
    }

    #[test]
    fn apps_and_groups_match_by_prefix() {
        for (input, id) in [
            ("app:\"google chrome\"", 1),
            ("app:“google chrome”", 1),
            ("app:chrome", 1),
            ("app:\"google ch", 1),
            ("app:\"studio code\"", 2),
            ("app:code", 6),
            ("app:cod", 3),
            ("app:is", 4),
            ("App:İŞ", 4),
            ("app:chrom", 5),
        ] {
            assert_eq!(parsed(input), Query { app: Some(AppId(id)), ..Query::default() }, "{input}");
        }
        for (input, id) in [
            ("in:work", 1),
            ("in:\"work n\"", 2),
            ("in:calisma", 3),
            ("in:c\u{327}al\u{131}s\u{327}ma", 3),
            ("in:project", 4),
            ("İN:w", 1),
        ] {
            let scope = Scope::Group(GroupId(id));
            assert_eq!(parsed(input), Query { scope, ..Query::default() }, "{input}");
        }
    }

    #[test]
    fn unknown_values_stay_search_text() {
        for input in [
            "type:",
            "type:s",
            "type:video",
            "app:firefox",
            "app:\"no such app\"",
            "in:home",
            "is:red",
            "since:7",
            "since:d",
            "since:soon",
            "since:-3d",
            "since:99999999999d",
            "since:7ğ",
            "mail:me",
            "app:hrome",
        ] {
            assert_eq!(parsed(input), text(input), "{input}");
        }
    }

    #[test]
    fn filters_mix_with_text() {
        let query = parsed("invoice type:link app:\"google chrome\" march is:pinned since:7d type:email");
        assert_eq!(
            query,
            Query {
                text: "invoice march".to_owned(),
                scope: Scope::Pinned,
                kinds: KindSet::of(&[Kind::Link, Kind::Email]),
                app: Some(AppId(1)),
                since: Some(NOW - 7 * DAY),
                ..Query::default()
            }
        );
    }

    #[test]
    fn typed_parts_override_the_base() {
        let base = Query {
            text: "ignored".to_owned(),
            scope: Scope::Group(GroupId(2)),
            kinds: KindSet::of(&[Kind::Image]),
            app: Some(AppId(1)),
            since: Some(5),
            until: Some(9),
            only: Vec::new(),
        };
        assert_eq!(parsed_from("cat", &base), Query { text: "cat".to_owned(), ..base.clone() });
        let query = parsed_from("type:code app:codex in:side since:2h", &base);
        assert_eq!(query.kinds, KindSet::of(&[Kind::Code]));
        assert_eq!(query.app, Some(AppId(3)));
        assert_eq!(query.scope, Scope::Group(GroupId(4)));
        assert_eq!((query.since, query.until), (Some(NOW - 2 * HOUR), None));
        assert_eq!(parsed_from("in:work is:pinned", &base).scope, Scope::Pinned);
        let query = parsed_from("since:never", &base);
        assert_eq!((query.since, query.until), (Some(5), Some(9)));
    }

    #[test]
    fn reads_points_in_time() {
        for (input, back) in
            [("since:12h", 12 * HOUR), ("since:7d", 7 * DAY), ("since:4W", 28 * DAY), ("since:0d", 0)]
        {
            assert_eq!(parsed(input).since, Some(NOW - back), "{input}");
        }
    }

    /// Holds in every time zone, on days with a clock change too.
    #[test]
    fn today_starts_at_local_midnight() {
        let today = parsed("since:today").since.unwrap();
        let yesterday = parsed("since:YESTERDAY").since.unwrap();
        assert!(today <= NOW && NOW - today <= 25 * HOUR);
        assert!((23 * HOUR..=25 * HOUR).contains(&(today - yesterday)));
        assert_eq!(midnight(today, 0), today);
        assert_eq!(midnight(today - 1, 0), yesterday);
        assert_eq!(parsed("since:to").since, Some(today));
    }

    fn found<'a>(text: &'a str, query: &str) -> Vec<&'a str> {
        matches(text, query).into_iter().map(|range| &text[range]).collect()
    }

    #[test]
    fn finds_every_word() {
        assert_eq!(matches("Hello world, hello", "HELLO"), [0..5, 13..18]);
        assert_eq!(matches("one two three", "three one"), [0..3, 8..13]);
        assert_eq!(matches("a b a", "a"), [0..1, 4..5]);
        assert!(matches("anything", "").is_empty());
        assert!(matches("anything", "   ").is_empty());
        assert!(matches("", "word").is_empty());
        assert!(matches("short", "much longer than the text").is_empty());
    }

    #[test]
    fn joins_overlapping_and_touching_matches() {
        assert_eq!(found("abcd", "abc bcd"), ["abcd"]);
        assert_eq!(found("abcd", "ab cd"), ["abcd"]);
        assert_eq!(found("aaaa", "a aa"), ["aaaa"]);
        assert_eq!(found("abcabc", "b abc"), ["abcabc"]);
    }

    #[test]
    fn positions_are_in_the_original_text() {
        assert_eq!(found("Bugün İSTANBUL'da güneş", "istanbul gunes"), ["İSTANBUL", "güneş"]);
        assert_eq!(found("👍🏽 Iğdır 日本語 ığdır", "igdir 本"), ["Iğdır", "本", "ığdır"]);
        // Letters whose lower case takes more or fewer bytes.
        assert_eq!(found("ȺȺ x \u{212a} y", "x k"), ["x", "\u{212a}"]);
        assert_eq!(found("ẞa ẞb", "b"), ["b"]);
    }

    #[test]
    fn combining_marks_belong_to_their_letter() {
        assert_eq!(found("cafe\u{301}s, cafés", "cafés"), ["cafe\u{301}s", "cafés"]);
        assert_eq!(found("cafe\u{301}", "cafe"), ["cafe\u{301}"]);
        assert_eq!(found("café", "cafe\u{301}"), ["café"]);
    }

    #[test]
    fn long_texts_are_no_problem() {
        let text = "ağaç ".repeat(50_000);
        let ranges = matches(&text, "agac");
        assert_eq!(ranges.len(), 50_000);
        assert_eq!(&text[ranges[49_999].clone()], "ağaç");
    }
}
