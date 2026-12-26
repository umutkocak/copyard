//! Colours for code, from a small scanner that knows the habits of language families.
//!
//! It never parses. Clips are often fragments that no grammar would accept, and a list has
//! to stay fast. Being a little wrong costs nothing here.

use std::ops::Range;

use gpui::{Hsla, rgb};

use crate::theme::Theme;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    Comment,
    Text,
    Number,
    Keyword,
    Type,
    Function,
    /// Keys in JSON and similar, tags in HTML, properties in CSS.
    Name,
    Added,
    Removed,
}

impl Token {
    pub fn color(self, theme: &Theme) -> Hsla {
        let (light, dark) = match self {
            Token::Comment => return theme.ink3,
            Token::Text => (0xA8501A, 0xFFB37A),
            Token::Number => (0x8A5A00, 0xF0CB6B),
            Token::Keyword => (0xA0349A, 0xE58CE0),
            Token::Type => (0x0E7C7B, 0x5FD0C5),
            Token::Function => (0x1F5FBF, 0x82B4FF),
            Token::Name => (0xB02E63, 0xFF9FC4),
            Token::Added => (0x1E7A4C, 0x86D6AB),
            Token::Removed => (0xC02F35, 0xFF9094),
        };
        rgb(if theme.dark { dark } else { light }).into()
    }
}

/// Longer code is only coloured up to here.
const MAX_BYTES: usize = 40_000;

/// The coloured parts of `text`, in order. Everything else keeps the normal text colour.
pub fn highlight(text: &str, language: Option<&str>) -> Vec<(Range<usize>, Token)> {
    let mut end = text.len().min(MAX_BYTES);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    let text = &text[..end];
    let language = language.unwrap_or_default();
    match language {
        "Diff" => diff(text),
        "HTML" | "XML" => Scanner::new(text, Family::MARKUP).markup(),
        _ => Scanner::new(text, Family::of(language)).code(),
    }
}

fn diff(text: &str) -> Vec<(Range<usize>, Token)> {
    let mut parts = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let end = start + line.trim_end().len();
        let token = match line.as_bytes().first() {
            _ if line.starts_with("+++") || line.starts_with("---") => Some(Token::Comment),
            Some(b'+') => Some(Token::Added),
            Some(b'-') => Some(Token::Removed),
            Some(b'@') => Some(Token::Keyword),
            _ => None,
        };
        if let Some(token) = token {
            parts.push((start..end, token));
        }
        start += line.len();
    }
    parts
}

/// What a group of languages has in common.
#[derive(Clone, Copy)]
struct Family {
    line_comment: &'static [&'static str],
    block_comment: Option<(&'static str, &'static str)>,
    quotes: &'static str,
    keywords: &'static [&'static str],
    ignore_case: bool,
    /// Names before a colon or equals sign are keys.
    keys: bool,
    /// Capitalised names are types.
    types: bool,
}

const C_LIKE: &[&str] = &[
    "abstract",
    "as",
    "async",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "constexpr",
    "continue",
    "crate",
    "default",
    "defer",
    "delegate",
    "do",
    "dyn",
    "else",
    "enum",
    "export",
    "extends",
    "extern",
    "false",
    "final",
    "finally",
    "fn",
    "for",
    "foreach",
    "from",
    "func",
    "function",
    "go",
    "goto",
    "guard",
    "if",
    "impl",
    "implements",
    "import",
    "in",
    "instanceof",
    "interface",
    "internal",
    "is",
    "let",
    "loop",
    "match",
    "mod",
    "move",
    "mut",
    "namespace",
    "new",
    "nil",
    "null",
    "nullptr",
    "of",
    "operator",
    "override",
    "package",
    "private",
    "protected",
    "pub",
    "public",
    "range",
    "readonly",
    "ref",
    "return",
    "sealed",
    "self",
    "static",
    "struct",
    "super",
    "switch",
    "template",
    "this",
    "throw",
    "throws",
    "trait",
    "true",
    "try",
    "type",
    "typedef",
    "typeof",
    "undefined",
    "union",
    "unsafe",
    "use",
    "using",
    "val",
    "var",
    "virtual",
    "void",
    "when",
    "where",
    "while",
    "yield",
    "bool",
    "char",
    "double",
    "float",
    "int",
    "long",
    "short",
    "string",
    "unsigned",
    "u8",
    "u16",
    "u32",
    "u64",
    "i32",
    "i64",
    "usize",
    "str",
];

