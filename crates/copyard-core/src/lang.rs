//! The language of the interface.
//!
//! The code says everything in English, inside of [`t!`](crate::t). For every other language a file in
//! `locales` says what it is there. A text that is missing in the file stays English, so a language can
//! grow bit by bit. `tests/translations.rs` compares the files with the code.
//!
//! What programs read stays English: the terminal, the MCP server, the log and exported files. They
//! never call [`choose`].

use std::{
    cell::Cell,
    collections::HashMap,
    fmt::Display,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
};

use serde::Deserialize;

/// The form a noun takes after a number, by the names Unicode has for them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plural {
    One,
    Few,
    Many,
    Other,
}

/// A language Copyard speaks.
#[derive(Debug)]
pub struct Language {
    /// As in `settings.json` and in the name of the file.
    pub code: &'static str,
    /// What people who speak it call it.
    pub name: &'static str,
    /// Between the whole and its tenths.
    decimal: &'static str,
    /// Between the thousands.
    group: &'static str,
    /// Around words that somebody has typed.
    quotes: (&'static str, &'static str),
    /// Between the names of a list.
    comma: &'static str,
    plural: fn(u32) -> Plural,
    /// How a name changes in the middle of a sentence.
    inner: fn(&str) -> String,
    /// The texts, as JSON. English needs none.
    file: &'static str,
}

pub static LANGUAGES: [Language; 7] = [
    Language {
        code: "en",
        name: "English",
        decimal: ".",
        group: ",",
        quotes: ("“", "”"),
        comma: ", ",
        plural: one_or_other,
        inner: |text| text.to_lowercase(),
        file: "{}",
    },
    Language {
        code: "de",
        name: "Deutsch",
        decimal: ",",
        group: ".",
        quotes: ("„", "“"),
        comma: ", ",
        plural: one_or_other,
        // Nouns keep their capital.
        inner: |text| text.to_owned(),
        file: include_str!("../locales/de.json"),
    },
    Language {
        code: "es",
        name: "Español",
        decimal: ",",
        group: ".",
        quotes: ("“", "”"),
        comma: ", ",
        plural: one_or_other,
        inner: |text| text.to_lowercase(),
        file: include_str!("../locales/es.json"),
    },
    Language {
        code: "fr",
        name: "Français",
        decimal: ",",
        group: "\u{202f}",
        quotes: ("«\u{a0}", "\u{a0}»"),
        comma: ", ",
        plural: up_to_one,
        inner: |text| text.to_lowercase(),
        file: include_str!("../locales/fr.json"),
    },
    Language {
        code: "pt-BR",
        name: "Português (Brasil)",
        decimal: ",",
        group: ".",
        quotes: ("“", "”"),
        comma: ", ",
        plural: up_to_one,
        inner: |text| text.to_lowercase(),
        file: include_str!("../locales/pt-BR.json"),
    },
    Language {
        code: "tr",
        name: "Türkçe",
        decimal: ",",
        group: ".",
        quotes: ("“", "”"),
        comma: ", ",
        plural: one_or_other,
        inner: |text| text.replace('I', "ı").replace('İ', "i").to_lowercase(),
        file: include_str!("../locales/tr.json"),
    },
    Language {
        code: "zh-CN",
        name: "简体中文",
        decimal: ".",
        group: ",",
        quotes: ("“", "”"),
        comma: "、",
        plural: |_| Plural::Other,
        inner: |text| text.to_owned(),
        file: include_str!("../locales/zh-CN.json"),
    },
];

fn one_or_other(number: u32) -> Plural {
    if number == 1 { Plural::One } else { Plural::Other }
}

/// French and Portuguese say “0 clip”.
fn up_to_one(number: u32) -> Plural {
    if number < 2 { Plural::One } else { Plural::Other }
}

/// What a file says for one English text.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Entry {
    Text(String),
    /// After a number, such as `{n} clip`.
    Counted {
        one: Option<String>,
        few: Option<String>,
        many: Option<String>,
        other: String,
    },
}

impl Entry {
    fn counted(&self, plural: Plural) -> &str {
        match self {
            Entry::Text(text) => text,
            Entry::Counted { one, few, many, other } => {
                let form = match plural {
                    Plural::One => one,
                    Plural::Few => few,
                    Plural::Many => many,
                    Plural::Other => &None,
                };
                form.as_deref().unwrap_or(other)
            }
        }
    }
}

static TABLES: [OnceLock<HashMap<String, Entry>>; LANGUAGES.len()] =
    [const { OnceLock::new() }; LANGUAGES.len()];

/// The place of the chosen language in [`LANGUAGES`].
static CHOSEN: AtomicUsize = AtomicUsize::new(0);

thread_local! {
    static HERE: Cell<Option<usize>> = const { Cell::new(None) };
}

fn current() -> usize {
    HERE.get().unwrap_or_else(|| CHOSEN.load(Ordering::Relaxed))
}

/// The language that is spoken at the moment.
pub fn language() -> &'static Language {
    &LANGUAGES[current()]
}

