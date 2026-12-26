//! What a search means, in words, such as `links from yesterday, copied in Chrome`. The panel and
//! the terminal say it alike.

use std::fmt;

use copyard_core::{
    Kind, KindSet, Query,
    meaning::{Meaning, Sense},
};

/// Typed words in a sentence are cut after this many letters.
const QUOTED: usize = 32;

/// The parts of a sentence about clips.
#[derive(Default)]
pub struct Phrase {
    is_one: bool,
    is_pinned: bool,
    /// Whether only a part of the history is meant, the one that was chosen before.
    is_here: bool,
    kinds: KindSet,
    folder: Option<String>,
    time: Option<String>,
    app: Option<String>,
    rest: String,
}

impl Phrase {
    /// `base` is what was chosen before anything was typed. `name` tells the name of an app or a
    /// folder.
    pub fn new(meaning: &Meaning, is_one: bool, base: &Query, name: impl Fn(&Sense) -> String) -> Phrase {
        let mut phrase = Phrase { is_one, rest: meaning.rest.clone(), ..Phrase::default() };
        let (mut chosen, mut everything) = (base.clone(), Query::default());
        for sense in &meaning.senses {
            sense.narrow(&mut chosen);
            sense.narrow(&mut everything);
            match sense {
                Sense::Kinds(kinds) => phrase.kinds = *kinds,
                Sense::Time(span) => phrase.time = Some(span.in_words()),
                Sense::App(_) => phrase.app = Some(name(sense)),
                Sense::Folder(_) => phrase.folder = Some(name(sense)),
                Sense::Pinned => phrase.is_pinned = true,
            }
        }
        phrase.is_here = chosen != everything;
        phrase
    }
}

impl fmt::Display for Phrase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let noun = |kind: Kind| match (kind, self.is_one) {
            (Kind::Text, true) => "text",
            (Kind::Text, false) => "texts",
            (Kind::Link, true) => "link",
            (Kind::Link, false) => "links",
            (Kind::Email, true) => "email address",
            (Kind::Email, false) => "email addresses",
            (Kind::Phone, true) => "phone number",
            (Kind::Phone, false) => "phone numbers",
            (Kind::Color, true) => "color",
            (Kind::Color, false) => "colors",
            (Kind::Code, true) => "piece of code",
            (Kind::Code, false) => "pieces of code",
            (Kind::Image, true) => "image",
            (Kind::Image, false) => "images",
            (Kind::Files, true) => "clip with files",
            (Kind::Files, false) => "files",
        };
        if self.is_pinned {
            write!(f, "pinned ")?;
        }
        let nouns: Vec<_> = self.kinds.iter().map(noun).collect();
        match (nouns.is_empty(), self.is_one) {
            (true, true) => write!(f, "clip")?,
            (true, false) => write!(f, "clips")?,
            (false, true) => write!(f, "{}", nouns.join(" or "))?,
            (false, false) => write!(f, "{}", joined(&nouns))?,
        }
        if let Some(folder) = &self.folder {
            write!(f, " in {folder}")?;
        }
        match (&self.time, &self.app) {
            (Some(time), Some(app)) => write!(f, " from {time}, copied in {app}")?,
            (Some(from), None) | (None, Some(from)) => write!(f, " from {from}")?,
            (None, None) => {}
        }
        if self.is_here {
            write!(f, " here")?;
        }
        if !self.rest.is_empty() {
            write!(f, " with {}", quoted(&self.rest))?;
        }
        Ok(())
    }
}

/// `Links`, `Links and emails`, `Links, emails and files`.
pub fn joined(names: &[&str]) -> String {
    let mut text = String::new();
    for (index, name) in names.iter().enumerate() {
        match index {
            0 => text += name,
            _ => {
                text += if index + 1 == names.len() { " and " } else { ", " };
                text += &name.to_lowercase();
            }
        }
    }
    text
}

/// Typed words, cut when they are long.
pub fn quoted(text: &str) -> String {
    match text.char_indices().nth(QUOTED) {
        Some((end, _)) => format!("“{}…”", text[..end].trim_end()),
        None => format!("“{text}”"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sentences_read_well() {
        let links = KindSet::of(&[Kind::Link]);
        let yesterday = || Some("yesterday".to_owned());
        let some = |text: &str| Some(text.to_owned());
        let plain = Phrase::default;
        for (phrase, expected) in [
            (plain(), "clips"),
            (Phrase { kinds: links, time: yesterday(), ..plain() }, "links from yesterday"),
            (Phrase { kinds: links, time: yesterday(), is_one: true, ..plain() }, "link from yesterday"),
            (
                Phrase { kinds: KindSet::of(&[Kind::Image]), app: some("Slack"), ..plain() },
                "images from Slack",
            ),
            (
                Phrase { kinds: links, time: yesterday(), app: some("Chrome"), is_pinned: true, ..plain() },
                "pinned links from yesterday, copied in Chrome",
            ),
            (
                Phrase { folder: some("Work"), time: some("last week"), rest: "invoice".into(), ..plain() },
                "clips in Work from last week with “invoice”",
            ),
            (
                Phrase { kinds: KindSet::of(&[Kind::Link, Kind::Email]), ..plain() },
                "links and email addresses",
            ),
            (
                Phrase { kinds: links, time: yesterday(), is_here: true, rest: "ab".into(), ..plain() },
                "links from yesterday here with “ab”",
            ),
            (Phrase { is_one: true, is_pinned: true, ..plain() }, "pinned clip"),
        ] {
            assert_eq!(phrase.to_string(), expected);
        }
        assert_eq!(joined(&["Links", "Emails", "Files"]), "Links, emails and files");
        assert_eq!(quoted("short"), "“short”");
        assert_eq!(quoted(&"ş ".repeat(40)), format!("“{}ş…”", "ş ".repeat(15)));
    }
}