const SCRIPT: &[&str] = &[
    "alias", "and", "as", "assert", "async", "await", "begin", "break", "case", "class", "continue", "def",
    "del", "do", "done", "elif", "else", "elsif", "end", "ensure", "esac", "except", "exit", "export",
    "False", "fi", "finally", "for", "from", "function", "global", "if", "import", "in", "is", "lambda",
    "local", "module", "nil", "None", "not", "or", "param", "pass", "raise", "require", "rescue", "return",
    "self", "set", "source", "sudo", "then", "True", "try", "unless", "until", "when", "while", "with",
    "yield", "true", "false", "null", "echo", "cd",
];

const SQL: &[&str] = &[
    "add",
    "all",
    "alter",
    "and",
    "as",
    "asc",
    "begin",
    "between",
    "by",
    "case",
    "commit",
    "create",
    "cross",
    "default",
    "delete",
    "desc",
    "distinct",
    "drop",
    "else",
    "end",
    "exists",
    "foreign",
    "from",
    "full",
    "group",
    "having",
    "if",
    "in",
    "index",
    "inner",
    "insert",
    "into",
    "is",
    "join",
    "key",
    "left",
    "like",
    "limit",
    "not",
    "null",
    "offset",
    "on",
    "or",
    "order",
    "outer",
    "primary",
    "references",
    "returning",
    "right",
    "select",
    "set",
    "table",
    "then",
    "union",
    "unique",
    "update",
    "values",
    "view",
    "when",
    "where",
    "with",
];

const DOCKER: &[&str] = &[
    "ADD",
    "ARG",
    "CMD",
    "COPY",
    "ENTRYPOINT",
    "ENV",
    "EXPOSE",
    "FROM",
    "HEALTHCHECK",
    "LABEL",
    "RUN",
    "USER",
    "VOLUME",
    "WORKDIR",
    "AS",
];

impl Family {
    const PLAIN: Family = Family {
        line_comment: &["//"],
        block_comment: Some(("/*", "*/")),
        quotes: "\"'`",
        keywords: C_LIKE,
        ignore_case: false,
        keys: false,
        types: true,
    };
    const MARKUP: Family = Family {
        line_comment: &[],
        block_comment: Some(("<!--", "-->")),
        quotes: "\"'",
        keywords: &[],
        ignore_case: false,
        keys: false,
        types: false,
    };

    fn of(language: &str) -> Family {
        match language {
            "Python" | "Ruby" | "Shell" | "PowerShell" => {
                Family { line_comment: &["#"], block_comment: None, keywords: SCRIPT, ..Family::PLAIN }
            }
            "Dockerfile" => Family {
                line_comment: &["#"],
                block_comment: None,
                keywords: DOCKER,
                types: false,
                ..Family::PLAIN
            },
            "YAML" | "TOML" => Family {
                line_comment: &["#"],
                block_comment: None,
                keywords: &["true", "false", "null", "yes", "no"],
                keys: true,
                types: false,
                ..Family::PLAIN
            },
            "JSON" => Family {
                line_comment: &["//"],
                quotes: "\"",
                keywords: &["true", "false", "null"],
                keys: true,
                types: false,
                ..Family::PLAIN
            },
            "CSS" => Family { line_comment: &[], keywords: &[], keys: true, types: false, ..Family::PLAIN },
            "SQL" => Family {
                line_comment: &["--"],
                keywords: SQL,
                ignore_case: true,
                types: false,
                ..Family::PLAIN
            },
            _ => Family::PLAIN,
        }
    }

