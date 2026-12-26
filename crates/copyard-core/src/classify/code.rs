//! Tells code from prose and names its language.
//!
//! Formats with a grammar of their own (JSON, markup, YAML and so on) are checked as a
//! whole. In everything else each line is compared with short patterns that code is full
//! of and prose is not, see `rules.rs`. A text is code when it has enough of them, and few
//! lines that read like sentences.

use std::{collections::HashMap, sync::LazyLock};

use serde::de::IgnoredAny;

use super::rules::{
    self, C, CPP, DOCKER, HTML, JS, LINES, Langs, NAMES, PHP, PIECES, POWERSHELL, Rule, SHELL, TS,
};

/// Points that make a text code: one clear line, or two that are less clear.
const ENOUGH: u32 = 4;

/// Rules with fewer points only help to tell languages apart.
const EVIDENCE: u32 = 3;

/// A language shows itself long before that.
const MAX_LINES: usize = 30;
const MAX_LINE_BYTES: usize = 300;

/// The language of a text that is code, `Some(None)` when it is code in a language that
/// cannot be told, and `None` for everything else. `cut` says that the end is missing.
pub(super) fn detect(text: &str, cut: bool) -> Option<Option<&'static str>> {
    // A text about code is still a text.
    if text.lines().any(|line| line.trim_start().starts_with("```")) {
        return None;
    }
    if is_diff(text) {
        return Some(Some("Diff"));
    }
    if is_json(text, cut) {
        return Some(Some("JSON"));
    }
    if let Some(language) = markup(text) {
        return Some(Some(language));
    }
    if is_yaml(text) {
        return Some(Some("YAML"));
    }
    if is_sql(text) {
        return Some(Some("SQL"));
    }
    settings(text).or_else(|| by_lines(text))
}

fn is_diff(text: &str) -> bool {
    let is_hunk = |line: &str| line.starts_with("@@ -") && line[4..].contains(" @@");
    let mut lines = text.lines().take(MAX_LINES).peekable();
    while let Some(line) = lines.next() {
        let is_header = line.starts_with("--- ") && lines.peek().is_some_and(|next| next.starts_with("+++ "));
        if is_header || is_hunk(line) {
            return true;
        }
    }
    text.starts_with("diff --git ")
}

/// `{}`, `[x]` and `[1, 2]` are in plain text too, so there has to be a string in it.
fn is_json(text: &str, cut: bool) -> bool {
    let is_valid = |json: &str| match serde_json::from_str::<IgnoredAny>(json) {
        Ok(_) => true,
        Err(error) => cut && error.is_eof(),
    };
    text.starts_with(['{', '['])
        && text.contains('"')
        && (is_valid(text) || text.lines().take(MAX_LINES).all(is_valid))
}

/// Tags that make a text HTML and not some other XML.
const HTML_TAGS: &str = "
    a article aside audio b blockquote body br button canvas code dd div dl dt em fieldset
    figure footer form h1 h2 h3 h4 h5 h6 head header hr html i iframe img input label li link
    main meta nav ol option p picture pre script section select small source span strong style
    sub sup table tbody td template textarea tfoot th thead title tr u ul video
";

