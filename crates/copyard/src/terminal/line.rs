//! Text for one line of a terminal.

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Makes one line of a text that anyone could have copied. Control characters go, because
/// a terminal would obey them, and so do marks that turn the direction of the text around.
pub fn one_line(text: &str) -> String {
    let is_order = |c: char| c.is_control() || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let text: String = text.chars().filter(|c| c.is_whitespace() || !is_order(*c)).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn width(text: &str) -> usize {
    text.width()
}

/// Cuts a text to `columns`, with an ellipsis where something is missing.
pub fn cut(text: &str, columns: usize) -> String {
    if text.width() <= columns {
        return text.to_owned();
    }
    let mut left = columns.saturating_sub(1);
    let mut cut = String::new();
    for c in text.chars() {
        let needed = c.width().unwrap_or(0);
        if needed > left {
            break;
        }
        left -= needed;
        cut.push(c);
    }
    let mut cut = cut.trim_end().to_owned();
    if columns > 0 {
        cut.push('…');
    }
    cut
}

/// Spaces that fill `text` up to `columns`.
pub fn fill(text: &str, columns: usize) -> String {
    " ".repeat(columns.saturating_sub(text.width()))
}

/// A value for a filter of the search field, which ends at a space without quotes.
pub fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('"', ""))
}

/// The words of a search as one text. A shell takes the quotes out of `in:"Work notes"`,
/// and the filter needs them.
pub fn search_text(words: &[String]) -> String {
    let word = |word: &String| match word.split_once(':') {
        Some((name, value))
            if ["type", "app", "in", "is", "since"].contains(&name.to_lowercase().as_str())
                && value.contains(char::is_whitespace)
                && !value.starts_with('"') =>
        {
            format!("{name}:{}", quoted(value))
        }
        _ => word.clone(),
    };
    words.iter().map(word).collect::<Vec<_>>().join(" ")
}

/// JSON in plain ASCII, which survives every code page between two programs.
pub fn ascii_json(json: &str) -> String {
    let mut ascii = String::with_capacity(json.len());
    for c in json.chars() {
        if c.is_ascii() {
            ascii.push(c);
        } else {
            let mut units = [0; 2];
            for unit in c.encode_utf16(&mut units) {
                ascii += &format!("\\u{unit:04x}");
            }
        }
    }
    ascii
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copied_text_cannot_command_the_terminal() {
        assert_eq!(
            one_line("  one\r\n\ttwo\u{1b}[31m red\u{7}\u{202e}abc \u{9b}2J"),
            "one two[31m redabc 2J"
        );
        assert_eq!(one_line("\n \n"), "");
    }

    #[test]
    fn wide_letters_take_two_columns() {
        assert_eq!(cut("harbour", 7), "harbour");
        assert_eq!(cut("harbour", 5), "harb…");
        assert_eq!(cut("a bcd", 3), "a…");
        assert_eq!(cut("日本語", 5), "日本…");
        assert_eq!(cut("日本語", 4), "日…");
        assert_eq!((cut("abc", 1), cut("abc", 0)), ("…".to_owned(), String::new()));
        assert_eq!(fill("日本", 6).len(), 2);
    }

    #[test]
    fn filters_get_their_quotes_back() {
        let words = ["in:Work notes", "two words", "https://a b", "App:\"x y\"", "since:7d"];
        let words = words.map(str::to_owned);
        assert_eq!(search_text(&words), "in:\"Work notes\" two words https://a b App:\"x y\" since:7d");
    }

    #[test]
    fn json_can_be_plain_ascii() {
        let json = serde_json::to_string("ğ 🙂 \" \n").unwrap();
        let ascii = ascii_json(&json);
        assert_eq!(ascii, "\"\\u011f \\ud83d\\ude42 \\\" \\n\"");
        assert_eq!(serde_json::from_str::<String>(&ascii).unwrap(), "ğ 🙂 \" \n");
    }
}
