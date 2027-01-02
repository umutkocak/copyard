//! How a clip looks on a card.
//!
//! A link to a pull request, a table and a phone number say different things at a glance, so
//! each gets a card of its own kind. What is on it comes from the clip alone: nothing is asked
//! for on the internet. The phone and the computer draw the same faces.

use serde::Serialize;

use crate::{
    Kind,
    classify::{self, parse_color},
    secrets::{self, Secret},
};

mod data;
mod links;

pub use links::Service;

/// Texts up to this many characters are shown large.
const SHORT: usize = 44;

/// Lines, entries and rows that are handed out. No card shows more.
const LINES: usize = 12;

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "face", rename_all = "snake_case")]
pub enum Face {
    /// A few words, or up to three emoji.
    Short {
        text: String,
    },
    Text {
        text: String,
    },
    /// A password, a key or a card number. Only the last digits of a card are told.
    Secret {
        card: bool,
        last: Option<String>,
    },
    Link(Link),
    Mail {
        name: String,
        host: String,
    },
    Phone {
        number: String,
    },
    /// `value` is how it was written. `css` has all eight digits.
    Color {
        value: String,
        css: String,
        opacity: u8,
        is_light: bool,
    },
    Code {
        language: Option<String>,
        lines: Vec<String>,
    },
    /// The lines that were added and removed, with how many of each there are.
    Diff {
        lines: Vec<String>,
        added: u32,
        removed: u32,
    },
    /// The entries of a JSON object.
    Entries {
        entries: Vec<(String, String)>,
    },
    /// The first row is the head of the table.
    Table {
        rows: Vec<Vec<String>>,
    },
    /// The points of a list to tick off.
    Tasks {
        tasks: Vec<(bool, String)>,
        done: u32,
        all: u32,
    },
    Image,
    Files {
        names: Vec<String>,
        more: u32,
    },
}

/// A link in words.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Link {
    pub service: Option<Service>,
    /// What stands small above the title: the owner of a repository.
    pub context: Option<String>,
    pub title: String,
    /// `PR #42`, or a time in a video.
    pub badge: Option<String>,
    pub host: String,
}

impl Face {
    /// `text` can be just the start of the text.
    pub fn of(kind: Kind, language: Option<&str>, is_secret: bool, text: &str) -> Face {
        let trimmed = text.trim();
        if is_secret {
            return secret(trimmed);
        }
        match kind {
            Kind::Image => Face::Image,
            Kind::Files => files(text),
            Kind::Link if !trimmed.contains(char::is_whitespace) => Face::Link(links::read(trimmed)),
            Kind::Email => match trimmed.strip_prefix("mailto:").unwrap_or(trimmed).split_once('@') {
                Some((name, host)) if !trimmed.contains(char::is_whitespace) => {
                    Face::Mail { name: name.to_owned(), host: host.to_owned() }
                }
                _ => written(text),
            },
            Kind::Phone => Face::Phone { number: trimmed.strip_prefix("tel:").unwrap_or(trimmed).to_owned() },
            Kind::Color => color(trimmed).unwrap_or_else(|| written(text)),
            Kind::Code => code(language, text),
            _ => data::entries(trimmed)
                .or_else(|| data::table(text))
                .or_else(|| tasks(text))
                .unwrap_or_else(|| written(text)),
        }
    }
}

fn written(text: &str) -> Face {
    let trimmed = text.trim();
    let is_short = trimmed.chars().nth(SHORT).is_none() && trimmed.lines().count() <= 2;
    match is_short {
        true => Face::Short { text: trimmed.to_owned() },
        false => Face::Text { text: text.trim_end().trim_start_matches(['\n', '\r']).to_owned() },
    }
}

fn secret(text: &str) -> Face {
    let card = secrets::detect(text) == Some(Secret::Card);
    let digits: Vec<char> = text.chars().filter(char::is_ascii_digit).collect();
    let last = card.then(|| digits[digits.len().saturating_sub(4)..].iter().collect());
    Face::Secret { card, last }
}

fn color(text: &str) -> Option<Face> {
    let color = parse_color(text)?;
    let light = 0.299 * f32::from(color.r) + 0.587 * f32::from(color.g) + 0.114 * f32::from(color.b);
    Some(Face::Color {
        value: text.to_owned(),
        css: format!("#{:02X}{:02X}{:02X}{:02X}", color.r, color.g, color.b, color.a),
        opacity: (f32::from(color.a) / 2.55).round() as u8,
        is_light: light > 160.,
    })
}

fn code(language: Option<&str>, text: &str) -> Face {
    if language == Some("JSON")
        && let Some(entries) = data::entries(text.trim())
    {
        return entries;
    }
    if let Some(diff) = diff(text) {
        return diff;
    }
    Face::Code { language: language.map(str::to_owned), lines: dedent(text) }
}

/// Lines without the spaces that all of them start with, and without blank ones at the start.
fn dedent(text: &str) -> Vec<String> {
    let lines = || text.lines().skip_while(|line| line.trim().is_empty());
    let indent = |line: &str| line.len() - line.trim_start_matches([' ', '\t']).len();
    // The first line often lost its indent when it was selected.
    let shared = lines().skip(1).filter(|line| !line.trim().is_empty()).map(indent).min().unwrap_or(0);
    lines()
        .take(LINES)
        .map(|line| line.get(shared.min(indent(line))..).unwrap_or(line).trim_end().replace('\t', "    "))
        .collect()
}

