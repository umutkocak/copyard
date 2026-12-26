//! The part of a text that lists show.

use crate::PREVIEW_CHARS;

/// Text kept in front of a match, so it can be read in its context. The narrowest list shows about
/// 36 characters of code, and the match has to be one of them.
const LEAD: usize = 32;

/// The start of a text, without the blank lines before it.
pub(super) fn start(text: &str) -> &str {
    let Some(first) = text.find(|c: char| !c.is_whitespace()) else {
        return "";
    };
    let line = text[..first].rfind('\n').map_or(0, |newline| newline + 1);
    cut(&text[line..], PREVIEW_CHARS)
}

/// The part of a text around the character at `place`.
pub(super) fn around(text: &str, place: usize) -> String {
    let before = &text[..text.len() - skip(text, place).len()];
    let lead = &before[before.char_indices().rev().nth(LEAD - 1).map_or(0, |(at, _)| at)..];
    let lead = match lead.rfind('\n') {
        Some(newline) => &lead[newline + 1..],
        None if lead.len() == before.len() => lead,
        // The first word is most likely cut in two.
        None => lead.split_once(char::is_whitespace).map_or(lead, |(_, rest)| rest),
    };
    let from = before.len() - lead.trim_start().len();
    if text[..from].trim().is_empty() {
        return start(text).to_owned();
    }
    format!("…{}", cut(&text[from..], PREVIEW_CHARS - 1))
}

/// At most `chars` characters from the start of a text.
pub(super) fn cut(text: &str, chars: usize) -> &str {
    &text[..text.len() - skip(text, chars).len()]
}

/// What follows the first `chars` characters.
fn skip(text: &str, chars: usize) -> &str {
    let mut rest = text.chars();
    if let Some(last) = chars.checked_sub(1) {
        rest.nth(last);
    }
    rest.as_str()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_lines_go_but_the_indent_stays() {
        assert_eq!(start("\n \t\r\n    let x = 1;\n"), "    let x = 1;\n");
        assert_eq!(start("plain"), "plain");
        assert_eq!(start(""), "");
        assert_eq!(start(" \n\n "), "");
    }

    #[test]
    fn long_text_is_cut_between_characters() {
        let text = "ğ🙂".repeat(1_000);
        assert_eq!(start(&text).chars().count(), PREVIEW_CHARS);
        assert!(text.starts_with(start(&text)));
        assert_eq!(cut("ab", 5), "ab");
        assert_eq!(cut("ab", 0), "");
    }

    #[test]
    fn a_far_match_comes_with_whole_words_in_front() {
        let text = format!("{}the quick brown needle jumps", "filler ".repeat(100));
        let place = text.find("needle").unwrap();
        let shown = around(&text, place);
        assert!(shown.starts_with("…filler "), "{shown}");
        assert!(shown.ends_with("the quick brown needle jumps"), "{shown}");
        assert!(shown.find("needle").unwrap() < 50, "{shown}");
    }

    #[test]
    fn a_match_brings_its_own_line() {
        let text = format!("{}\n    dış kapı açık\nson", "ı".repeat(500));
        let place = text.chars().position(|c| c == 'k').unwrap();
        assert_eq!(around(&text, place), "…dış kapı açık\nson");
    }

    #[test]
    fn a_match_near_the_start_shows_the_start() {
        assert_eq!(around("\n\nab needle", 5), "ab needle");
        assert_eq!(around("ab needle", 3), "ab needle");
        assert_eq!(around("needle", 0), "needle");
        assert_eq!(around("", 0), "");
    }

    #[test]
    fn a_place_behind_the_end_does_no_harm() {
        assert_eq!(around("short", 900), "short");
    }

    #[test]
    fn the_part_around_a_match_is_as_long_as_any_preview() {
        let text = "🙂 ".repeat(2_000);
        assert_eq!(around(&text, 1_000).chars().count(), PREVIEW_CHARS);
    }
}