/// The language of a text that starts with a tag. `<3`, `<name@example.com>` and `<Name> hi`
/// start with something else.
fn markup(text: &str) -> Option<&'static str> {
    let rest = text.strip_prefix('<')?;
    if rest.starts_with("?php") || rest.starts_with("?=") {
        return Some("PHP");
    }
    if rest.starts_with("?xml") {
        return Some("XML");
    }
    if rest.starts_with("!DOCTYPE") || rest.starts_with("!doctype") {
        return Some("HTML");
    }
    if let Some(comment) = rest.strip_prefix("!--") {
        let (_, behind) = comment.split_once("-->")?;
        return markup(behind.trim_start()).or(Some("HTML"));
    }
    let rest = rest.strip_prefix('/').unwrap_or(rest);
    let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && !matches!(c, '-' | '_' | '.' | ':'))?;
    let (name, behind) = rest.split_at(end);
    let is_tag = name.starts_with(|c: char| c.is_ascii_alphabetic())
        && (behind.starts_with(['>', ' ', '\t', '\n']) || behind.starts_with("/>"));
    if !is_tag {
        return None;
    }
    let is_whole =
        behind.contains("=\"") || behind.contains("='") || text.contains("</") || text.contains("/>");
    if is_whole && (text.contains("className=") || text.contains("={")) {
        return Some("JavaScript");
    }
    if HTML_TAGS.split_whitespace().any(|tag| tag.eq_ignore_ascii_case(name)) {
        return (is_whole || text.ends_with('>')).then_some("HTML");
    }
    is_whole.then_some("XML")
}

/// Keys that are typical for files people write in YAML.
const YAML_KEYS: &str = "
    apiVersion branches build command dependencies env environment image jobs kind labels
    metadata name on ports replicas restart run runs-on script selector services spec stages
    steps template uses version volumes with
";

/// Keys and values alone could be a contact or a shopping list. It takes nesting or some
/// other signs that the text was written for a program.
fn is_yaml(text: &str) -> bool {
    let (mut fitting, mut odd) = (0, 0);
    let (mut nested, mut listed, mut known, mut typed, mut other) = (0, 0, 0, 0, 0);
    // The depth of a key that waits for its value on the next lines.
    let mut open: Option<usize> = None;
    let mut block: Option<usize> = None;
    for line in text.lines().filter(|line| !line.trim().is_empty()).take(MAX_LINES) {
        let trimmed = line.trim();
        let depth = line.len() - line.trim_start().len();
        if trimmed.starts_with('#') || block.is_some_and(|start| depth > start) {
            continue;
        }
        block = None;
        let above = open.take();
        if trimmed == "---" {
            other += 1;
            continue;
        }
        let item = trimmed.strip_prefix("- ");
        let Some((key, value)) = yaml_pair(item.unwrap_or(trimmed)) else {
            match item {
                Some(_) if above.is_some_and(|start| depth >= start) => listed += 1,
                Some(_) => {}
                None => odd += 1,
            }
            fitting += u32::from(item.is_some());
            continue;
        };
        fitting += 1;
        nested += u32::from(above.is_some_and(|start| depth > start || item.is_some() && depth >= start));
        listed += u32::from(item.is_some());
        known += u32::from(YAML_KEYS.split_whitespace().any(|known| known == key));
        match value {
            "" => open = Some(depth),
            "|" | ">" | "|-" | ">-" => {
                block = Some(depth);
                other += 1;
            }
            "true" | "false" => other += 1,
            _ => typed += u32::from(is_typed(value)),
        }
    }
    let points = 2 * (nested.min(2) + listed.min(1) + other.min(1)) + known.min(4) + typed.min(2);
    fitting > 1 && odd * 10 <= fitting && points >= ENOUGH
}

/// `key: value` and `key:`, but not `Name: value` or anything that ends like a line of code.
fn yaml_pair(line: &str) -> Option<(&str, &str)> {
    let (key, value) = line.split_once(": ").or_else(|| Some((line.strip_suffix(':')?, "")))?;
    let name = key.trim_matches(['"', '\'']);
    let is_key = name.starts_with(|c: char| c.is_ascii_lowercase() || matches!(c, '_' | '.' | '/' | '$'))
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.' | b'/' | b'$'));
    let value = value.trim();
    (is_key && !value.ends_with([',', ';', '{', '('])).then_some((name, value))
}

/// A number, a quoted text, a list and so on, not just words.
fn is_typed(value: &str) -> bool {
    let is_wrapped =
        |start: char, end: char| value.len() > 1 && value.starts_with(start) && value.ends_with(end);
    matches!(value, "true" | "false" | "null")
        || value.trim_start_matches(['-', '+']).starts_with(|c: char| c.is_ascii_digit())
            && !value.contains(' ')
        || [('"', '"'), ('\'', '\''), ('[', ']'), ('{', '}')]
            .iter()
            .any(|(start, end)| is_wrapped(*start, *end))
}

