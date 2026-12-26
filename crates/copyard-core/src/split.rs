//! Takes a text apart, so that it can be pasted piece by piece: the cells of a table, the
//! values of a form, the lines of a list, or what stands between separators.

/// What the parts of a text are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Cell,
    /// What stands after a label, as in `City: Lisbon`.
    Value,
    Line,
    Item,
}

impl Part {
    /// For "Paste 3 lines one by one".
    pub fn name(self) -> &'static str {
        match self {
            Part::Cell => "cell",
            Part::Value => "value",
            Part::Line => "line",
            Part::Item => "part",
        }
    }
}

/// One way to take a text apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Split {
    pub part: Part,
    /// In reading order. Only cells can be empty, because the cell after an empty one still
    /// belongs into the field after the next.
    pub parts: Vec<String>,
}

impl Split {
    /// How many parts there are to paste.
    pub fn count(&self) -> usize {
        self.parts.iter().filter(|part| !part.is_empty()).count()
    }
}

/// Nobody pastes more than this one by one.
const MAX_PARTS: usize = 500;
const MAX_TEXT: usize = 200_000;
/// A longer text before a colon is a sentence and no label.
const MAX_LABEL: usize = 40;
const MAX_LABEL_WORDS: usize = 5;
/// Items between commas are short. Longer ones are the parts of a sentence.
const MAX_ITEM: usize = 40;

/// The ways to take this text apart, the most likely one first. Code only has lines.
pub fn splits(text: &str, is_code: bool) -> Vec<Split> {
    if text.len() > MAX_TEXT {
        return Vec::new();
    }
    let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
    let split = |part, parts: Vec<String>| Split { part, parts };
    let found = match (lines.as_slice(), is_code) {
        (lines, true) => vec![split(Part::Line, lines.iter().map(|line| line.trim_end().into()).collect())],
        ([line], false) if !line.trim().contains('\t') => vec![split(Part::Item, items(line))],
        (lines, false) => vec![
            split(Part::Cell, table(text, lines).unwrap_or_default()),
            split(Part::Value, values(lines).unwrap_or_default()),
            split(Part::Line, listed(lines)),
        ],
    };
    found.into_iter().filter(|split| (2..=MAX_PARTS).contains(&split.count())).collect()
}

/// The cells of a table as spreadsheets copy it, row by row. A tab at the start of a line
/// only moves it in.
fn table(text: &str, lines: &[&str]) -> Option<Vec<String>> {
    if !lines.iter().any(|line| line.trim().contains('\t')) {
        return None;
    }
    let is_empty = |row: &Vec<String>| row.iter().all(String::is_empty);
    Some(rows(text).into_iter().filter(|row| !is_empty(row)).flatten().collect())
}

