//! A clip as a file of its own, for saving it and for dropping it into a folder.

use std::sync::Arc;

use copyard_core::{ClipId, ClipRow, Format, Kind, t, time};
use copyard_platform::clock;

use super::words;
use crate::model::Model;

/// Longer names are cut.
const LONGEST: usize = 60;

pub struct File {
    pub name: String,
    pub data: Arc<[u8]>,
}

impl File {
    pub fn of(clip: ClipId, model: &Model) -> Option<File> {
        let detail = model.detail(clip)?;
        let row = &detail.row;
        let (data, ending) = match row.kind {
            Kind::Image => {
                let mut payloads = model.payloads(clip).ok()?.into_iter();
                (payloads.find(|payload| payload.format == Format::Png)?.data, "png")
            }
            Kind::Link if cfg!(windows) => (shortcut(&address(&detail.text)).into_bytes().into(), "url"),
            kind => (detail.text.as_bytes().into(), ending(kind, row.language.as_deref())),
        };
        Some(File { name: with_ending(stem(row), ending), data })
    }
}

/// A link that a browser understands. Links are recognised without their scheme too:
/// `example.com/page`.
pub fn address(link: &str) -> String {
    let link = link.trim();
    let has_scheme = link.contains("://") || link.starts_with("mailto:");
    if has_scheme { link.to_owned() } else { format!("https://{link}") }
}

/// The file Windows keeps a link in. It knows only the letters of the English alphabet.
fn shortcut(address: &str) -> String {
    let mut plain = String::with_capacity(address.len());
    for byte in address.bytes() {
        match byte {
            b' '..=b'~' => plain.push(char::from(byte)),
            _ => plain.push_str(&format!("%{byte:02X}")),
        }
    }
    format!("[InternetShortcut]\r\nURL={plain}\r\n")
}

/// The name without its ending: the one the user gave, or the first words.
fn stem(row: &ClipRow) -> String {
    let words = match (&row.title, row.kind) {
        (Some(title), _) => title.to_string(),
        // Its first words are the secret.
        _ if row.sensitive => String::new(),
        (None, Kind::Image) => {
            let offset = clock::utc_offset_minutes_at(row.copied_at);
            t!("Image {time}", time = time::file_stamp(row.copied_at, offset))
        }
        _ => words::words(row).head,
    };
    let name = safe(&words);
    if name.is_empty() { format!("Clip {}", row.id) } else { name }
}

/// Without the characters and names that file systems refuse.
fn safe(words: &str) -> String {
    let kept = words.chars().filter_map(|letter| match letter {
        '/' | '\\' | '|' => Some('-'),
        '<' | '>' | ':' | '"' | '?' | '*' => None,
        letter if letter.is_whitespace() => Some(' '),
        letter if letter.is_control() => None,
        letter => Some(letter),
    });
    let words = kept.collect::<String>();
    let name: String = words.split(' ').filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ");
    let name: String = name.chars().take(LONGEST).collect();
    let name = name.trim_matches([' ', '.']);
    if is_reserved(name) { format!("Clip {name}") } else { name.to_owned() }
}

/// Windows still keeps these for devices, whatever ending follows.
fn is_reserved(name: &str) -> bool {
    let start = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let numbered =
        |name: &str| start.strip_prefix(name).is_some_and(|rest| matches!(rest.as_bytes(), [b'0'..=b'9']));
    matches!(start.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT")
}

fn with_ending(stem: String, ending: &str) -> String {
    let has_it = stem
        .rsplit_once('.')
        .is_some_and(|(start, end)| !start.is_empty() && end.eq_ignore_ascii_case(ending));
    if has_it { stem } else { format!("{stem}.{ending}") }
}

fn ending(kind: Kind, language: Option<&str>) -> &'static str {
    match (kind, language) {
        (Kind::Code, Some("Rust")) => "rs",
        (Kind::Code, Some("Python")) => "py",
        (Kind::Code, Some("JavaScript")) => "js",
        (Kind::Code, Some("TypeScript")) => "ts",
        (Kind::Code, Some("JSON")) => "json",
        (Kind::Code, Some("HTML")) => "html",
        (Kind::Code, Some("CSS")) => "css",
        (Kind::Code, Some("SQL")) => "sql",
        (Kind::Code, Some("Shell")) => "sh",
        (Kind::Code, Some("YAML")) => "yml",
        (Kind::Code, Some("TOML")) => "toml",
        (Kind::Code, Some("XML")) => "xml",
        (Kind::Code, Some("C#")) => "cs",
        (Kind::Code, Some("C")) => "c",
        (Kind::Code, Some("C++")) => "cpp",
        (Kind::Code, Some("Java")) => "java",
        (Kind::Code, Some("Go")) => "go",
        (Kind::Code, Some("PHP")) => "php",
        (Kind::Code, Some("Kotlin")) => "kt",
        (Kind::Code, Some("Swift")) => "swift",
        (Kind::Code, Some("Markdown")) => "md",
        _ => "txt",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_become_file_names() {
        assert_eq!(safe("Q4: plan / draft?"), "Q4 plan - draft");
        assert_eq!(safe("Moda Cad. No: 14/3,\n Kadıköy"), "Moda Cad. No 14-3, Kadıköy");
        assert_eq!(safe("notes."), "notes");
        assert_eq!(safe("..."), "");
        assert_eq!(safe(&"ş".repeat(200)).chars().count(), LONGEST);
        // Cut after a space.
        assert_eq!(safe(&format!("{} b", "a".repeat(LONGEST - 1))), "a".repeat(LONGEST - 1));
    }

    #[test]
    fn names_of_devices_are_no_file_names() {
        for name in ["con", "NUL", "aux.h", "com1", "LPT9"] {
            assert_eq!(safe(name), format!("Clip {name}"));
        }
        for name in ["console", "com", "company", "com12", "nullable"] {
            assert_eq!(safe(name), name);
        }
    }

    #[test]
    fn an_ending_comes_once() {
        assert_eq!(with_ending("notes.TXT".into(), "txt"), "notes.TXT");
        assert_eq!(with_ending("v1.2".into(), "txt"), "v1.2.txt");
        assert_eq!(with_ending("txt".into(), "txt"), "txt.txt");
    }

    #[test]
    fn code_gets_its_own_ending() {
        assert_eq!(ending(Kind::Code, Some("Rust")), "rs");
        assert_eq!(ending(Kind::Code, None), "txt");
        assert_eq!(ending(Kind::Text, Some("Rust")), "txt");
    }

    #[test]
    fn a_link_becomes_a_shortcut() {
        assert_eq!(address(" example.com/a "), "https://example.com/a");
        assert_eq!(address("mailto:ada@example.com"), "mailto:ada@example.com");
        assert_eq!(
            shortcut("https://example.com/ş?a=1\r\nx"),
            "[InternetShortcut]\r\nURL=https://example.com/%C5%9F?a=1%0D%0Ax\r\n"
        );
    }
}