/// Files of `key = value` lines: TOML with its typed values, looser ones without a name, and
/// lists of `NAME=value`, which shells read.
fn settings(text: &str) -> Option<Option<&'static str>> {
    let (mut sections, mut pairs, mut typed, mut tables, mut variables) = (0, 0, 0, 0, 0);
    // What ends a value that goes on over the next lines.
    let mut open = None;
    for line in text.lines().map(str::trim).take(MAX_LINES) {
        if line.is_empty() || line.starts_with(['#', ';']) {
            continue;
        }
        if let Some(end) = open {
            open = open.filter(|_| !line.ends_with(end));
            continue;
        }
        if is_section(line) {
            sections += 1;
            continue;
        }
        let (key, value) = line.split_once('=')?;
        let is_variable = key.starts_with(|c: char| c.is_ascii_uppercase())
            && key.bytes().all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_');
        variables += u32::from(is_variable);
        let (key, value) = (key.trim(), value.trim());
        if key.is_empty()
            || !key.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"_-.\"'".contains(&byte))
        {
            return None;
        }
        pairs += 1;
        open = [("[", "]"), ("\"\"\"", "\"\"\""), ("'''", "'''")]
            .into_iter()
            .find(|(start, end)| value.strip_prefix(start).is_some_and(|rest| !rest.contains(end)))
            .map(|(_, end)| end);
        typed += u32::from(open.is_some() || is_typed(value));
        tables +=
            u32::from(value.starts_with('{') && value.contains(" = ") || is_version(value) && !is_variable);
    }
    if pairs > 0 && typed == pairs && (sections > 0 || tables > 0) {
        return Some(Some("TOML"));
    }
    if pairs > 0 && sections > 0 {
        return Some(None);
    }
    (pairs > 1 && variables == pairs).then_some(Some("Shell"))
}

/// `[section]`, `[[list.of.tables]]` and `[remote "origin"]`.
fn is_section(line: &str) -> bool {
    let Some(name) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) else {
        return false;
    };
    let name = name.strip_prefix('[').and_then(|name| name.strip_suffix(']')).unwrap_or(name);
    name.len() > 1 && name.starts_with(|c: char| c.is_ascii_alphabetic())
}

/// `"1.0"`, `"^1.2.3"`
fn is_version(value: &str) -> bool {
    let version = value.trim_matches('"').trim_start_matches(['^', '~', '=']);
    value.starts_with('"')
        && version.contains('.')
        && version.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.')
}

/// How SQL statements start.
const SQL_STARTS: &[&str] = &[
    "ALTER TABLE ",
    "CREATE DATABASE ",
    "CREATE FUNCTION ",
    "CREATE INDEX ",
    "CREATE OR REPLACE ",
    "CREATE PROCEDURE ",
    "CREATE TABLE ",
    "CREATE TEMP TABLE ",
    "CREATE TRIGGER ",
    "CREATE UNIQUE INDEX ",
    "CREATE VIEW ",
    "DELETE FROM ",
    "DROP INDEX ",
    "DROP TABLE ",
    "DROP VIEW ",
    "EXPLAIN SELECT ",
    "INSERT INTO ",
    "MERGE INTO ",
    "SELECT ",
    "TRUNCATE TABLE ",
    "UPDATE ",
    "WITH ",
];

