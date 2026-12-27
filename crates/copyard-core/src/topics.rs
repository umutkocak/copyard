//! Groups that make themselves: what a clip is about, told from its words, the site and the app it is
//! from and its kind.
//!
//! A folder learns from what its owner puts into it, so on the first day there is nothing to learn from.
//! Topics are there from the first copy on. What Copyard knows of them is in `topics/topics.txt`, as plain
//! words in seven languages. Nothing is downloaded, and nothing leaves the computer.
//!
//! A clip that fits none of them well stays without a topic. A wrong group is worse than none.

use std::collections::{HashMap, HashSet};

use crate::{Kind, classify::link_host, mark, search::fold_without_marks};

/// What a clip can be about. The numbers are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Topic {
    Prompts = 1,
    Code = 2,
    Social = 3,
    Media = 4,
    Shopping = 5,
    Money = 6,
    Travel = 7,
    Food = 8,
    Work = 9,
    Learning = 10,
    Design = 11,
    Health = 12,
    Games = 13,
    Contacts = 14,
}

impl Topic {
    pub const ALL: [Topic; 14] = [
        Topic::Prompts,
        Topic::Code,
        Topic::Social,
        Topic::Media,
        Topic::Shopping,
        Topic::Money,
        Topic::Travel,
        Topic::Food,
        Topic::Work,
        Topic::Learning,
        Topic::Design,
        Topic::Health,
        Topic::Games,
        Topic::Contacts,
    ];

    pub fn from_u8(number: u8) -> Option<Topic> {
        Topic::ALL.into_iter().find(|topic| *topic as u8 == number)
    }

    /// The name in the interface, in English. [`text`](crate::lang::text) translates it.
    pub fn label(self) -> &'static str {
        match self {
            Topic::Prompts => mark!("AI prompts"),
            Topic::Code => mark!("Code | a group"),
            Topic::Social => mark!("Social media"),
            Topic::Media => mark!("Films and music"),
            Topic::Shopping => mark!("Shopping"),
            Topic::Money => mark!("Money"),
            Topic::Travel => mark!("Travel"),
            Topic::Food => mark!("Food and recipes"),
            Topic::Work => mark!("Work | a group"),
            Topic::Learning => mark!("Reading and study"),
            Topic::Design => mark!("Design"),
            Topic::Health => mark!("Health and sport"),
            Topic::Games => mark!("Games"),
            Topic::Contacts => mark!("Contacts"),
        }
    }

    /// The name in `topics.txt`.
    fn key(self) -> &'static str {
        match self {
            Topic::Prompts => "prompts",
            Topic::Code => "code",
            Topic::Social => "social",
            Topic::Media => "media",
            Topic::Shopping => "shopping",
            Topic::Money => "money",
            Topic::Travel => "travel",
            Topic::Food => "food",
            Topic::Work => "work",
            Topic::Learning => "learning",
            Topic::Design => "design",
            Topic::Health => "health",
            Topic::Games => "games",
            Topic::Contacts => "contacts",
        }
    }
}

/// What is known of a clip.
#[derive(Clone, Copy, Debug)]
pub struct About<'a> {
    pub kind: Kind,
    /// Its text or the words found in it, with its title and note.
    pub text: &'a str,
    /// The name of the app it was copied from.
    pub app: Option<&'a str>,
    /// The address of the page it was copied from.
    pub page: Option<&'a str>,
}

/// Only the beginning of a long text is read.
const READ: usize = 6_000;

/// The least a topic needs, and how much more than the next one.
const ENOUGH: f32 = 1.4;
const AHEAD: f32 = 1.25;

const STRONG: f32 = 2.;
const WORD: f32 = 1.;
const HINT: f32 = 0.35;
/// A text that begins by telling somebody what to write.
const ASKS: f32 = 1.7;

/// A link says what it is about itself. The page a text is from only makes a topic likely.
const LINK: f32 = 5.;
const PAGE: f32 = 1.7;
const APP: f32 = 1.2;

