//! The words around a clip: its headline, its body, and the line below them.

pub use copyard_core::words::{capitalized, count, thousands};
use copyard_core::{
    ClipRow, Kind, classify,
    face::{Face, Link},
    lang, t, time,
};

/// The two parts of a card's text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Words {
    pub head: String,
    pub body: String,
}

/// What a card shows of the content. The preview can hold a few lines; the first one
/// becomes the headline.
pub fn words(row: &ClipRow) -> Words {
    // A tab would jump to a stop that means nothing outside a table.
    let text = &row.preview.trim_end().replace('\t', if row.kind == Kind::Code { "    " } else { "   " });
    if row.sensitive {
        return Words { head: row.title.as_deref().unwrap_or(HIDDEN).into(), body: String::new() };
    }
    if let Some(title) = &row.title {
        let body = if row.kind == Kind::Image { "" } else { text };
        return Words { head: title.to_string(), body: body.to_owned() };
    }
    match row.kind {
        Kind::Link if !text.contains('\n') => link(text),
        Kind::Files => files(text),
        Kind::Image => Words::default(),
        Kind::Code => first_line(&dedent(text)),
        _ if !text.contains('\n') => first_sentence(text.trim_start()),
        _ => first_line(text),
    }
}

pub const HIDDEN: &str = "••••••••••••";

/// A link to a site Copyard knows says where it leads, with its address below: a repository and the
/// number of the pull request, or the title of a page in an encyclopedia.
fn link(text: &str) -> Words {
    let address = without_scheme(text).to_owned();
    match Face::of(Kind::Link, None, false, text) {
        Face::Link(Link { service: Some(_), context, title, badge, .. }) => {
            let place = context.map(|context| format!("{context} / ")).unwrap_or_default();
            let badge = badge.map(|badge| format!(" · {badge}")).unwrap_or_default();
            Words { head: format!("{place}{title}{badge}"), body: address }
        }
        _ => Words { head: address, body: String::new() },
    }
}

pub fn without_scheme(link: &str) -> &str {
    let link = link.split_once("://").map_or(link, |(_, rest)| rest);
    let link = link.strip_prefix("www.").unwrap_or(link);
    link.strip_suffix('/').unwrap_or(link)
}

fn first_line(text: &str) -> Words {
    let text = text.trim_start_matches(['\n', '\r']);
    let (head, body) = text.split_once('\n').unwrap_or((text, ""));
    let blank_lines = body.len() - body.trim_start_matches(['\n', '\r']).len();
    Words { head: head.trim().into(), body: body[blank_lines..].into() }
}

/// Splits a long line after its first sentence, so a paragraph gets a headline too.
fn first_sentence(text: &str) -> Words {
    const SHORT: usize = 52;
    const LONG: usize = 90;
    let whole = || Words { head: text.into(), body: String::new() };
    if text.chars().nth(SHORT).is_none() {
        return whole();
    }
    let ends = text.char_indices().take(LONG).skip(12).filter(|(_, c)| matches!(c, '.' | '?' | '!'));
    let mut cuts = ends.map(|(index, _)| index + 1);
    match cuts.find(|cut| text[*cut..].starts_with(' ')) {
        Some(cut) => Words { head: text[..cut].into(), body: text[cut..].trim_start().into() },
        None => whole(),
    }
}

/// Removes the spaces every line starts with, and empty lines.
fn dedent(code: &str) -> String {
    let lines = || code.lines().filter(|line| !line.trim().is_empty());
    let indent = |line: &str| line.len() - line.trim_start_matches([' ', '\t']).len();
    // The first line often lost its indent when it was selected.
    let shared = lines().skip(1).map(indent).min().unwrap_or(0);
    let cut = |line: &str| line[shared.min(indent(line))..].to_owned();
    lines().map(cut).collect::<Vec<_>>().join("\n")
}

fn files(paths: &str) -> Words {
    let mut names = paths.lines().map(file_name);
    let head = names.next().unwrap_or_default().to_owned();
    let others: Vec<_> = names.collect();
    let body = if others.is_empty() { folder(paths).to_owned() } else { others.join(", ") };
    Words { head, body }
}

/// What follows the headline when a clip has only one line.
pub fn tail(row: &ClipRow, words: &Words) -> String {
    const ENOUGH: usize = 90;
    match row.kind {
        _ if row.sensitive => t!("Password or key").into(),
        Kind::Files if row.files > 1 && row.title.is_none() => {
            t!("and {number} more", number = row.files - 1)
        }
        Kind::Files if row.title.is_none() => file_name(&words.body).to_owned(),
        Kind::Image => String::new(),
        _ => {
            let rest = words.body.split_whitespace().collect::<Vec<_>>().join(" ");
            rest.chars().take(ENOUGH).collect()
        }
    }
}

/// The last part of a path, for either kind of slash.
pub fn file_name(path: &str) -> &str {
    let path = path.trim_end_matches(['/', '\\']);
    path.rsplit(['/', '\\']).next().filter(|name| !name.is_empty()).unwrap_or(path)
}

pub fn folder(path: &str) -> &str {
    let path = path.trim_end_matches(['/', '\\']);
    path.rfind(['/', '\\']).map_or("", |end| &path[..end])
}

