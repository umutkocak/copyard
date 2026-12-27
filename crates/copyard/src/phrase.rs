//! What a search means, in words, such as `links from yesterday, copied in Chrome`. The panel and
//! the terminal say it alike.

use std::fmt;

use copyard_core::{
    Kind, KindSet, Query,
    lang::{self, inner},
    meaning::{Meaning, Sense},
    t,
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
            (Kind::Text, true) => t!("text"),
            (Kind::Text, false) => t!("texts"),
            (Kind::Link, true) => t!("link"),
            (Kind::Link, false) => t!("links"),
            (Kind::Email, true) => t!("email address"),
            (Kind::Email, false) => t!("email addresses"),
            (Kind::Phone, true) => t!("phone number"),
            (Kind::Phone, false) => t!("phone numbers"),
            (Kind::Color, true) => t!("color"),
            (Kind::Color, false) => t!("colors"),
            (Kind::Code, true) => t!("piece of code"),
            (Kind::Code, false) => t!("pieces of code"),
            (Kind::Image, true) => t!("image"),
            (Kind::Image, false) => t!("images"),
            (Kind::Files, true) => t!("clip with files"),
            (Kind::Files, false) => t!("files"),
        };
        // Every step puts the sentence so far into the next pattern, because languages order these
        // parts differently.
        let nouns: Vec<_> = self.kinds.iter().map(noun).collect();
        let mut what = match (nouns.is_empty(), self.is_one) {
            (true, true) => t!("clip").to_owned(),
            (true, false) => t!("clips").to_owned(),
            (false, true) => {
                let more = |one: String, other: &str| t!("{one} or {other}", one, other);
                nouns[1..].iter().fold(nouns[0].to_owned(), |one, other| more(one, other))
            }
            (false, false) => joined(&nouns),
        };
        if self.is_pinned {
            what = t!("pinned {clips}", clips = what);
        }
        if let Some(folder) = &self.folder {
            what = t!("{clips} in {folder}", clips = what, folder);
        }
        what = match (&self.time, &self.app) {
            (Some(time), Some(app)) => t!("{clips} from {time}, copied in {app}", clips = what, time, app),
            (Some(time), None) => t!("{clips} from {time}", clips = what, time),
            (None, Some(app)) => t!("{clips} from {app}", clips = what, app),
            (None, None) => what,
        };
        if self.is_here {
            what = t!("{clips} here", clips = what);
        }
        if !self.rest.is_empty() {
            what = t!("{clips} with {words}", clips = what, words = quoted(&self.rest));
        }
        f.write_str(&what)
    }
}

/// `Links`, `Links and emails`, `Links, emails and files`.
pub fn joined(names: &[&str]) -> String {
    let Some((first, others)) = names.split_first() else { return String::new() };
    let mut text = (*first).to_owned();
    for (index, name) in others.iter().enumerate() {
        let name = inner(name);
        text = match index + 1 == others.len() {
            true => t!("{names} and {last}", names = text, last = name),
            false => format!("{text}{}{name}", lang::comma()),
        };
    }
    text
}

/// Typed words, cut when they are long.
pub fn quoted(text: &str) -> String {
    match text.char_indices().nth(QUOTED) {
        Some((end, _)) => lang::quoted(&format!("{}…", text[..end].trim_end())),
        None => lang::quoted(text),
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