/// A text of this many words needs one clear word. In a longer one, some words of any topic come up.
const SHORT: f32 = 14.;

type Weights = Vec<(usize, f32)>;

/// What speaks for the topics. It takes two megabytes and is read in a moment, so nobody keeps it: it is
/// there while clips are looked at and gone again.
#[derive(Default)]
pub struct Knowledge {
    /// The hosts, each with the topics it speaks for.
    sites: HashMap<String, usize>,
    apps: Vec<(String, usize)>,
    words: HashMap<String, Weights>,
    /// Beginnings of words, and the length of the longest.
    beginnings: HashMap<String, Weights>,
    /// What people tell an AI to do: `summarize`. In Turkish it comes last.
    asks: HashSet<String>,
    /// By their first word: the others, and what they speak for.
    phrases: HashMap<String, Vec<(Vec<String>, usize, f32)>>,
}

fn read(file: &str) -> Knowledge {
    let mut knowledge = Knowledge::default();
    let mut topic = 0;
    for line in file.lines().filter(|line| !line.starts_with('#')) {
        if let Some(name) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) {
            topic = Topic::ALL.iter().position(|topic| topic.key() == name).unwrap_or(topic);
            continue;
        }
        let Some((list, entries)) = line.split_once(": ") else { continue };
        let entries = entries.split(',').map(|entry| fold_without_marks(entry.trim()));
        for entry in entries.filter(|entry| !entry.is_empty()) {
            let weight = match list {
                "sites" => {
                    knowledge.sites.entry(entry).or_insert(topic);
                    continue;
                }
                "apps" => {
                    knowledge.apps.push((entry, topic));
                    continue;
                }
                "asks" => {
                    knowledge.asks.insert(entry);
                    continue;
                }
                "strong" => STRONG,
                "words" => WORD,
                _ => HINT,
            };
            knowledge.add(&entry, topic, weight);
        }
    }
    knowledge
}

impl Knowledge {
    pub fn load() -> Knowledge {
        read(include_str!("topics/topics.txt"))
    }

    fn add(&mut self, entry: &str, topic: usize, weight: f32) {
        let mut parts: Vec<String> = pieces(entry).map(str::to_owned).collect();
        if parts.is_empty() {
            return;
        }
        if parts.len() > 1 {
            let first = parts.remove(0);
            return self.phrases.entry(first).or_default().push((parts, topic, weight));
        }
        // `tel:*` is the word with something behind the colon, not the beginning of another word.
        let is_beginning = entry.ends_with('*') && !entry.ends_with(":*");
        let list = if is_beginning { &mut self.beginnings } else { &mut self.words };
        let word = parts.remove(0);
        let weights = list.entry(word).or_default();
        match weights.iter_mut().find(|(other, _)| *other == topic) {
            Some((_, known)) => *known = known.max(weight),
            None => weights.push((topic, weight)),
        }
    }

    /// The topic a host speaks for, also for a part of the site such as `de.wikipedia.org`.
    fn site(&self, address: &str) -> Option<usize> {
        let address = fold_without_marks(address);
        let host = link_host(&address)?.to_owned();
        let place = address.split_once(&host).map(|(_, rest)| rest.split('?').next().unwrap_or_default());
        if let Some(first) = place.and_then(|place| place.split('/').nth(1)).filter(|first| !first.is_empty())
            && let Some(topic) = self.sites.get(&format!("{host}/{first}"))
        {
            return Some(*topic);
        }
        let host = host.split(':').next().unwrap_or_default();
        let mut rest = Some(host);
        while let Some(part) = rest {
            if let Some(topic) = self.sites.get(part) {
                return Some(*topic);
            }
            rest = part.split_once('.').map(|(_, rest)| rest).filter(|rest| rest.contains('.'));
        }
        None
    }
}