fn table(language: usize) -> &'static HashMap<String, Entry> {
    // A test reads every file, so a broken one does not get this far.
    TABLES[language].get_or_init(|| serde_json::from_str(LANGUAGES[language].file).unwrap_or_default())
}

/// Changes the language of the whole program. `wanted` is the code from the settings, and empty for the
/// first of the languages of the system that Copyard speaks. Returns whether that changed anything.
pub fn choose(wanted: &str, of_system: &[String]) -> bool {
    let chosen = find(wanted).or_else(|| of_system.iter().find_map(|tag| find(tag))).unwrap_or(0);
    CHOSEN.swap(chosen, Ordering::Relaxed) != chosen
}

/// The language for a name such as `tr`, `tr-TR` or `tr_TR.UTF-8`.
fn find(tag: &str) -> Option<usize> {
    let mut parts = tag.split(['-', '_', '.', '@']);
    let first = parts.next()?;
    // Copyard writes the simplified signs, which people in Taiwan and Hong Kong do not use.
    if parts.any(|part| ["Hant", "TW", "HK", "MO"].iter().any(|other| part.eq_ignore_ascii_case(other))) {
        return None;
    }
    LANGUAGES.iter().position(|language| {
        language.code.split('-').next().is_some_and(|own| own.eq_ignore_ascii_case(first))
    })
}

/// Runs something in another language, on this thread only.
pub fn within<R>(code: &str, run: impl FnOnce() -> R) -> R {
    /// Goes back also when `run` panics.
    struct Back(Option<usize>);
    impl Drop for Back {
        fn drop(&mut self) {
            HERE.set(self.0);
        }
    }
    let _back = Back(HERE.replace(Some(find(code).unwrap_or(0))));
    run()
}

/// What `english` is in the chosen language. For texts that a constant holds; [`mark!`](crate::mark)
/// tells the tests about them. Everywhere else, [`t!`](crate::t) is shorter.
///
/// A word that is said in different ways in different places is there as `word | place`.
pub fn text(english: &'static str) -> &'static str {
    match table(current()).get(english) {
        Some(entry) => entry.counted(Plural::Other),
        None => match english.split_once(" | ") {
            Some((word, _)) => text(word),
            None => english,
        },
    }
}

/// The text for a number of things. `many` is also its name in the file, and `{n}` the number in it.
pub fn counted(number: u32, one: &'static str, many: &'static str) -> String {
    let pattern = match table(current()).get(many) {
        Some(entry) => entry.counted((language().plural)(number)),
        None if number == 1 => one,
        None => many,
    };
    fill(pattern, &[("n", &thousands(number))])
}

/// Puts the values into their places, such as `{name}`. What is in a value is never read as a place.
pub fn fill(pattern: &str, values: &[(&str, &dyn Display)]) -> String {
    let mut filled = String::with_capacity(pattern.len() + 16 * values.len());
    let mut rest = pattern;
    while let Some(start) = rest.find('{') {
        filled += &rest[..start];
        rest = &rest[start..];
        let place = rest.find('}').map(|end| (&rest[1..end], end + 1));
        let value = place.and_then(|(name, end)| {
            values.iter().find(|(other, _)| *other == name).map(|(_, value)| (value, end))
        });
        match value {
            Some((value, end)) => {
                filled += &value.to_string();
                rest = &rest[end..];
            }
            None => {
                filled.push('{');
                rest = &rest[1..];
            }
        }
    }
    filled + rest
}

/// `1 line`, `1,204 lines`. The file has the noun as `{n} line`.
pub fn count(number: u32, noun: &str) -> String {
    let language = language();
    let written = thousands(number);
    let pattern = match table(current()).get(&format!("{{n}} {noun}")) {
        Some(entry) => entry.counted((language.plural)(number)).to_owned(),
        None if number == 1 => format!("{{n}} {noun}"),
        None => format!("{{n}} {noun}s"),
    };
    fill(&pattern, &[("n", &written)])
}

pub fn thousands(number: u32) -> String {
    let digits = number.to_string();
    let mut text = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text += language().group;
        }
        text.push(digit);
    }
    text
}

/// A number with one digit behind the point, such as `4.2`.
pub fn tenths(number: f64) -> String {
    format!("{number:.1}").replace('.', language().decimal)
}

/// The same with two digits, such as `0.12`.
pub fn hundredths(number: f64) -> String {
    format!("{number:.2}").replace('.', language().decimal)
}

/// Words that somebody has typed, in the quotes of the language.
pub fn quoted(words: &str) -> String {
    let (before, behind) = language().quotes;
    format!("{before}{words}{behind}")
}

/// What stands between the names of a list.
pub fn comma() -> &'static str {
    language().comma
}

/// A name the way it is written in the middle of a sentence: `links` for `Links`. Not every language
/// writes it small there.
pub fn inner(name: &str) -> String {
    (language().inner)(name)
}

/// The words with a small letter at the start, for the middle of a sentence.
pub fn uncapitalized(words: &str) -> String {
    let mut letters = words.chars();
    let Some(first) = letters.next() else { return String::new() };
    let first = match (first, language().code) {
        ('I', "tr") => "ı".to_owned(),
        ('İ', "tr") => "i".to_owned(),
        _ => first.to_lowercase().to_string(),
    };
    first + letters.as_str()
}

