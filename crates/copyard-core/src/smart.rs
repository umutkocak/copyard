//! Automatic grouping: the user's own rules first, then a small learner that compares a
//! new clip with the clips the user filed by hand.
//!
//! It works without any download. An optional table of word vectors lets it also match by
//! meaning, and across Turkish and English.

mod encode;
mod evidence;
mod learner;
#[cfg(test)]
mod scenario;
mod similar;
mod vectors;
mod words;

use std::{borrow::Cow, cell::OnceCell, fmt, sync::Arc};

pub use encode::Piece;
pub use learner::Learner;
pub use similar::Meanings;
pub use vectors::{VectorsError, WordVectors};

use crate::{Condition, GroupId, Kind, Rule, classify::link_host, search::fold};
use words::{Words, is_accent};

/// Characters read per clip. As many as [`crate::Sample::text`] holds, so a clip teaches
/// the same thing now and after a restart.
const MAX_CHARS: usize = 2_000;

/// What the learner looks at. Cheap to build: about as fast as reading the text.
#[derive(Clone)]
pub struct Features {
    kind: Kind,
    app: Option<Arc<str>>,
    /// The page the clip was copied from and, for a link, the site it leads to.
    sites: Vec<Arc<str>>,
    words: Words,
}

impl Features {
    pub fn new(kind: Kind, text: &str, app: Option<&str>, source_url: Option<&str>) -> Features {
        let text = beginning(text);
        Features {
            kind,
            app: app.filter(|key| !key.is_empty()).map(Arc::from),
            sites: sites(kind, text, source_url),
            words: Words::read(&subject(kind, text), kind == Kind::Code),
        }
    }
}

impl fmt::Debug for Features {
    /// Never prints the words: clips can hold passwords and logs get shared.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Features({:?}, {} words)", self.kind, self.words.list().len())
    }
}

/// Why a group was suggested, in a form the interface can put into words.
#[derive(Clone, Debug, PartialEq)]
pub enum Reason {
    /// A rule the user wrote.
    Rule,
    /// Most clips from this app went there. Holds the app key.
    App(Arc<str>),
    /// Most clips from this site went there. Holds the host.
    Site(Arc<str>),
    /// It shares these words with clips in the group, strongest first, at most three.
    Words(Vec<Arc<str>>),
    /// Its meaning is close to the clips in the group.
    Meaning,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub group: GroupId,
    /// 0 to 1. Suggestions the learner is not sure enough about are not made at all.
    pub confidence: f32,
    pub reason: Reason,
}

/// The first group whose rule matches.
pub fn match_rules(
    rules: &[Rule],
    kind: Kind,
    text: &str,
    app: Option<&str>,
    source_url: Option<&str>,
) -> Option<GroupId> {
    let hosts = sites(kind, text, source_url);
    let whole = OnceCell::new();
    let matches = |when: &Condition| match when {
        Condition::App(key) => app == Some(key.as_str()),
        Condition::Site(site) => hosts.iter().any(|host| is_within(host, site)),
        Condition::Contains(part) => {
            let part = plain(part.trim());
            !part.is_empty() && whole.get_or_init(|| plain(text)).contains(&part)
        }
        Condition::Kind(wanted) => kind == *wanted,
    };
    rules.iter().find(|rule| matches(&rule.when)).map(|rule| rule.group)
}

/// Lower case without accents, also without those stored apart from their letter.
fn plain(text: &str) -> String {
    fold(text).chars().filter(|c| !is_accent(*c)).collect()
}

/// The hosts a clip has to do with: the page it was copied from and, when the clip is a
/// link, where that leads.
fn sites(kind: Kind, text: &str, source_url: Option<&str>) -> Vec<Arc<str>> {
    let page = source_url.and_then(link_host);
    let target = if kind == Kind::Link { link_host(text) } else { None };
    let mut hosts: Vec<Arc<str>> = Vec::new();
    for host in [page, target].into_iter().flatten().map(str::to_ascii_lowercase) {
        if !host.is_empty() && !hosts.iter().any(|known| **known == *host) {
            hosts.push(host.into());
        }
    }
    hosts
}

/// Whether `host` is the site the user named or one of its subdomains.
fn is_within(host: &str, site: &str) -> bool {
    let site = site.trim();
    let site = link_host(site).unwrap_or(site).trim_matches('.').to_ascii_lowercase();
    let parent = host.strip_suffix(site.as_str());
    !site.is_empty() && parent.is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

/// The part of a text that tells what a clip is about. The host of a link counts on its
/// own, and every path starts with the same folders.
fn subject(kind: Kind, text: &str) -> Cow<'_, str> {
    match kind {
        Kind::Color => Cow::Borrowed(""),
        Kind::Link => {
            let host = link_host(text).unwrap_or_default();
            Cow::Borrowed(text.split_once(host).map_or(text, |(_, rest)| rest))
        }
        Kind::Files => {
            let names: Vec<&str> = text.lines().map(folder_and_name).collect();
            Cow::Owned(names.join("\n"))
        }
        _ => Cow::Borrowed(text),
    }
}

/// The last two parts of a path.
fn folder_and_name(path: &str) -> &str {
    let separators = ['/', '\\'];
    let path = path.trim_end_matches(separators);
    path.rmatch_indices(separators).nth(1).map_or(path, |(at, _)| &path[at + 1..])
}

