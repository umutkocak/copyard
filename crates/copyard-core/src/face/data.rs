//! Tables and JSON, also when only their start is known.

use super::{Face, LINES};

/// Columns that are handed out.
const COLUMNS: usize = 6;

/// A value longer than this is cut.
const VALUE: usize = 80;

/// The entries of a JSON object, as far as they go. A list of objects shows its first one.
pub fn entries(text: &str) -> Option<Face> {
    let inner = text.strip_prefix('[').map_or(text, str::trim_start);
    let mut rest = inner.strip_prefix('{')?.trim_start();
    let mut entries = Vec::new();
    while entries.len() < LINES {
        let Some(key_end) = rest.strip_prefix('"').and_then(end_of_string) else { break };
        let key = &rest[1..=key_end];
        let Some(after) = rest[key_end + 2..].trim_start().strip_prefix(':') else { break };
        let after = after.trim_start();
        let length = value_length(after);
        let value = after[..length].trim_end();
        if value.is_empty() {
            break;
        }
        entries.push((unescape(key), shown(value)));
        match after[length..].trim_start().strip_prefix(',') {
            Some(more) => rest = more.trim_start(),
            None => break,
        }
    }
    (!entries.is_empty()).then_some(Face::Entries { entries })
}

/// Where the string ends whose first quotation mark was taken away.
fn end_of_string(text: &str) -> Option<usize> {
    let mut is_escaped = false;
    for (at, c) in text.char_indices() {
        match c {
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = true,
            '"' => return Some(at),
            _ => {}
        }
    }
    None
}

/// The length of a value, with everything inside of it. Up to the end if that is missing.
fn value_length(text: &str) -> usize {
    let (mut depth, mut is_string, mut is_escaped) = (0u32, false, false);
    for (at, c) in text.char_indices() {
        if is_string {
            match c {
                _ if is_escaped => is_escaped = false,
                '\\' => is_escaped = true,
                '"' => is_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => is_string = true,
            '{' | '[' => depth += 1,
            '}' | ']' if depth == 0 => return at,
            '}' | ']' => depth -= 1,
            ',' if depth == 0 => return at,
            _ => {}
        }
    }
    text.len()
}

/// A value in few words: a text without its marks, and what is inside of brackets by number.
fn shown(value: &str) -> String {
    if let Some(text) = value.strip_prefix('"') {
        let end = end_of_string(text).unwrap_or(text.len());
        return unescape(&text[..end]);
    }
    match value.chars().next() {
        Some('{') => "{…}".to_owned(),
        Some('[') => "[…]".to_owned(),
        _ => value.chars().take(VALUE).collect(),
    }
}

fn unescape(text: &str) -> String {
    let whole = serde_json::from_str::<String>(&format!("\"{text}\"")).unwrap_or_else(|_| text.to_owned());
    whole.chars().map(|c| if c.is_control() { ' ' } else { c }).take(VALUE).collect()
}

/// Rows from a spreadsheet, or a table in Markdown.
pub fn table(text: &str) -> Option<Face> {
    let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
    if lines.len() < 2 {
        return None;
    }
    // The last line may be cut in the middle, so it says nothing about the columns.
    let whole = if lines.len() > 2 { &lines[..lines.len() - 1] } else { &lines[..] };
    let tabs = whole[0].matches('\t').count();
    let rows: Vec<Vec<String>> = if tabs > 0 && whole.iter().all(|line| line.matches('\t').count() == tabs) {
        lines.iter().map(|line| line.split('\t').map(cell).collect()).collect()
    } else if whole.iter().all(|line| line.trim().starts_with('|')) && is_rule(lines[1]) {
        let cells = |line: &&str| line.trim().trim_matches('|').split('|').map(cell).collect();
        lines.iter().enumerate().filter(|(place, _)| *place != 1).map(|(_, line)| cells(line)).collect()
    } else {
        return None;
    };
    let rows = rows.into_iter().take(LINES).map(|row| row.into_iter().take(COLUMNS).collect()).collect();
    Some(Face::Table { rows })
}

fn cell(text: &str) -> String {
    text.trim().chars().take(VALUE).collect()
}

/// The line below the head of a table in Markdown.
fn is_rule(line: &str) -> bool {
    line.contains("--") && line.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(text: &str) -> Vec<(String, String)> {
        match entries(text) {
            Some(Face::Entries { entries }) => entries,
            _ => Vec::new(),
        }
    }

    fn rows(text: &str) -> Vec<Vec<String>> {
        match table(text) {
            Some(Face::Table { rows }) => rows,
            _ => Vec::new(),
        }
    }

    #[test]
    fn an_object_shows_its_entries() {
        let text =
            r#"{ "name": "B\u00fcro, \"A\"", "size": 60, "tags": ["a", "b"], "in": {"x": 1}, "ok": true }"#;
        let expected =
            [("name", "Büro, \"A\""), ("size", "60"), ("tags", "[…]"), ("in", "{…}"), ("ok", "true")];
        assert_eq!(told(text), expected.map(|(key, value)| (key.to_owned(), value.to_owned())));
        assert_eq!(told("[\n  {\"id\": 1},\n  {\"id\": 2}]"), [("id".to_owned(), "1".to_owned())]);
    }

    #[test]
    fn the_start_of_an_object_is_enough() {
        let text = r#"{"first": "one", "second": {"deep": [1, 2, "three"#;
        for end in 0..text.len() {
            let _ = entries(&text[..end]);
        }
        assert_eq!(told(&text[..22])[0], ("first".to_owned(), "one".to_owned()));
        assert_eq!(told(text).len(), 2);
        for other in ["{}", "[]", "{ \"", "{a: 1}", "[1, 2]", "{\"é", ""] {
            assert_eq!(entries(other), None, "{other}");
        }
    }

    #[test]
    fn cells_of_a_spreadsheet_are_a_table() {
        assert_eq!(
            rows("City\tDays\nLisbon\t4\nPorto\t2"),
            [["City", "Days"], ["Lisbon", "4"], ["Porto", "2"]]
        );
        // The last line was cut.
        assert_eq!(rows("a\tb\tc\n1\t2\t3\n4").len(), 3);
        for text in ["one\ttab", "a\tb\nno tab\nc\td", "plain\ntext"] {
            assert_eq!(table(text), None, "{text}");
        }
    }

    #[test]
    fn a_table_in_markdown_loses_its_rule() {
        assert_eq!(
            rows("| City | Days |\n| --- | ---: |\n| Lisbon | 4 |"),
            [["City", "Days"], ["Lisbon", "4"]]
        );
        assert_eq!(table("| a | b |\n| c | d |"), None);
    }
}