/// Parts of a statement that no sentence has.
const SQL_PARTS: &[&str] = &[
    "(*)",
    " * FROM ",
    " ADD COLUMN ",
    " ADD CONSTRAINT ",
    " AS (SELECT ",
    " BETWEEN ",
    " CASCADE",
    " DROP COLUMN ",
    " GROUP BY ",
    " HAVING ",
    " IF EXISTS ",
    " IF NOT EXISTS ",
    " INNER JOIN ",
    " INT,",
    " INTEGER",
    " IS NOT NULL",
    " IS NULL",
    " LEFT JOIN ",
    " LIKE '",
    " LIMIT ",
    " NOT NULL",
    " ORDER BY ",
    " PRIMARY KEY",
    " RETURNING ",
    " UNION ALL ",
    " VALUES (",
    " VALUES(",
    " VARCHAR(",
    " = '",
    " = ?",
    " = $",
    " = @",
    " = :",
    " IN (",
    " ON ",
];

/// "Select a file from the list" starts like SQL as well, so it takes some more: keywords in
/// capitals next to other names, a clause, a semicolon.
fn is_sql(text: &str) -> bool {
    let mut lines = text.lines().map(str::trim).skip_while(|line| {
        line.is_empty()
            || line.starts_with("--")
            || line.ends_with(';') && !starts_like_sql(line)
            || matches!(*line, "GO" | "BEGIN")
    });
    if !lines.clone().next().is_some_and(starts_like_sql) {
        return false;
    }
    let mut statement = String::new();
    while let Some(line) = lines.next().filter(|_| statement.len() < 600) {
        statement.push_str(line);
        statement.push(' ');
    }
    let upper = statement.to_ascii_uppercase();
    let is_complete = match upper.split(' ').next() {
        Some("SELECT") => upper.contains(" FROM ") || upper.contains('('),
        Some("UPDATE") => upper.contains(" SET ") && upper.contains('='),
        Some("WITH") => upper.contains(" AS (") && upper.contains("SELECT "),
        _ => true,
    };
    if !is_complete || Words::of(&statement).common > 1 {
        return false;
    }
    let start = statement.split(' ').next().unwrap_or_default();
    let is_upper = start.bytes().all(|byte| byte.is_ascii_uppercase());
    let is_mixed = is_upper && statement.bytes().any(|byte| byte.is_ascii_lowercase());
    let has_operator =
        upper.split(" WHERE ").nth(1).is_some_and(|condition| condition.contains(['=', '<', '>']));
    let parts = SQL_PARTS.iter().filter(|part| upper.contains(*part)).count();
    let small = usize::from(statement.contains(';'))
        + usize::from(start.bytes().all(|byte| byte.is_ascii_lowercase()));
    2 * (parts + usize::from(is_mixed) + usize::from(has_operator)) + small >= 2
}

/// Whether a line starts with the first words of a statement, in capitals or not.
fn starts_like_sql(line: &str) -> bool {
    SQL_STARTS.iter().any(|start| {
        let words = line.as_bytes().get(..start.len() - 1);
        words.is_some_and(|words| words.eq_ignore_ascii_case(start.trim_end().as_bytes()))
            && line.as_bytes().get(start.len() - 1).is_none_or(|byte| *byte == b' ')
    })
}

/// What the lines of a text have shown so far.
struct Tally {
    /// The points of each language, and those that count as evidence.
    points: [u32; NAMES.len()],
    evidence: [u32; NAMES.len()],
    /// Evidence for code in any language.
    shared: u32,
    /// Which rules were found already. Each counts once.
    found: Vec<bool>,
    code_lines: u32,
    prose_lines: u32,
    /// Behind a line of code that ends with `{`. Fields such as `Addr string` read like
    /// words there.
    in_block: bool,
}

fn by_lines(text: &str) -> Option<Option<&'static str>> {
    // A name or a path, not a line of code.
    if !text.contains(|c: char| c.is_whitespace() || "(){}[]<>=;$\"'".contains(c)) {
        return None;
    }
    let mut tally = Tally::new();
    for line in lines_of_interest(text) {
        tally.read(&line[..line.floor_char_boundary(MAX_LINE_BYTES)]);
        // What starts like a document is one, whatever comes later.
        if tally.prose_lines > 12 && tally.prose_lines > 2 * tally.code_lines {
            return None;
        }
    }
    tally.result()
}