/// The first [`MAX_CHARS`] characters.
fn beginning(text: &str) -> &str {
    text.char_indices().nth(MAX_CHARS).map_or(text, |(end, _)| &text[..end])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(conditions: &[Condition]) -> Vec<Rule> {
        let rule = |(at, when): (usize, &Condition)| Rule {
            id: at as i64,
            group: GroupId(at as i64),
            when: when.clone(),
        };
        conditions.iter().enumerate().map(rule).collect()
    }

    fn matches(when: Condition, kind: Kind, text: &str, app: Option<&str>, url: Option<&str>) -> bool {
        match_rules(&rules(&[when]), kind, text, app, url).is_some()
    }

    fn contains(part: &str, text: &str) -> bool {
        matches(Condition::Contains(part.into()), Kind::Text, text, None, None)
    }

    fn from_site(site: &str, url: &str) -> bool {
        matches(Condition::Site(site.into()), Kind::Text, "text", None, Some(url))
    }

    #[test]
    fn the_first_rule_that_matches_wins() {
        let rules = rules(&[
            Condition::Contains("kargo".into()),
            Condition::Kind(Kind::Code),
            Condition::Contains("fatura".into()),
            Condition::Kind(Kind::Text),
        ]);
        let group = |kind, text| match_rules(&rules, kind, text, None, None);
        assert_eq!(group(Kind::Text, "Fatura ve kargo"), Some(GroupId(0)));
        assert_eq!(group(Kind::Text, "Fatura"), Some(GroupId(2)));
        assert_eq!(group(Kind::Code, "fatura"), Some(GroupId(1)));
        assert_eq!(group(Kind::Text, "başka"), Some(GroupId(3)));
        assert_eq!(group(Kind::Link, "başka"), None);
        assert_eq!(match_rules(&[], Kind::Text, "Fatura", None, None), None);
    }

    #[test]
    fn an_app_rule_needs_that_app() {
        let rule = || Condition::App(r"c:\apps\figma.exe".into());
        let from = |app| matches(rule(), Kind::Image, "", app, None);
        assert!(from(Some(r"c:\apps\figma.exe")));
        assert!(!from(Some(r"c:\apps\figma.exe.old")));
        assert!(!from(None));
    }

    #[test]
    fn a_site_rule_includes_subdomains() {
        assert!(from_site("github.com", "https://github.com/rust-lang/rust"));
        assert!(from_site("github.com", "https://www.github.com"));
        assert!(from_site("github.com", "https://gist.github.com/1"));
        assert!(!from_site("github.com", "https://notgithub.com"));
        assert!(!from_site("github.com", "https://github.com.example.org"));
        assert!(!from_site("gist.github.com", "https://github.com"));
        assert!(!from_site("github.com", "https://example.org/github.com"));
    }

    #[test]
    fn a_site_can_be_typed_like_an_address() {
        for site in ["GitHub.com", " github.com ", "www.github.com", "https://github.com/a?b", ".github.com"]
        {
            assert!(from_site(site, "https://GitHub.com/rust-lang"), "{site:?}");
        }
        for site in ["", " ", ".", "https://"] {
            assert!(!from_site(site, "https://github.com"), "{site:?}");
        }
    }

    #[test]
    fn a_site_rule_also_matches_a_link_to_the_site() {
        let link = "https://docs.github.com/en/actions";
        let rule = || Condition::Site("github.com".into());
        assert!(matches(rule(), Kind::Link, link, None, None));
        assert!(matches(rule(), Kind::Link, link, None, Some("https://mail.example.com")));
        assert!(!matches(rule(), Kind::Text, "see github.com", None, None));
    }

    #[test]
    fn a_text_rule_ignores_case_and_accents() {
        for text in ["IŞIK faturası", "ışık", "isik", "ISIK", "İŞİK", "gün ışığı ve ışık"] {
            assert!(contains("ışık", text), "{text}");
            assert!(contains("ISIK", text), "{text}");
        }
        assert!(contains("café", "CAFE\u{301} bar"));
        assert!(contains("cafe bar", "cafe\u{301} bar"));
        assert!(contains("sipariş no", "Sipariş No: 7"));
        assert!(contains(" kargo ", "Kargo"));
        assert!(!contains("sipariş no", "Sipariş\nNo"));
        assert!(!contains("fatura", ""));
    }

    #[test]
    fn an_empty_text_rule_never_matches() {
        for part in ["", " ", "\n\t", "\u{301}"] {
            assert!(!contains(part, "anything \u{301}"), "{part:?}");
        }
    }

    #[test]
    fn a_rule_reads_the_whole_text() {
        let text = "ş".repeat(1_000_000) + "fatura";
        assert!(contains("FATURA", &text));
    }

    #[test]
    fn a_link_is_about_its_site_and_its_path() {
        let link = "https://www.example.com/tarifler/mercimek-corbasi?utm_source=mail";
        let features = Features::new(Kind::Link, link, None, Some("https://Mail.Example.org/x"));
        assert_eq!(features.words.text(), "tarifler mercimek corbasi source mail");
        assert_eq!(features.sites, ["mail.example.org".into(), "example.com".into()]);
    }

    #[test]
    fn a_file_is_about_its_name_and_folder() {
        let words = |text| Features::new(Kind::Files, text, None, None).words.text().to_owned();
        let files = "C:\\Users\\ayse\\Belgeler\\Vergi\\beyanname.pdf\nC:\\Users\\ayse\\Belgeler\\Vergi\\";
        assert_eq!(words(files), "Vergi beyanname pdf Belgeler");
        assert_eq!(words("/home/ayse/Photos/holiday.jpg"), "Photos holiday jpg");
        assert_eq!(words("notes.txt"), "notes txt");
        assert_eq!(words("/"), "");
    }

    #[test]
    fn a_color_has_no_words() {
        assert_eq!(Features::new(Kind::Color, "#ff8800", None, None).words.text(), "");
    }

    #[test]
    fn features_never_print_what_was_copied() {
        let features = Features::new(Kind::Text, "secret", Some("notes.exe"), None);
        assert_eq!(format!("{features:?}"), "Features(Text, 1 words)");
    }
}