/// The words of a folded text. Signs stay where they belong to a word, as in `16:9` or `node.js`.
fn pieces(text: &str) -> impl Iterator<Item = &str> {
    let is_part = |c: char| c.is_alphanumeric() || matches!(c, '-' | '.' | ':' | '\'' | '+' | '_');
    let is_sign = |c: char| matches!(c, '€' | '$' | '₺' | '£' | '¥');
    text.split(move |c: char| !is_part(c) && !is_sign(c))
        .map(|word| word.trim_matches(['.', ':', '\'', '_', '+']))
        .filter(|word| !word.is_empty())
}

fn is_chinese(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c)
}

impl Knowledge {
    /// What a clip is about, if that is clear.
    pub fn topic(&self, about: &About<'_>) -> Option<Topic> {
        let scores = self.scores(about);
        let mut order: Vec<usize> = (0..scores.len()).collect();
        order.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));
        let (best, next) = (scores[order[0]], scores[order[1]]);
        (best >= ENOUGH && best >= AHEAD * next).then(|| Topic::ALL[order[0]])
    }

    fn scores(&self, about: &About<'_>) -> [f32; Topic::ALL.len()] {
        let knowledge = self;
        let mut scores = [0.; Topic::ALL.len()];
        let mut speak = |topic: Topic, weight: f32| scores[topic as usize - 1] += weight;
        match about.kind {
            Kind::Code => speak(Topic::Code, 4.),
            Kind::Color => speak(Topic::Design, 4.),
            Kind::Email | Kind::Phone => speak(Topic::Contacts, 4.),
            _ => {}
        }
        if about.kind == Kind::Link
            && let Some(topic) = knowledge.site(about.text)
        {
            scores[topic] += LINK;
        }
        if let Some(topic) = about.page.and_then(|page| knowledge.site(page)) {
            scores[topic] += PAGE;
        }
        if let Some(app) = about.app.map(fold_without_marks) {
            for (_, topic) in knowledge.apps.iter().filter(|(name, _)| app.contains(name.as_str())) {
                scores[*topic] += APP;
            }
        }

        let text = fold_without_marks(&about.text[..about.text.floor_char_boundary(READ)]);
        // The address of a link is full of words that say something, only not separated by spaces.
        let text = if about.kind == Kind::Link { text.replace(['-', '.', '_'], " ") } else { text };
        let mut said = [0.; Topic::ALL.len()];
        let mut known: HashSet<&str> = HashSet::new();
        let words: Vec<&str> = pieces(&text).collect();
        for (at, word) in words.iter().enumerate() {
            for (rest, topic, weight) in knowledge.phrases.get(*word).into_iter().flatten() {
                let follows = words[at + 1..].iter().take(rest.len()).eq(rest.iter());
                if follows && known.insert(rest.last().map_or(word, |last| last.as_str())) {
                    said[*topic] += weight;
                }
            }
            if !known.insert(word) {
                continue;
            }
            let mut hear = |weights: Option<&Weights>| {
                weights.into_iter().flatten().for_each(|(topic, weight)| said[*topic] += weight);
                weights.is_some()
            };
            if hear(knowledge.words.get(*word)) {
                continue;
            }
            // The longest beginning counts.
            let ends = word.char_indices().map(|(at, _)| at).skip(2).chain([word.len()]);
            let ends: Vec<usize> = ends.collect();
            let found = ends.iter().rev().any(|end| hear(knowledge.beginnings.get(&word[..*end])));
            if !found && word.chars().any(is_chinese) {
                // Chinese has no spaces between its words.
                let letters: Vec<usize> = word.char_indices().map(|(at, _)| at).chain([word.len()]).collect();
                for length in (1..=4).rev() {
                    for window in letters.windows(length + 1) {
                        let part = &word[window[0]..window[length]];
                        if knowledge.words.contains_key(part) && known.insert(part) {
                            hear(knowledge.words.get(part));
                        }
                    }
                }
            }
        }
        if asks(&text, &words, &knowledge.asks) {
            scores[Topic::Prompts as usize - 1] += ASKS;
        }
        look_at_shape(about, &text, &words, &mut scores);
        let count = known.len() as f32;
        let share = if count > SHORT { (SHORT / count).sqrt() } else { 1. };
        for (score, said) in scores.iter_mut().zip(said) {
            *score += said * share;
        }
        scores
    }
}