/// The first lines that are not empty and no part of a comment.
fn lines_of_interest(text: &str) -> impl Iterator<Item = &str> {
    let mut comment_end = None;
    let is_of_interest = move |line: &&str| {
        if let Some(end) = comment_end {
            comment_end = comment_end.filter(|_| !line.contains(end));
            return false;
        }
        comment_end = opens_comment(line);
        comment_end.is_none() && !line.is_empty() && !is_comment(line)
    };
    text.lines().map(str::trim).filter(is_of_interest).take(MAX_LINES)
}

/// What ends the comment or long string that starts on this line, if it goes on after it.
fn opens_comment(line: &str) -> Option<&'static str> {
    let comment = [("/*", "*/"), ("<!--", "-->"), ("<#", "#>")]
        .into_iter()
        .find(|(start, end)| line.strip_prefix(start).is_some_and(|rest| !rest.contains(end)));
    let quote = ["\"\"\"", "'''"].into_iter().find(|quote| line.matches(quote).count() % 2 == 1);
    comment.map(|(_, end)| end).or(quote)
}

fn is_comment(line: &str) -> bool {
    ["//", "/*", "*/", "* ", "# ", "##", "-- ", "<!--", "\"\"\"", "'''"]
        .iter()
        .any(|mark| line.starts_with(mark))
        || matches!(line, "*" | "#" | "--")
}

impl Tally {
    fn new() -> Self {
        Self {
            points: [0; NAMES.len()],
            evidence: [0; NAMES.len()],
            shared: 0,
            found: vec![false; LINES.len() + PIECES.len()],
            code_lines: 0,
            prose_lines: 0,
            in_block: false,
        }
    }

    fn read(&mut self, line: &str) {
        let words = Words::of(line);
        // Only the clearest rules hold for a line that reads like a sentence.
        let least = if words.is_sentence() { 5 } else { 1 };
        let line = without_comment(line);
        let mut best = if words.common == 0 { self.command(line) } else { 0 };
        for index in LINE_INDEX.starting_like(line) {
            let (langs, points, pattern) = LINES[index];
            if points >= least && fits(pattern.as_bytes(), line.as_bytes()) {
                self.add(index, langs, points);
                best = best.max(points);
            }
        }
        if least == 1 {
            for index in PIECE_INDEX.found_in(line) {
                let (langs, points, _) = PIECES[index];
                self.add(LINES.len() + index, langs, points);
                best = best.max(points);
            }
        }
        if line.starts_with('}') {
            self.in_block = false;
        }
        if best >= EVIDENCE {
            self.code_lines += 1;
            self.in_block |= line.ends_with('{');
        } else if !self.in_block && (words.is_sentence() || words.is_plain(line)) {
            self.prose_lines += 1;
        }
    }

    fn add(&mut self, rule: usize, langs: Langs, points: u32) {
        if !std::mem::replace(&mut self.found[rule], true) {
            self.count(langs, points);
        }
    }

    fn count(&mut self, langs: Langs, points: u32) {
        let evidence = if points >= EVIDENCE { points } else { 0 };
        if langs == 0 {
            self.shared += evidence;
        }
        for language in (0..NAMES.len()).filter(|language| langs >> language & 1 == 1) {
            self.points[language] += points;
            self.evidence[language] += evidence;
        }
    }

    /// Counts a line that calls a command and says how clear it is.
    fn command(&mut self, line: &str) -> u32 {
        let (langs, line) = match line.strip_prefix("RUN ") {
            Some(command) => (DOCKER, command),
            None => (SHELL, line),
        };
        let langs = if is_cmdlet(line) { POWERSHELL } else { langs };
        if langs != POWERSHELL && !is_command(line) {
            return 0;
        }
        self.count(langs, 5);
        5
    }