fn diff(text: &str) -> Option<Face> {
    let is_diff = text.starts_with("diff --git ")
        || text.lines().take(8).any(|line| line.starts_with("@@ -") && line.contains(" @@"));
    if !is_diff {
        return None;
    }
    let is_change =
        |line: &&str| line.starts_with(['+', '-']) && !line.starts_with("+++") && !line.starts_with("---");
    let changes: Vec<&str> = text.lines().filter(is_change).collect();
    let added = changes.iter().filter(|line| line.starts_with('+')).count() as u32;
    Some(Face::Diff {
        added,
        removed: changes.len() as u32 - added,
        lines: changes.iter().take(LINES).map(|line| line.trim_end().to_owned()).collect(),
    })
}

fn tasks(text: &str) -> Option<Face> {
    let mut tasks = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let point = line.trim_start().strip_prefix(['-', '*', '+'])?.trim_start();
        let (is_done, rest) = match point.get(..3)? {
            "[ ]" => (false, &point[3..]),
            "[x]" | "[X]" => (true, &point[3..]),
            _ => return None,
        };
        tasks.push((is_done, rest.trim().to_owned()));
    }
    if tasks.len() < 2 {
        return None;
    }
    let (done, all) = (tasks.iter().filter(|(done, _)| *done).count() as u32, tasks.len() as u32);
    tasks.truncate(LINES);
    Some(Face::Tasks { tasks, done, all })
}

fn files(paths: &str) -> Face {
    let names: Vec<&str> = paths
        .lines()
        .filter(|path| !path.trim().is_empty())
        .map(|path| path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(path))
        .collect();
    let more = names.len().saturating_sub(LINES) as u32;
    Face::Files { names: names.into_iter().take(LINES).map(str::to_owned).collect(), more }
}

/// The host of a link without `www.`.
fn host_of(link: &str) -> String {
    classify::link_host(link).unwrap_or_default().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face(text: &str) -> Face {
        let found = classify::classify(text);
        Face::of(found.kind, found.language, secrets::detect(text).is_some(), text)
    }

    #[test]
    fn short_and_long_texts() {
        assert_eq!(face(" Gate B7 \n"), Face::Short { text: "Gate B7".into() });
        assert_eq!(face("🌿"), Face::Short { text: "🌿".into() });
        let long = "The plane lands at nine, and then we take the train that leaves from below the hall.";
        assert_eq!(face(long), Face::Text { text: long.into() });
    }

    #[test]
    fn a_card_only_tells_its_last_digits() {
        let face = face("4242 4242 4242 4242");
        assert_eq!(face, Face::Secret { card: true, last: Some("4242".into()) });
        let key = Face::of(Kind::Text, None, true, "hT7#kQ9!xZ2pL");
        assert_eq!(key, Face::Secret { card: false, last: None });
        assert!(!serde_json::to_string(&key).unwrap().contains("hT7"));
    }

    #[test]
    fn colors_know_whether_they_are_light() {
        let Face::Color { value, css, opacity, is_light } = face("rgba(82, 157, 110, 0.4)") else { panic!() };
        assert_eq!((&*value, &*css, opacity), ("rgba(82, 157, 110, 0.4)", "#529D6E66", 40));
        assert!(!is_light);
        assert!(matches!(face("#FFF3C4"), Face::Color { is_light: true, opacity: 100, .. }));
    }

    #[test]
    fn mail_addresses_and_phone_numbers() {
        let mail = Face::Mail { name: "ada".into(), host: "example.org".into() };
        assert_eq!(face("ada@example.org"), mail);
        assert!(matches!(face("+90 212 555 01 23"), Face::Phone { .. }));
    }

    #[test]
    fn code_loses_the_indent_all_lines_have() {
        let text = "\nfn main() {\n        let a = 1;\n\n        if a == 1 {\n            run(a);\n        }";
        let lines = dedent(text);
        assert_eq!(lines[0], "fn main() {");
        assert_eq!(lines[1], "let a = 1;");
        assert_eq!(lines[4], "    run(a);");
    }

    #[test]
    fn a_diff_counts_its_lines() {
        let text =
            "diff --git a/a.rs b/a.rs\n--- a/a.rs\n+++ b/a.rs\n@@ -1,3 +1,4 @@\n one\n-two\n+three\n+four\n";
        let Some(Face::Diff { lines, added, removed }) = diff(text) else { panic!() };
        assert_eq!((added, removed), (2, 1));
        assert_eq!(lines, ["-two", "+three", "+four"]);
        assert_eq!(diff("- a list\n+ of things"), None);
    }

    #[test]
    fn a_list_to_tick_off() {
        let Some(Face::Tasks { tasks, done, all }) = tasks("- [x] passport\n- [ ] tickets\n\n* [ ] keys")
        else {
            panic!()
        };
        assert_eq!((done, all), (1, 3));
        assert_eq!(tasks[0], (true, "passport".into()));
        assert_eq!(super::tasks("- [x] passport"), None);
        assert_eq!(super::tasks("- [x] passport\nand a line"), None);
        assert_eq!(super::tasks("- é\n- ü"), None);
    }

    #[test]
    fn files_are_told_by_their_names() {
        let paths = "C:\\Users\\a\\plan.pdf\n/home/a/photos/";
        assert_eq!(files(paths), Face::Files { names: vec!["plan.pdf".into(), "photos".into()], more: 0 });
    }
}