/// Whether somebody is told to write or explain something. One word alone is a button or a heading.
fn asks(text: &str, words: &[&str], asks: &HashSet<String>) -> bool {
    if words.len() < 5 {
        let is_short = words.iter().map(|word| word.chars().count()).sum::<usize>() < 14;
        if is_short || !text.chars().any(is_chinese) {
            return false;
        }
    }
    let is_one = |word: &str| asks.contains(word);
    let begins = words.iter().take(2).any(|word| is_one(word))
        || asks.iter().any(|ask| ask.chars().any(is_chinese) && text.trim_start().starts_with(ask.as_str()));
    let ends = || {
        let ends = text.split(['.', '!', ',', ';', '\n']).filter_map(|part| part.split_whitespace().last());
        ends.filter(|word| word.len() > 2).any(|word| asks.contains(&format!("~{word}")))
    };
    begins || ends()
}

/// What can be told without knowing any word: account numbers, hashtags, endings of files.
fn look_at_shape(about: &About<'_>, text: &str, words: &[&str], scores: &mut [f32; Topic::ALL.len()]) {
    let mut speak = |topic: Topic, weight: f32| scores[topic as usize - 1] += weight;
    if words.len() < 60 && text.lines().any(has_iban) {
        speak(Topic::Money, 3.);
    }
    let tags = text.split_whitespace().filter(|word| {
        let name = word.strip_prefix('#').or_else(|| word.strip_prefix('@')).unwrap_or_default();
        // `#2b5fd4` is a color, and `@types/node` a package.
        name.chars().count() > 2 && name.starts_with(char::is_alphabetic) && !name.contains(['/', '.', '('])
    });
    match (tags.count(), about.kind) {
        (0, _) | (_, Kind::Code) => {}
        (1, _) if words.len() > 1 => speak(Topic::Social, 0.6),
        (_, _) => speak(Topic::Social, 2.),
    }
    if about.kind == Kind::Files {
        let endings =
            text.lines().filter_map(|path| path.trim_end().rsplit_once('.')).map(|(_, ending)| ending);
        for ending in endings.take(20) {
            let topic = match ending {
                "mkv" | "mp3" | "flac" | "avi" | "srt" | "m4a" => Topic::Media,
                "rs" | "py" | "js" | "ts" | "tsx" | "java" | "cs" | "go" | "cpp" | "json" | "yml" | "log"
                | "sql" | "sh" | "ps1" => Topic::Code,
                "psd" | "fig" | "ai" | "svg" | "sketch" | "indd" | "xd" | "otf" | "ttf" | "blend" => {
                    Topic::Design
                }
                "pptx" | "xlsx" | "docx" | "key" | "numbers" | "ics" | "msg" => Topic::Work,
                "epub" | "mobi" => Topic::Learning,
                "gpx" | "kml" => Topic::Travel,
                _ => continue,
            };
            speak(topic, 1.6);
            break;
        }
    }
    let is_episode = |word: &&&str| {
        let digits = |part: &str| (1..=3).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit());
        let parts = word.strip_prefix('s').and_then(|word| word.split_once('e'));
        parts.is_some_and(|(season, episode)| digits(season) && digits(episode))
    };
    if words.iter().flat_map(|word| word.split('.')).any(|word| is_episode(&&word)) {
        speak(Topic::Media, 2.);
    }
    // A name with a number behind it is somebody to call.
    if about.kind == Kind::Text && (2..=14).contains(&words.len()) && has_phone(text) {
        speak(Topic::Contacts, 1.8);
    }
}