/// Reads rows of cells between tabs. A cell with a line break in it stands in quotes, and a
/// quote in such a cell is written twice.
fn rows(text: &str) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut cell) = (Vec::new(), Vec::new(), String::new());
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    let finish = |cell: &mut String| std::mem::take(cell).trim().to_owned();
    while let Some(char) = chars.next() {
        match char {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' if quoted => quoted = false,
            '"' if cell.is_empty() && closes(chars.clone()) => quoted = true,
            '\t' if !quoted => row.push(finish(&mut cell)),
            '\n' if !quoted => {
                row.push(finish(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            _ => cell.push(char),
        }
    }
    row.push(finish(&mut cell));
    rows.push(row);
    rows
}

/// Whether the quote that was just opened is closed at the end of a cell. Otherwise it is
/// only a quote, as in `"Hello" she said`.
fn closes(mut rest: impl Iterator<Item = char>) -> bool {
    while let Some(char) = rest.next() {
        if char == '"' {
            match rest.next() {
                Some('"') => {}
                after => return matches!(after, None | Some('\t' | '\r' | '\n')),
            }
        }
    }
    false
}

/// The values of lines such as `Name: Ada Lovelace`. A line without a label goes on with the
/// value before it, and before the first label it is a title.
fn values(lines: &[&str]) -> Option<Vec<String>> {
    let mut values: Vec<String> = Vec::new();
    let mut labels = 0;
    for line in lines {
        match (value(line), values.last_mut()) {
            (Some(value), _) => {
                labels += 1;
                values.push(value.to_owned());
            }
            (None, Some(last)) => {
                last.push(' ');
                last.push_str(line.trim());
            }
            (None, None) => {}
        }
    }
    (labels >= 2 && labels * 4 >= lines.len() * 3).then_some(values)
}

fn value(line: &str) -> Option<&str> {
    let (label, value) = line.split_once(':')?;
    let is_label = label.trim().chars().count() <= MAX_LABEL
        && label.split_whitespace().count() <= MAX_LABEL_WORDS
        && label.contains(char::is_alphabetic);
    // "https://…" and "12:30" have nothing between the colon and what follows.
    let is_apart = value.starts_with(char::is_whitespace);
    Some(value.trim()).filter(|value| is_label && is_apart && !value.is_empty())
}

/// The lines, without bullets, numbers and boxes if it is a list. What stands above the list
/// is its title.
fn listed(lines: &[&str]) -> Vec<String> {
    let all = || lines.iter().map(|line| line.trim().to_owned()).collect();
    let Some(first) = lines.iter().position(|line| without_marker(line).is_some()) else { return all() };
    let items: Option<Vec<&str>> = lines[first..].iter().map(|line| without_marker(line)).collect();
    match items {
        Some(items) if items.len() >= 2 && first <= 1 => items.into_iter().map(str::to_owned).collect(),
        _ => all(),
    }
}

/// What follows after `-`, `•`, `3.` or `[x]`.
fn without_marker(line: &str) -> Option<&str> {
    const BULLETS: [char; 12] = ['-', '*', '+', '•', '◦', '▪', '‣', '–', '—', '·', '☐', '☑'];
    let line = line.trim();
    let numbered = || {
        let rest = line.trim_start_matches(|char: char| char.is_ascii_digit());
        (rest.len() < line.len() && line.len() - rest.len() <= 3).then(|| rest.strip_prefix(['.', ')']))?
    };
    let after = |rest: &'_ str| -> bool { rest.starts_with(char::is_whitespace) };
    let rest = line.strip_prefix(BULLETS).or_else(numbered).filter(|rest| after(rest));
    let rest = rest.map_or(line, str::trim_start);
    let boxed = ["[ ]", "[x]", "[X]"].iter().find_map(|sign| rest.strip_prefix(sign));
    let rest = boxed.filter(|rest| after(rest)).map_or(rest, str::trim_start);
    (rest.len() < line.len() && !rest.is_empty()).then_some(rest)
}

/// What stands between semicolons or bars, or between commas if there are several.
fn items(line: &str) -> Vec<String> {
    let kept = |parts: Vec<&str>| -> Vec<String> {
        parts.into_iter().map(str::trim).filter(|part| !part.is_empty()).map(str::to_owned).collect()
    };
    for separator in [';', '|', '•'] {
        let parts = kept(line.split(separator).collect());
        if parts.len() >= 2 {
            return parts;
        }
    }
    let parts = kept(between_commas(line));
    let is_list = parts.len() >= 3 && parts.iter().all(|part| part.chars().count() <= MAX_ITEM);
    if is_list { parts } else { Vec::new() }
}

/// Splits at commas, but not inside of numbers such as 1,250.00.
fn between_commas(line: &str) -> Vec<&str> {
    let is_digit = |char: Option<char>| char.is_some_and(|char| char.is_ascii_digit());
    let mut parts = Vec::new();
    let mut start = 0;
    for (at, _) in line.match_indices(',') {
        let is_number = is_digit(line[..at].chars().next_back()) && is_digit(line[at + 1..].chars().next());
        if !is_number {
            parts.push(&line[start..at]);
            start = at + 1;
        }
    }
    parts.push(&line[start..]);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    /// All ways to split a text, as `name: part|part`.
    fn ways(text: &str) -> Vec<String> {
        let show = |split: Split| format!("{}: {}", split.part.name(), split.parts.join("|"));
        splits(text, false).into_iter().map(show).collect()
    }

    #[test]
    fn a_table_gives_its_cells() {
        let text = "Ada\tLovelace\tLondon\r\nAlan\tTuring\tWilmslow\r\n";
        assert_eq!(
            ways(text),
            [
                "cell: Ada|Lovelace|London|Alan|Turing|Wilmslow",
                "line: Ada\tLovelace\tLondon|Alan\tTuring\tWilmslow"
            ]
        );
        assert_eq!(ways("Ada\tLovelace"), ["cell: Ada|Lovelace"], "one row of a table is one, too");
    }

    #[test]
    fn empty_cells_keep_their_place() {
        let split = &splits("Ada\t\tLondon\r\n\t\t\r\nAlan\tTuring\t", false)[0];
        assert_eq!(split.parts, ["Ada", "", "London", "Alan", "Turing", ""]);
        assert_eq!(split.count(), 4);
    }

    #[test]
    fn cells_can_have_line_breaks_and_quotes() {
        let text = "\"Moda Cad. 14\nKadıköy\"\t\"the \"\"big\"\" one\"\tplain";
        assert_eq!(splits(text, false)[0].parts, ["Moda Cad. 14\nKadıköy", "the \"big\" one", "plain"]);
        let said = "\"Hello\" she said\tand left";
        assert_eq!(splits(said, false)[0].parts, ["\"Hello\" she said", "and left"]);
        assert_eq!(splits("5\" pipe\t12\" pipe", false)[0].parts, ["5\" pipe", "12\" pipe"]);
    }

    #[test]
    fn a_form_gives_its_values() {
        let text = "Contact\nName: Ada Lovelace\nAddress: Moda Cad. 14/3\n  Kadıköy, İstanbul\nWeb: https://example.org\nPhone: 0532 123 45 67\nMail: ada@example.org\nCity: İstanbul\nZip: 34710";
        assert_eq!(
            ways(text)[0],
            "value: Ada Lovelace|Moda Cad. 14/3 Kadıköy, İstanbul|https://example.org|0532 123 45 67|ada@example.org|İstanbul|34710"
        );
        assert_eq!(splits(text, false)[1].part, Part::Line);
    }

    #[test]
    fn a_colon_alone_makes_no_label() {
        let lines = |text: &str| ways(text).iter().all(|way| way.starts_with("line: "));
        assert!(lines("https://example.org\nhttps://example.com"));
        assert!(lines("12:30 Lunch\n14:00 Call"));
        assert!(lines("He said to all of them at once: yes\nShe said to all of them at once: no"));
        assert!(lines("Name: Ada\nand then\nmuch more\nPhone: 1"), "most lines have no label");
    }

    #[test]
    fn a_list_loses_its_bullets_and_its_title() {
        assert_eq!(ways("- Oat milk\n- Eggs\n- Basil"), ["line: Oat milk|Eggs|Basil"]);
        assert_eq!(ways("Shopping\n• Oat milk\n• Eggs"), ["line: Oat milk|Eggs"]);
        assert_eq!(ways("1. Boil\n2) Stir\n10. Serve"), ["line: Boil|Stir|Serve"]);
        assert_eq!(ways("[ ] Pack\n- [x] Book"), ["line: Pack|Book"]);
        assert_eq!(ways("-5 degrees\n-7 degrees"), ["line: -5 degrees|-7 degrees"]);
        assert_eq!(ways("2026. A year\n1. One"), ["line: 2026. A year|1. One"]);
        assert_eq!(ways("- Milk\nfor the cake\n- Eggs"), ["line: - Milk|for the cake|- Eggs"]);
    }

    #[test]
    fn one_line_is_split_at_its_separators() {
        assert_eq!(ways("ada@example.org; alan@example.org"), ["part: ada@example.org|alan@example.org"]);
        assert_eq!(ways("red | green | blue"), ["part: red|green|blue"]);
        assert_eq!(ways("oat milk, eggs, basil"), ["part: oat milk|eggs|basil"]);
        assert!(ways("Kadıköy, İstanbul").is_empty(), "two words with a comma are mostly one thing");
        assert!(ways("€1,250.00 and 3,5 and 1,000,000").is_empty());
        let sentence =
            "When the rain finally stopped falling over the city, we went out, and nobody came back";
        assert!(ways(sentence).is_empty());
        assert!(ways("Just one thing").is_empty() && ways("").is_empty());
    }

    #[test]
    fn code_has_lines_only() {
        let code = "fn main() {\n    let a: u8 = 1;\n\n    b(a);\t\n}\n";
        let split = splits(code, true);
        assert_eq!(split.len(), 1);
        assert_eq!(split[0].parts, ["fn main() {", "    let a: u8 = 1;", "    b(a);", "}"]);
        assert!(splits("let a = 1; let b = 2;", true).is_empty());
    }

    #[test]
    fn long_texts_are_left_alone() {
        assert!(splits(&"line\n".repeat(MAX_PARTS + 1), false).is_empty());
        assert_eq!(splits(&"line\n".repeat(MAX_PARTS), false)[0].count(), MAX_PARTS);
    }
}