/// Facts about the content in a few words: `Rust · 14 lines`, `1280 × 720 · 412 KB`.
pub fn facts(row: &ClipRow) -> Vec<String> {
    if row.sensitive {
        return vec![t!("Looks like a password or key").into()];
    }
    match row.kind {
        Kind::Image => dimensions(row).into_iter().chain([time::bytes(row.size)]).collect(),
        Kind::Files if row.files == 1 => vec![t!("File").into()],
        Kind::Files => vec![count(row.files, "file")],
        Kind::Code => {
            let language = row.language.as_deref().unwrap_or(t!("Code")).to_owned();
            vec![language, count(row.lines, "line")]
        }
        Kind::Text if row.lines > 1 => vec![t!("Text").into(), count(row.lines, "line")],
        Kind::Text => vec![t!("Text").into(), count(row.chars, "character")],
        kind => vec![lang::text(kind.label()).into()],
    }
}

/// The site a clip was copied from. Not for links to that same site, and not for what is
/// hidden.
pub fn site(row: &ClipRow) -> Option<&str> {
    let site = row.site.as_deref().filter(|_| !row.sensitive)?;
    let links_there = row.kind == Kind::Link && classify::link_host(&row.preview) == Some(site);
    (!links_there).then_some(site)
}

pub fn dimensions(row: &ClipRow) -> Option<String> {
    row.image.map(|(width, height)| format!("{width} × {height}"))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use copyard_core::ClipId;

    use super::*;

    fn row(kind: Kind, preview: &str) -> ClipRow {
        ClipRow {
            id: ClipId(1),
            kind,
            title: None,
            preview: Arc::from(preview),
            app: None,
            group: None,
            pinned: false,
            copied_at: 0,
            used_at: 0,
            uses: 0,
            size: 0,
            chars: preview.chars().count() as u32,
            lines: preview.lines().count() as u32,
            image: None,
            files: if kind == Kind::Files { preview.lines().count() as u32 } else { 0 },
            language: None,
            rich: false,
            sensitive: false,
            has_note: false,
            site: None,
            device: None,
        }
    }

    fn parts(row: &ClipRow) -> (String, String, String) {
        let words = words(row);
        let tail = tail(row, &words);
        (words.head, words.body, tail)
    }

    #[test]
    fn first_line_is_the_headline() {
        assert_eq!(parts(&row(Kind::Text, "Hello")), ("Hello".into(), "".into(), "".into()));
        let lines = row(Kind::Text, " One\n\n  two\nthree\n");
        assert_eq!(parts(&lines), ("One".into(), "  two\nthree".into(), "two three".into()));
        assert_eq!(parts(&row(Kind::Text, "\n\nLate start")).0, "Late start");
    }

    #[test]
    fn a_long_line_is_split_after_its_first_sentence() {
        let quote = "Can you send the revised quote before Thursday? The client wants to compare it.";
        let (head, body, _) = parts(&row(Kind::Text, quote));
        assert_eq!(head, "Can you send the revised quote before Thursday?");
        assert_eq!(body, "The client wants to compare it.");
        // No sentence ends in a version number or a web address.
        let whole = "Version 1.2.3 of example.com needs the new certificates from the other server";
        assert_eq!(parts(&row(Kind::Text, whole)), (whole.into(), "".into(), "".into()));
        let short = "Yes. No.";
        assert_eq!(parts(&row(Kind::Text, short)).0, short);
    }

    #[test]
    fn a_link_does_not_name_its_own_site() {
        let from = |kind, preview| ClipRow { site: Some("github.com".into()), ..row(kind, preview) };
        assert_eq!(site(&from(Kind::Text, "Hello")), Some("github.com"));
        assert_eq!(site(&from(Kind::Link, "https://example.com/a")), Some("github.com"));
        assert_eq!(site(&from(Kind::Link, "https://www.github.com/a")), None);
        assert_eq!(site(&ClipRow { sensitive: true, ..from(Kind::Text, "x") }), None);
        assert_eq!(site(&row(Kind::Text, "Hello")), None);
    }

    #[test]
    fn code_moves_to_the_left_edge() {
        let code = row(Kind::Code, "fn main() {\n\n        let a = 1;\n            b();\n");
        assert_eq!(parts(&code).1, "let a = 1;\n    b();");
    }

    #[test]
    fn links_lose_what_nobody_reads() {
        let link = row(Kind::Link, "https://www.example.com/a/");
        assert_eq!(parts(&link).0, "example.com/a");
    }

    #[test]
    fn files_show_names_and_one_folder() {
        let one = row(Kind::Files, r"C:\Users\me\Q4 report.xlsx");
        assert_eq!(parts(&one), ("Q4 report.xlsx".into(), r"C:\Users\me".into(), "me".into()));
        let three = row(Kind::Files, "/home/me/a.txt\n/home/me/folder/\n/home/me/b.txt");
        assert_eq!(parts(&three), ("a.txt".into(), "folder, b.txt".into(), "and 2 more".into()));
    }

    #[test]
    fn secrets_never_reach_the_card() {
        let mut secret = row(Kind::Text, "hunter2hunter2");
        secret.sensitive = true;
        assert_eq!(parts(&secret), (HIDDEN.into(), "".into(), "Password or key".into()));
        assert!(!facts(&secret).join("").contains("hunter"));
    }

    #[test]
    fn numbers_are_grouped() {}
}