    fn result(mut self) -> Option<Option<&'static str>> {
        // Languages that contain another one: JavaScript with tags in it, TypeScript and so on.
        for (more, less) in [(JS, HTML), (PHP, HTML), (TS, JS), (CPP, C), (DOCKER, SHELL)]
            .map(|(more, less)| (more.trailing_zeros(), less.trailing_zeros()))
        {
            let (more, less) = (more as usize, less as usize);
            if self.evidence[more] > 0 {
                self.points[more] += self.points[less];
                self.evidence[more] += self.evidence[less];
            }
        }
        let best = self.points.iter().copied().max().unwrap_or(0);
        let mut winners = (0..NAMES.len()).filter(|language| best > 0 && self.points[*language] == best);
        let (winner, second) = (winners.next(), winners.next());
        let evidence = self.shared + self.evidence.iter().copied().max().unwrap_or(0);
        if evidence < ENOUGH || self.prose_lines * 2 > self.code_lines {
            return None;
        }
        let is_clear = second.is_none();
        Some(winner.filter(|winner| is_clear && self.evidence[*winner] > 0).map(|winner| NAMES[winner]))
    }
}

/// The line up to a comment at its end.
fn without_comment(line: &str) -> &str {
    let end = line.find(" // ").or_else(|| line.find("  # ")).unwrap_or(line.len());
    line[..end].trim_end()
}

static SENTENCE_WORDS: LazyLock<Vec<&str>> = LazyLock::new(|| {
    let mut words: Vec<_> = rules::SENTENCE_WORDS.split_whitespace().collect();
    words.sort_unstable();
    words
});

/// The words of a line, without quotes and comments.
#[derive(Default)]
struct Words {
    /// Words of letters only.
    plain: u32,
    /// The plain ones that only sentences have.
    common: u32,
    others: u32,
    ends_with_dot: bool,
}

impl Words {
    fn of(line: &str) -> Self {
        let mut words = Self { ends_with_dot: line.ends_with('.'), ..Self::default() };
        let mut quote = None;
        for token in line.split_ascii_whitespace() {
            if quote.is_none() {
                if token.starts_with("//") || matches!(token, "#" | "--") {
                    break;
                }
                words.add(token);
            }
            let mut before = b' ';
            for byte in token.bytes() {
                match quote {
                    Some(open) if byte == open => quote = None,
                    None if matches!(byte, b'"' | b'`') || byte == b'\'' && !is_letter(before) => {
                        quote = Some(byte)
                    }
                    _ => {}
                }
                before = byte;
            }
        }
        words
    }

    fn add(&mut self, token: &str) {
        let word = token.trim_start_matches('(').trim_end_matches(|c: char| ",.;:!?)…".contains(c));
        let is_camel = || {
            word.as_bytes()
                .windows(2)
                .any(|pair| pair[0].is_ascii_lowercase() && pair[1].is_ascii_uppercase())
        };
        let is_plain = word.bytes().all(|byte| is_letter(byte) || matches!(byte, b'\'' | b'-'))
            && word.bytes().next().is_some_and(is_letter)
            && (word.is_ascii() || word.chars().all(|c| c.is_alphabetic() || matches!(c, '\'' | '’' | '-')))
            && !is_camel();
        if !is_plain {
            self.others += 1;
            return;
        }
        self.plain += 1;
        let lower = || word.bytes().map(|byte| byte.to_ascii_lowercase());
        let is_common = SENTENCE_WORDS.binary_search_by(|common| common.bytes().cmp(lower())).is_ok();
        self.common += u32::from(is_common || !word.is_ascii());
    }

    fn is_sentence(&self) -> bool {
        (self.common > 0 || self.ends_with_dot) && self.plain > 1 && self.plain >= self.others
    }

    /// Hardly anything but words, though none that only sentences have.
    fn is_plain(&self, line: &str) -> bool {
        let is_title = line.ends_with(':') || line.starts_with(|c: char| c.is_ascii_uppercase());
        if is_title {
            self.plain > 1 && self.plain > 3 * self.others
        } else {
            self.plain > 2 && self.others == 0
        }
    }
}