/// Two letters, two digits, and up to 30 more letters and digits, often in groups of four.
fn has_iban(line: &str) -> bool {
    let mut letters = line.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    if let Some((_, behind)) = letters.split_once(':') {
        letters = behind.to_owned();
    }
    let bytes = letters.as_bytes();
    (15..=34).contains(&bytes.len())
        && bytes[..2].iter().all(u8::is_ascii_lowercase)
        && bytes[2..4].iter().all(u8::is_ascii_digit)
        && bytes[4..].iter().all(u8::is_ascii_alphanumeric)
        && bytes.iter().filter(|byte| byte.is_ascii_digit()).count() > bytes.len() / 2
}

/// Nine to thirteen digits with nothing but spaces and the usual signs between them.
fn has_phone(text: &str) -> bool {
    text.split(|c: char| !(c.is_ascii_digit() || matches!(c, ' ' | '-' | '(' | ')' | '+' | '/'))).any(
        |part| {
            let part = part.trim();
            let digits = part.chars().filter(char::is_ascii_digit).count();
            (9..=13).contains(&digits) && part.starts_with(['0', '+', '(', '6', '5']) && part.contains(' ')
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(kind: Kind, text: &str) -> Option<Topic> {
        Knowledge::load().topic(&About { kind, text, app: None, page: None })
    }

    #[test]
    fn the_file_is_read() {
        let knowledge = Knowledge::load();
        for topic in Topic::ALL {
            let place = topic as usize - 1;
            let words = knowledge.words.values().flatten().filter(|(other, _)| *other == place).count();
            assert!(words > 20, "{topic:?} has {words} words");
            assert_eq!(Topic::from_u8(topic as u8), Some(topic));
        }
        assert_eq!(Topic::from_u8(0), None);
    }

    #[test]
    fn a_link_goes_by_its_site() {
        for (link, topic) in [
            ("https://github.com/umutkocak/copyard", Some(Topic::Code)),
            ("https://x.com/someone/status/2136754144606359872", Some(Topic::Social)),
            ("https://de.wikipedia.org/wiki/Zwischenablage", Some(Topic::Learning)),
            ("https://www.trendyol.com/marka/ayakkabi-p-123", Some(Topic::Shopping)),
            ("https://www.google.com/maps/place/Galata", Some(Topic::Travel)),
            ("https://example.com/a", None),
        ] {
            assert_eq!(found(Kind::Link, link), topic, "{link}");
        }
    }

    #[test]
    fn words_tell_in_every_language() {
        for (text, topic) in [
            (
                "Stylized 3D animated short, 15 seconds, 16:9, cinematic but soft, no text on screen.",
                Topic::Prompts,
            ),
            ("npm install --save-dev typescript", Topic::Code),
            ("2 yemek kaşığı un, 1 su bardağı süt, tuz", Topic::Food),
            ("Faturanın son ödeme tarihi 12 Ocak", Topic::Money),
            ("Kargonuz yola çıktı, sipariş 4821", Topic::Shopping),
            ("Der Flug geht um 9 Uhr vom Flughafen München", Topic::Travel),
            ("La reunión con el cliente es el jueves", Topic::Work),
            ("Prendre un comprimé après l'ordonnance du médecin", Topic::Health),
            ("明天的会议改到下午三点，请通知客户", Topic::Work),
        ] {
            assert_eq!(found(Kind::Text, text), Some(topic), "{text}");
        }
    }

    #[test]
    fn small_talk_has_no_topic() {
        for text in ["ok, see you tomorrow", "tamam yarın görüşürüz", "Danke dir!", "7291", "lorem ipsum", ""]
        {
            assert_eq!(found(Kind::Text, text), None, "{text}");
        }
    }

    #[test]
    fn a_word_that_comes_often_counts_once() {
        let knowledge = Knowledge::load();
        let one = knowledge.scores(&About { kind: Kind::Text, text: "invoice", app: None, page: None });
        let many = knowledge.scores(&About {
            kind: Kind::Text,
            text: "invoice invoice invoice",
            app: None,
            page: None,
        });
        assert_eq!(one, many);
    }
}
