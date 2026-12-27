//! Compares the files in `locales` with the texts in the code. What a file lacks is printed the way the
//! file wants it, so it only has to be translated:
//!
//! ```sh
//! cargo test --package copyard-core --test translations -- --nocapture
//! ```

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

use copyard_core::lang::{Entry, LANGUAGES};

/// The languages that are always complete. Others may lack what is new.
const COMPLETE: [&str; 6] = ["de", "es", "fr", "pt-BR", "tr", "zh-CN"];

/// A text in the code. A noun is one that comes after a number.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Found {
    key: String,
    is_noun: bool,
}

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_owned()
}

fn sources(folder: &Path, files: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

/// Reads the string literal `code` starts with, and returns it with what comes after it.
fn literal(code: &str) -> Option<(String, &str)> {
    let code = code.trim_start().strip_prefix('"')?;
    let mut text = String::new();
    let mut letters = code.char_indices();
    while let Some((at, letter)) = letters.next() {
        match letter {
            '"' => return Some((text, &code[at + 1..])),
            '\\' => match letters.next()?.1 {
                'n' => text.push('\n'),
                't' => text.push('\t'),
                'u' => {
                    let number: String =
                        letters.by_ref().map(|(_, c)| c).skip(1).take_while(|c| *c != '}').collect();
                    text.push(char::from_u32(u32::from_str_radix(&number, 16).ok()?)?);
                }
                // The text goes on where the next line begins to say something.
                '\n' | '\r' => {
                    let rest = letters.as_str();
                    let skipped = rest.len() - rest.trim_start().len();
                    while letters.as_str().len() > rest.len() - skipped {
                        letters.next();
                    }
                }
                other => text.push(other),
            },
            letter => text.push(letter),
        }
    }
    None
}

/// What is between the parentheses that were just opened.
fn arguments(code: &str) -> &str {
    let (mut depth, mut rest) = (1, code);
    while let Some(letter) = rest.chars().next() {
        if letter == '"' {
            let Some((_, after)) = literal(rest) else { break };
            rest = after;
            continue;
        }
        depth += match letter {
            '(' | '[' | '{' => 1,
            ')' | ']' | '}' => -1,
            _ => 0,
        };
        if depth == 0 {
            return &code[..code.len() - rest.len()];
        }
        rest = &rest[letter.len_utf8()..];
    }
    code
}

fn texts_in(code: &str) -> Vec<Found> {
    let mut found = Vec::new();
    for opening in ["t!(", "mark!("] {
        for (at, _) in code.match_indices(opening) {
            let is_whole = !code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_');
            let Some((text, rest)) = literal(&code[at + opening.len()..]).filter(|_| is_whole) else {
                continue;
            };
            let place = rest.trim_start().strip_prefix(',').map(str::trim_start);
            let place = place.and_then(|rest| literal(rest.strip_prefix("in ")?));
            let key = match place {
                Some((place, _)) => format!("{text} | {place}"),
                None => text,
            };
            found.push(Found { key, is_noun: false });
        }
    }
    for (at, _) in code.match_indices("tn!(") {
        let inside = arguments(&code[at + "tn!(".len()..]).trim_end().trim_end_matches(',');
        // One and many are the last two arguments, and the text for many is the name.
        let texts = inside.find('"').and_then(|quote| literal(&inside[quote..]));
        if let Some((many, "")) = texts.and_then(|(_, rest)| literal(rest.trim_start().strip_prefix(',')?)) {
            found.push(Found { key: many, is_noun: true });
        }
    }
    for (at, _) in code.match_indices("count(") {
        let is_whole = !code[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.');
        let inside = arguments(&code[at + "count(".len()..]).trim_end().trim_end_matches(',');
        // The noun is the last argument.
        let noun = inside.rfind(", \"").and_then(|comma| literal(&inside[comma + 1..]));
        if let Some((noun, "")) = noun.filter(|_| is_whole) {
            found.push(Found { key: format!("{{n}} {noun}"), is_noun: true });
        }
    }
    found
}

/// Everything the code says, in its order and once each.
fn texts() -> Vec<Found> {
    let mut files = Vec::new();
    for name in ["copyard-core", "copyard-platform", "copyard"] {
        sources(&crates().join(name).join("src"), &mut files);
    }
    let mut known = HashSet::new();
    let mut texts = Vec::new();
    for file in files.iter().filter(|file| !file.ends_with("copyard-core/src/lang.rs")) {
        let code = fs::read_to_string(file).unwrap().replace("\r\n", "\n");
        // The tests of a module are at its end, and the terminal speaks English.
        let is_terminal = file.components().any(|part| part.as_os_str() == "terminal");
        if is_terminal || file.ends_with("copyard/src/terminal.rs") {
            continue;
        }
        let code = code.split("#[cfg(test)]\nmod tests {").next().unwrap_or_default();
        let code: String =
            code.split_inclusive('\n').filter(|line| !line.trim_start().starts_with("//")).collect();
        texts.extend(texts_in(&code).into_iter().filter(|text| known.insert(text.clone())));
    }
    texts
}

fn places(text: &str) -> BTreeSet<&str> {
    let is_name = |name: &&str| !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_');
    text.split('{')
        .skip(1)
        .filter_map(|part| part.split_once('}').map(|(name, _)| name))
        .filter(is_name)
        .collect()
}

fn file(code: &str) -> String {
    fs::read_to_string(crates().join("copyard-core/locales").join(format!("{code}.json"))).unwrap()
}

#[test]
fn every_language_says_what_the_code_says() {
    let texts = texts();
    assert!(texts.len() > 10, "the texts were not found");
    let mut problems = Vec::new();
    for language in LANGUAGES.iter().filter(|language| language.code != "en") {
        let code = language.code;
        let entries: HashMap<String, Entry> = serde_json::from_str(&file(code)).unwrap();
        let known: HashSet<&str> = texts.iter().map(|text| text.key.as_str()).collect();
        for key in entries.keys().filter(|key| !known.contains(key.as_str())) {
            problems.push(format!("{code}: nothing in the code says “{key}”"));
        }
        let mut missing = Vec::new();
        for text in &texts {
            let forms: Vec<&str> = match entries.get(&text.key) {
                None => {
                    missing.push(text);
                    continue;
                }
                Some(Entry::Text(one)) => vec![one],
                Some(Entry::Counted { one, few, many, other }) => {
                    [one, few, many].into_iter().flatten().chain([other]).map(String::as_str).collect()
                }
            };
            for form in forms {
                if places(form) != places(&text.key) {
                    problems.push(format!("{code}: “{}” and “{form}” have different places", text.key));
                }
                if form.trim().is_empty() {
                    problems.push(format!("{code}: “{}” is empty", text.key));
                }
            }
        }
        if !missing.is_empty() {
            println!("\nMissing in locales/{code}.json, {} of {}:\n", missing.len(), texts.len());
            for text in &missing {
                println!("  {}: \"\",", serde_json::to_string(&text.key).unwrap());
            }
            if COMPLETE.contains(&code) {
                problems.push(format!("{code}: {} texts are missing, see above", missing.len()));
            }
        }
    }
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}

/// JSON would quietly take the last one.
#[test]
fn no_text_is_there_twice() {
    for language in LANGUAGES.iter().filter(|language| language.code != "en") {
        let text = file(language.code);
        let mut known = HashSet::new();
        for line in text.lines().filter(|line| line.starts_with("  \"")) {
            let (key, _) = literal(line).unwrap();
            assert!(known.insert(key.clone()), "{}: “{key}” is there twice", language.code);
        }
    }
}

#[test]
fn texts_are_found_in_code() {
    let code = r#"
        t!("One \"two\" three"), mark!("Four"), t!("{clips} go \
            on", clips = count(self.all(), "clip")), format!("not this"),
        t!(
            "Open", in "a button"
        ), start!("nor this"), items.count("nor", "that"), tn!(left(1), "in {n} day", "in {n} days")
    "#;
    let found: Vec<_> = texts_in(code).into_iter().map(|text| (text.key, text.is_noun)).collect();
    let expected = [
        ("One \"two\" three", false),
        ("{clips} go on", false),
        ("Open | a button", false),
        ("Four", false),
        ("in {n} days", true),
        ("{n} clip", true),
    ];
    assert_eq!(found, expected.map(|(key, is_noun)| (key.to_owned(), is_noun)));
}