/// An ASCII letter, or a part of one that is not.
fn is_letter(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || !byte.is_ascii()
}

/// Whether a line fits a pattern of `rules.rs`.
fn fits(pattern: &[u8], line: &[u8]) -> bool {
    // The last byte alone rules out most patterns.
    if pattern.last().is_some_and(|last| !b"%^~".contains(last) && line.last() != Some(last)) {
        return false;
    }
    let (mut at, mut from) = (0, 0);
    // Behind the last `~`, and how much of the line it has taken so far.
    let mut wild = None;
    loop {
        let rest = &line[from..];
        let step = match pattern.get(at) {
            None if rest.is_empty() => return true,
            Some(b'~') if at + 1 == pattern.len() => return true,
            Some(b'~') => {
                wild = Some((at + 1, from));
                Some(0)
            }
            Some(b'%') => name_length(rest),
            Some(b'^') => name_length(rest).filter(|_| rest[0].is_ascii_uppercase()),
            Some(byte) => rest.first().filter(|first| *first == byte).map(|_| 1),
            None => None,
        };
        if let Some(length) = step {
            at += 1;
            from += length;
            continue;
        }
        let Some((start, taken)) = wild.filter(|(_, taken)| *taken < line.len()) else {
            return false;
        };
        wild = Some((start, taken + 1));
        (at, from) = (start, taken + 1);
    }
}

fn name_length(text: &[u8]) -> Option<usize> {
    let starts_name = text.first().is_some_and(|byte| byte.is_ascii_alphabetic() || *byte == b'_');
    starts_name.then(|| text.iter().take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'_').count())
}

/// Rules by the first byte they look for, so that a line meets only those that can match.
struct Index {
    rules: &'static [Rule],
    by_start: [Vec<usize>; 128],
    /// One bit for each second byte that follows a first one in any rule.
    pairs: [u128; 128],
}

static LINE_INDEX: LazyLock<Index> = LazyLock::new(|| Index::new(LINES));
static PIECE_INDEX: LazyLock<Index> = LazyLock::new(|| Index::new(PIECES));

impl Index {
    fn new(rules: &'static [Rule]) -> Self {
        let mut by_start = [const { Vec::new() }; 128];
        let mut pairs = [0; 128];
        for (index, (_, _, pattern)) in rules.iter().enumerate() {
            let bytes = pattern.as_bytes();
            by_start[usize::from(bytes[0])].push(index);
            pairs[usize::from(bytes[0])] |= bytes.get(1).map_or(u128::MAX, |second| 1 << second);
        }
        Self { rules, by_start, pairs }
    }

    fn under(&self, byte: u8) -> &[usize] {
        self.by_start.get(usize::from(byte)).map_or(&[], Vec::as_slice)
    }

    fn starting_like(&self, line: &str) -> impl Iterator<Item = usize> {
        let first = line.bytes().next().filter(|byte| !b"%~".contains(byte)).unwrap_or_default();
        [first, b'%', b'~'].into_iter().flat_map(|byte| self.under(byte)).copied()
    }

    fn found_in(&self, line: &str) -> impl Iterator<Item = usize> {
        let bytes = line.as_bytes();
        let may_start = |at: &usize| {
            let second = bytes.get(at + 1).copied().unwrap_or_default();
            second < 128
                && self.pairs.get(usize::from(bytes[*at])).is_some_and(|seconds| seconds >> second & 1 == 1)
        };
        (0..bytes.len()).filter(may_start).flat_map(move |at| {
            self.under(bytes[at])
                .iter()
                .copied()
                .filter(move |index| bytes[at..].starts_with(self.rules[*index].2.as_bytes()))
        })
    }
}

/// The tools with the words that follow them.
static TOOLS: LazyLock<HashMap<&str, Vec<&str>>> = LazyLock::new(|| {
    let plain = rules::PLAIN_TOOLS.split_whitespace().map(|name| (name, Vec::new()));
    let with_words = rules::TOOLS.lines().filter_map(|line| {
        let mut words = line.split_whitespace();
        Some((words.next()?, words.collect()))
    });
    plain.chain(with_words).collect()
});