    fn is_keyword(&self, word: &str) -> bool {
        if self.ignore_case {
            self.keywords.iter().any(|keyword| keyword.eq_ignore_ascii_case(word))
        } else {
            self.keywords.contains(&word)
        }
    }
}

struct Scanner<'a> {
    text: &'a str,
    family: Family,
    at: usize,
    parts: Vec<(Range<usize>, Token)>,
}

impl<'a> Scanner<'a> {
    fn new(text: &'a str, family: Family) -> Scanner<'a> {
        Scanner { text, family, at: 0, parts: Vec::new() }
    }

    fn rest(&self) -> &'a str {
        &self.text[self.at..]
    }

    fn take(&mut self, bytes: usize, token: Option<Token>) {
        let range = self.at..self.at + bytes;
        self.at = range.end;
        if let Some(token) = token.filter(|_| !range.is_empty()) {
            self.parts.push((range, token));
        }
    }

    fn code(mut self) -> Vec<(Range<usize>, Token)> {
        while let Some(next) = self.rest().chars().next() {
            if self.comment() || self.quoted(next) {
                continue;
            }
            if next.is_ascii_digit() {
                self.take(number_length(self.rest()), Some(Token::Number));
            } else if next.is_alphabetic() || next == '_' {
                self.word();
            } else {
                self.take(next.len_utf8(), None);
            }
        }
        self.parts
    }

    fn comment(&mut self) -> bool {
        let rest = self.rest();
        // `#` and `//` also occur inside links and colours, never after a space there.
        let starts_word = self.text[..self.at].chars().next_back().is_none_or(char::is_whitespace);
        if starts_word && self.family.line_comment.iter().any(|mark| rest.starts_with(mark)) {
            self.take(rest.find('\n').unwrap_or(rest.len()), Some(Token::Comment));
            return true;
        }
        if let Some((open, close)) = self.family.block_comment
            && rest.starts_with(open)
        {
            let end = rest.find(close).map_or(rest.len(), |end| end + close.len());
            self.take(end, Some(Token::Comment));
            return true;
        }
        false
    }

    fn quoted(&mut self, quote: char) -> bool {
        if !self.family.quotes.contains(quote) {
            return false;
        }
        let rest = self.rest();
        let mut escaped = false;
        let mut end = None;
        for (index, letter) in rest.char_indices().skip(1) {
            match letter {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '\n' if quote != '`' => break,
                _ if letter == quote => {
                    end = Some(index + 1);
                    break;
                }
                _ => {}
            }
        }
        // An apostrophe or a Rust lifetime, not a quote.
        let Some(end) = end else {
            self.take(1, None);
            return true;
        };
        let is_key = self.family.keys && rest[end..].trim_start().starts_with(':');
        self.take(end, Some(if is_key { Token::Name } else { Token::Text }));
        true
    }

    fn word(&mut self) {
        let rest = self.rest();
        let joined = self.family.keys;
        let part = |c: char| c.is_alphanumeric() || c == '_' || (joined && matches!(c, '-' | '.'));
        let length = rest.find(|c| !part(c)).unwrap_or(rest.len());
        let word = &rest[..length];
        let after = rest[length..].trim_start_matches(' ');
        let token = if self.family.keys && (after.starts_with(':') || after.starts_with('=')) {
            Some(Token::Name)
        } else if self.family.is_keyword(word) {
            Some(Token::Keyword)
        } else if rest[length..].starts_with(['(', '!']) {
            Some(Token::Function)
        } else if self.family.types && word.starts_with(char::is_uppercase) {
            Some(Token::Type)
        } else {
            None
        };
        self.take(length, token);
    }