/// The words with a capital at the start.
pub fn capitalized(words: &str) -> String {
    let mut letters = words.chars();
    let Some(first) = letters.next() else { return String::new() };
    // The large i of Turkish keeps its dot, and `to_uppercase` does not know that.
    let first = match (first, language().code) {
        ('i', "tr") => "İ".to_owned(),
        _ => first.to_uppercase().to_string(),
    };
    first + letters.as_str()
}

/// A text of the interface in the language of the user.
///
/// ```
/// # use copyard_core::t;
/// assert_eq!(t!("Clear history"), "Clear history");
/// let clips = 3;
/// assert_eq!(t!("Deleted {clips}", clips), "Deleted 3");
/// assert_eq!(t!("{day} at {time}", day = "Monday", time = "14:36"), "Monday at 14:36");
/// // The same English word in different places, for languages that have two for it.
/// assert_eq!(t!("Open", in "a button"), "Open");
/// ```
#[macro_export]
macro_rules! t {
    ($text:literal) => {
        $crate::lang::text($text)
    };
    ($text:literal, in $place:literal) => {
        $crate::lang::text(concat!($text, " | ", $place))
    };
    ($text:literal, $($name:ident $(= $value:expr)?),+ $(,)?) => {
        $crate::lang::fill(
            $crate::lang::text($text),
            &[$((stringify!($name), &$crate::t!(@value $name $(= $value)?) as &dyn ::std::fmt::Display)),+],
        )
    };
    (@value $name:ident = $value:expr) => { $value };
    (@value $name:ident) => { $name };
}

/// A text about a number of things, with `{n}` for the number.
///
/// ```
/// # use copyard_core::tn;
/// assert_eq!(tn!(1, "in {n} minute", "in {n} minutes"), "in 1 minute");
/// assert_eq!(tn!(41, "in {n} minute", "in {n} minutes"), "in 41 minutes");
/// ```
#[macro_export]
macro_rules! tn {
    ($number:expr, $one:literal, $many:literal $(,)?) => {
        $crate::lang::counted($number, $one, $many)
    };
}

/// Marks a text in a constant for translation. [`text`] translates it where it is shown.
#[macro_export]
macro_rules! mark {
    ($text:literal) => {
        $text
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_needs_no_file() {
        assert_eq!(t!("Clear history"), "Clear history");
        assert_eq!(count(1, "line"), "1 line");
        assert_eq!(count(1_204, "line"), "1,204 lines");
        assert_eq!(tenths(4.25), "4.2");
        assert_eq!(inner("Links"), "links");
    }

    #[test]
    fn turkish_has_its_own_numbers_and_letters() {
        within("tr", || {
            assert_eq!(count(1, "clip"), "1 klip");
            assert_eq!(count(1_204, "clip"), "1.204 klip");
            assert_eq!(tenths(4.25), "4,2");
            assert_eq!(inner("Işık İzi"), "ışık izi");
            assert_eq!(capitalized("içe aktar"), "İçe aktar");
            assert_eq!(capitalized("ılık"), "Ilık");
        });
        assert_eq!(within("de", || quoted("Rechnung")), "„Rechnung“");
        assert_eq!(count(2, "clip"), "2 clips");
    }

    #[test]
    fn what_is_missing_stays_english() {
        within("tr", || assert_eq!(text("Nobody translated this"), "Nobody translated this"));
    }

    #[test]
    fn values_are_never_read_as_places() {
        let filled = |pattern, values: &[(&str, &dyn Display)]| fill(pattern, values);
        assert_eq!(filled("{a} and {b}", &[("a", &"{b}"), ("b", &2)]), "{b} and 2");
        assert_eq!(filled("{b}, {a}", &[("a", &1), ("b", &2)]), "2, 1");
        assert_eq!(filled("{unknown} { {a", &[("a", &1)]), "{unknown} { {a");
    }

    #[test]
    fn the_system_decides_until_the_user_does() {
        let found = |tag| find(tag).map(|index| LANGUAGES[index].code);
        assert_eq!(found("tr-TR"), Some("tr"));
        assert_eq!(found("tr_TR.UTF-8"), Some("tr"));
        assert_eq!(found("EN"), Some("en"));
        assert_eq!(found("pt-PT"), Some("pt-BR"));
        assert_eq!((found("zh-Hans-CN"), found("zh_CN.UTF-8")), (Some("zh-CN"), Some("zh-CN")));
        assert_eq!((found("zh-Hant-TW"), found("zh-HK")), (None, None));
        for unknown in ["", "C", "xx-XX", "trk"] {
            assert_eq!(found(unknown), None, "{unknown}");
        }
    }

    #[test]
    fn the_language_before_comes_back() {
        within("tr", || {
            within("en", || assert_eq!(language().code, "en"));
            assert_eq!(language().code, "tr");
        });
        let _ = std::panic::catch_unwind(|| within("tr", || panic!("on purpose")));
        assert_eq!(language().code, "en");
    }
}