/// Whether a line calls a program: a known one with a subcommand, a flag, a path or the like
/// behind it, or several joined by pipes.
fn is_command(line: &str) -> bool {
    let line = line.strip_prefix("$ ").unwrap_or(line);
    if line.ends_with(['?', '!', ',', ':', ';']) {
        return false;
    }
    let mut calls = 0;
    let mut is_clear = false;
    for part in line.split(" | ").flat_map(|part| part.split(" && ")) {
        let mut tokens = part
            .split_whitespace()
            .skip_while(|token| matches!(*token, "sudo" | "time" | "nohup") || is_assignment(token));
        let tool = tokens.next().unwrap_or_default();
        let is_script = ["./", "../", ".\\"].iter().any(|start| tool.starts_with(start));
        let subcommands = TOOLS.get(tool);
        if subcommands.is_none() && !is_script {
            // The first one has to be known.
            if calls == 0 {
                return false;
            }
            continue;
        }
        calls += 1;
        let next = tokens.next().unwrap_or_default();
        let is_known = subcommands
            .is_some_and(|words| words.contains(&next) || words.contains(&"*") && !next.is_empty());
        is_clear |= is_known || is_argument(next) || tokens.next().is_some_and(is_argument);
    }
    let is_phrase =
        || rules::PHRASE_WORDS.split_whitespace().any(|word| line.split(' ').any(|token| token == word));
    (is_clear || calls > 1) && !is_phrase()
}

/// `NAME=value` in front of a command.
fn is_assignment(token: &str) -> bool {
    token.split_once('=').is_some_and(|(name, _)| name_length(name.as_bytes()) == Some(name.len()))
}

/// Something that is given to a program and never a word of a sentence: a flag, a path, a
/// file, a variable, a quoted text.
fn is_argument(token: &str) -> bool {
    let is_flag = token
        .strip_prefix('-')
        .is_some_and(|flag| flag.trim_start_matches('-').starts_with(|c: char| c.is_ascii_alphanumeric()));
    let is_path =
        ["./", "../", "~/", "/", "\"", "'", "$", "*", ".\\"].iter().any(|start| token.starts_with(start))
            && token.len() > 1;
    let is_file = token.rsplit_once('.').is_some_and(|(name, ending)| {
        !name.is_empty()
            && (1..6).contains(&ending.len())
            && ending.bytes().all(|byte| byte.is_ascii_lowercase())
    });
    let is_address = token.split_once('@').is_some_and(|(user, host)| !user.is_empty() && !host.is_empty());
    is_flag
        || is_path
        || is_file
        || is_address
        || matches!(token, "." | "..")
        || token.contains("://")
        || token.contains(":\\")
}

/// `Get-ChildItem -Recurse`, `Write-Host "Done"`
fn is_cmdlet(line: &str) -> bool {
    const VERBS: &str = "
        Add Clear ConvertFrom ConvertTo Copy Disable Enable Export ForEach Format Get Import
        Install Invoke Join Measure Move New Out Read Remove Rename Restart Select Set Sort
        Split Start Stop Test Uninstall Update Where Write
    ";
    let line =
        line.strip_prefix("PS ").and_then(|line| line.split_once("> ")).map_or(line, |(_, command)| command);
    let mut tokens = line.split_whitespace();
    let Some((verb, noun)) = tokens.next().and_then(|name| name.split_once('-')) else {
        return false;
    };
    let is_name = VERBS.split_whitespace().any(|known| known == verb)
        && noun.starts_with(|c: char| c.is_ascii_uppercase())
        && noun.bytes().all(|byte| byte.is_ascii_alphanumeric());
    let mut tokens = tokens.take(3);
    is_name && tokens.any(|token| token == "|" || is_argument(token))
}