    fn markup(mut self) -> Vec<(Range<usize>, Token)> {
        let mut in_tag = false;
        while let Some(next) = self.rest().chars().next() {
            if self.comment() || (in_tag && self.quoted(next)) {
                continue;
            }
            match next {
                '<' => {
                    let rest = self.rest();
                    let name =
                        |c: char| c.is_alphanumeric() || matches!(c, '<' | '/' | '!' | '?' | '-' | ':');
                    let length = rest.find(|c| !name(c)).unwrap_or(rest.len());
                    in_tag = length > 1;
                    self.take(length.max(1), in_tag.then_some(Token::Name));
                }
                '>' => {
                    self.take(1, in_tag.then_some(Token::Name));
                    in_tag = false;
                }
                _ if in_tag && next.is_alphabetic() => {
                    let rest = self.rest();
                    let part = |c: char| c.is_alphanumeric() || matches!(c, '-' | '_' | ':' | '@');
                    let length = rest.find(|c| !part(c)).unwrap_or(rest.len());
                    self.take(length.max(1), Some(Token::Function));
                }
                _ => self.take(next.len_utf8(), None),
            }
        }
        self.parts
    }
}

fn number_length(text: &str) -> usize {
    let part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '%');
    let length = text.find(|c| !part(c)).unwrap_or(text.len());
    text[..length].trim_end_matches('.').len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str, language: &str) -> Vec<(String, Token)> {
        let parts = highlight(text, Some(language));
        parts.into_iter().map(|(range, token)| (text[range].to_owned(), token)).collect()
    }

    fn has(text: &str, language: &str, part: &str, token: Token) {
        let parts = found(text, language);
        assert!(parts.contains(&(part.to_owned(), token)), "{part:?} is not {token:?} in {parts:?}");
    }

    #[test]
    fn rust() {
        let code = "// Opens it.\npub fn open(path: &'a Path) -> Result<Store> { println!(\"hi\"); 0x1F }";
        has(code, "Rust", "// Opens it.", Token::Comment);
        has(code, "Rust", "pub", Token::Keyword);
        has(code, "Rust", "open", Token::Function);
        has(code, "Rust", "Path", Token::Type);
        has(code, "Rust", "\"hi\"", Token::Text);
        has(code, "Rust", "0x1F", Token::Number);
    }

    #[test]
    fn json_keys_differ_from_values() {
        let code = r#"{"name": "copyard", "stars": 12, "ok": true}"#;
        has(code, "JSON", "\"name\"", Token::Name);
        has(code, "JSON", "\"copyard\"", Token::Text);
        has(code, "JSON", "12", Token::Number);
        has(code, "JSON", "true", Token::Keyword);
    }

    #[test]
    fn sql_ignores_case() {
        has("select id FROM clips -- all", "SQL", "select", Token::Keyword);
        has("select id FROM clips -- all", "SQL", "FROM", Token::Keyword);
        has("select id FROM clips -- all", "SQL", "-- all", Token::Comment);
    }

    #[test]
    fn html() {
        let code = "<a href=\"/x\">Kadıköy</a><!-- end -->";
        has(code, "HTML", "<a", Token::Name);
        has(code, "HTML", "href", Token::Function);
        has(code, "HTML", "\"/x\"", Token::Text);
        has(code, "HTML", "<!-- end -->", Token::Comment);
        assert!(!found(code, "HTML").iter().any(|(part, _)| part.contains("Kad")));
    }

    #[test]
    fn diff_lines() {
        has("+new\n-old\n same", "Diff", "+new", Token::Added);
        has("+new\n-old\n same", "Diff", "-old", Token::Removed);
    }

    #[test]
    fn ranges_are_ordered_and_valid_for_any_text() {
        let samples = ["", "'", "\"ş", "/*", "<", "<<<>>>", "a'b'c", "😀(\"\\", "#x // y", "1.2.3."];
        for language in ["", "Rust", "Python", "JSON", "HTML", "SQL", "CSS", "Diff", "YAML"] {
            for sample in samples {
                let mut last = 0;
                for (range, _) in highlight(sample, Some(language)) {
                    assert!(range.start >= last && range.end > range.start, "{sample:?} {language}");
                    assert!(sample.get(range.clone()).is_some(), "{sample:?} {language}");
                    last = range.end;
                }
            }
        }
    }
}
