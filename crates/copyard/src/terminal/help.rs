//! All commands with their options, and the text about them.

use std::io::{self, Write};

use super::{Outcome, Stop, Style, line};

pub struct Command {
    pub word: &'static str,
    /// What follows the word, for people.
    usage: &'static str,
    line: &'static str,
    more: &'static str,
    pub options: &'static [Opt],
    examples: &'static [&'static str],
}

pub struct Opt {
    pub name: &'static str,
    pub takes: Takes,
    line: &'static str,
}

#[derive(Clone, Copy)]
pub enum Takes {
    Nothing,
    /// A value, and the word for it in the help.
    Value(&'static str),
}

const fn value(name: &'static str, what: &'static str, line: &'static str) -> Opt {
    Opt { name, takes: Takes::Value(what), line }
}

const fn switch(name: &'static str, line: &'static str) -> Opt {
    Opt { name, takes: Takes::Nothing, line }
}

const FILTERS: &[Opt] = &[
    value("limit", "number", "How many clips, 20 if you do not say. 0 means all"),
    value(
        "type",
        "type",
        "Text, link, email, phone, color, code, image or files. Can be given more than once",
    ),
    value("folder", "name", "Only this folder and the ones inside it"),
    value("app", "name", "Only what was copied from this app"),
    value("since", "time", "today, yesterday, 12h, 7d or 4w"),
    switch("json", "One JSON object per line, for other programs"),
];

const COMMANDS: &[Command] = &[
    Command {
        word: "list",
        usage: "[filters]",
        line: "Show the newest clips",
        more: "The number in front of a clip is what the other commands take. When a program reads the \
               output, texts are not shortened to the width of the terminal, but they still end after \
               400 characters. “copyard show” gives the whole text.",
        options: FILTERS,
        examples: &["copyard list --limit 5", "copyard list --type image --since today"],
    },
    Command {
        word: "search",
        usage: "<words> [filters]",
        line: "Find clips",
        more: "Finds clips with all the words, in their text, title, note, app or the site they were copied on. \
               The filters of the search field work too: type:, app:, in:, since: and is:pinned. When no clip has \
               the words, a terminal shows what they mean, as in “links from yesterday”. Files and other programs \
               only get clips that have them.\n\
               Every JSON object has id, type, text, complete, title, app, site, folder, pinned, hidden, copied_at, \
               used_at, chars, lines, bytes, width, height, files and language. What a clip does not have is null. \
               Text is at most 400 characters around the first hit, and complete says whether that is all of it. In a password or key \
               the text, its size and the site are null.",
        options: FILTERS,
        examples: &[
            "copyard search invoice --since 4w",
            "copyard search links from yesterday",
            "copyard search in:Work type:link --json",
        ],
    },
    Command {
        word: "show",
        usage: "<number>",
        line: "Print a clip",
        more: "Prints the text exactly as it was copied. Files are printed as a list of their paths.",
        options: &[
            value("format", "format", "text, html, rtf, png or files"),
            value("out", "file", "Write to this file. An image needs this, or a program that reads it"),
            switch("reveal", "Print the clip even if it looks like a password or key"),
        ],
        examples: &["copyard show 1042 > notes.txt", "copyard show 1040 --out picture.png"],
    },
    Command {
        word: "copy",
        usage: "<number>",
        line: "Put a clip back on the clipboard",
        more: "The running Copyard does this, with all formats of the clip.",
        options: &[],
        examples: &["copyard copy 1042"],
    },
    Command {
        word: "add",
        usage: "[text]",
        line: "Put a text into the history",
        more: "Without a text it reads standard input, and leaves out the line break at the end. The clipboard \
               stays as it is. Prints the number of the clip.",
        options: &[
            value("title", "title", "A name for the clip"),
            value("folder", "name", "The folder it goes into"),
        ],
        examples: &["copyard add \"See you at 5\" --title Reply", "git log -1 | copyard add --folder Work"],
    },
    Command {
        word: "folders",
        usage: "",
        line: "Show the folders",
        more: "Every folder with the number of clips in it, without those in the folders inside.",
        options: &[switch("json", "One JSON object per line, for other programs")],
        examples: &["copyard folders"],
    },
    Command {
        word: "import",
        usage: "<source>",
        line: "Bring in clips from elsewhere",
        more: "The source is ditto, ecopaste, kwikpaste, copyq or maccy for the clips of that program on \
               this computer, the file of “copyard export”, or a folder with texts and pictures.\n\
               What the history has already does not come in twice. The settings can take out again what came \
               in, under Import and export.",
        options: &[],
        examples: &["copyard import ditto", "copyard import \"Copyard 2026-12-26.zip\""],
    },
    Command {
        word: "export",
        usage: "<file>",
        line: "Write all clips to a ZIP file",
        more: "Texts, pictures and folders come along as ordinary files that open without Copyard. For a folder \
               instead of a file, the ZIP file gets the day in its name.",
        options: &[
            value("folder", "name", "Only this folder and the ones inside it"),
            switch("secrets", "Passwords and keys too. Whoever has the file can read them"),
            switch("replace", "Write over a file that is there"),
        ],
        examples: &["copyard export clips.zip", "copyard export . --folder Work"],
    },
    Command {
        word: "mcp",
        usage: "",
        line: "Let an AI assistant search the history",
        more: "Assistants start this themselves and talk to it over standard input and output, in the Model \
               Context Protocol. It answers only after you allow it in the settings, under Assistants. \
               Passwords, keys and clips from excluded apps are never given out.",
        options: &[value(
            "setup",
            "assistant",
            "Print what connects an assistant: claude-desktop, claude-code, codex or cursor",
        )],
        examples: &["copyard mcp --setup claude-code"],
    },
];

/// The words that a running Copyard, or one that starts now, does something for.
pub const ORDERS: &[(&str, &str)] = &[
    ("open", "Open the panel"),
    ("hybrid", "Open the panel with folders, cards and details"),
    ("compact", "Open the panel with one line for every clip"),
    ("toggle", "Open the panel, or close it"),
    ("close", "Close the panel"),
    ("stack", "Start or stop collecting copies in a stack"),
    ("paste-plain", "Paste the newest clip without formatting"),
    ("pause", "Pause recording, or go on"),
    ("screenshot", "Take a picture of a part of the screen"),
    ("read-screen", "Copy the words in a part of the screen"),
    ("settings", "Open the settings"),
    ("guide", "Show what Copyard can do"),
    ("quit", "Quit Copyard"),
];

pub fn command(word: &str) -> Option<&'static Command> {
    COMMANDS.iter().find(|command| command.word == word)
}

pub fn is_order(word: &str) -> bool {
    ORDERS.iter().any(|(order, _)| *order == word)
}

/// What to say about a word that is not a command.
pub fn unknown(word: &str) -> String {
    let known = COMMANDS.iter().map(|command| command.word);
    let known = known.chain(ORDERS.iter().map(|(order, _)| *order)).chain(["help", "version"]);
    let closest = known.map(|known| (distance(word, known), known)).min();
    match closest {
        Some((distance, known)) if distance <= 2 && distance < known.len() => {
            format!("Copyard does not know “{word}”. Did you mean “copyard {known}”?")
        }
        _ => format!("Copyard does not know “{word}”. “copyard help” lists all commands."),
    }
}

/// How many letters have to be added, removed or changed to get from one word to the other.
fn distance(one: &str, other: &str) -> usize {
    let other: Vec<char> = other.chars().collect();
    let mut row: Vec<usize> = (0..=other.len()).collect();
    for (number, letter) in one.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = number + 1;
        for place in 0..other.len() {
            let changed = diagonal + usize::from(letter != other[place]);
            diagonal = row[place + 1];
            row[place + 1] = changed.min(row[place] + 1).min(diagonal + 1);
        }
    }
    row[other.len()]
}

pub(super) fn print(word: Option<&str>) -> Outcome {
    let style = Style::of_output();
    let text = match word {
        None => overview(style),
        Some(word) => match (command(word), ORDERS.iter().find(|(order, _)| *order == word)) {
            (Some(command), _) => explain(command, style),
            (_, Some((order, line))) => format!("copyard {order}\n\n{line}.\n"),
            _ => return Err(Stop::WrongUse(unknown(word))),
        },
    };
    Ok(io::stdout().write_all(text.as_bytes())?)
}

fn overview(style: Style) -> String {
    let mut text = format!("{}\n", style.paint("1", "The history"));
    table(&mut text, COMMANDS.iter().map(|command| (usage(command), command.line)), style);
    text += &format!("\n{}\n", style.paint("1", "The windows"));
    table(&mut text, ORDERS.iter().map(|(order, line)| (format!("copyard {order}"), *line)), style);
    text +=
        "\n“copyard help <command>” says more about a command. Without any word, Copyard opens its panel.\n";
    text
}

fn usage(command: &Command) -> String {
    format!("copyard {} {}", command.word, command.usage).trim_end().to_owned()
}

fn table<'a>(text: &mut String, rows: impl Iterator<Item = (String, &'a str)>, style: Style) {
    const COLUMN: usize = 36;
    for (left, right) in rows {
        let space = line::fill(&left, COLUMN - 2);
        *text += &format!("  {}{space}{right}\n", style.paint("36", &left));
    }
}

fn explain(command: &Command, style: Style) -> String {
    let columns = style.width.unwrap_or(100).clamp(40, 100);
    let mut text = format!("{}\n\n{}.\n", style.paint("1", &usage(command)), command.line);
    for paragraph in command.more.lines().filter(|paragraph| !paragraph.is_empty()) {
        text += &format!("{}\n", wrapped(paragraph, columns));
    }
    if !command.options.is_empty() {
        text += "\n";
        let options = command.options.iter().map(|option| match option.takes {
            Takes::Nothing => (format!("--{}", option.name), option.line),
            Takes::Value(what) => (format!("--{} <{what}>", option.name), option.line),
        });
        table(&mut text, options, style);
    }
    if !command.examples.is_empty() {
        text += "\n";
        for example in command.examples {
            text += &format!("  {}\n", style.dim(example));
        }
    }
    text
}

fn wrapped(text: &str, columns: usize) -> String {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let last = lines.last_mut().expect("there is always a line");
        if !last.is_empty() && line::width(last) + line::width(word) >= columns {
            lines.push(word.to_owned());
        } else {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(word);
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wrong_word_gets_a_hint() {
        assert!(unknown("serch").contains("“copyard search”"));
        assert!(unknown("toogle").contains("“copyard toggle”"));
        assert!(unknown("banana").contains("“copyard help”"));
        assert!(unknown("exprt").contains("“copyard export”"));
        assert_eq!((distance("list", "list"), distance("", "list"), distance("lits", "list")), (0, 4, 2));
    }

    #[test]
    fn everything_has_a_help_that_fits() {
        for command in COMMANDS {
            let text = explain(command, Style { width: Some(80), colors: false });
            assert!(text.starts_with(&format!("copyard {}", command.word)));
            assert!(!text.contains("—") && !text.contains("  \n"));
        }
        let text = overview(Style::default());
        assert!(text.contains("copyard search") && text.contains("copyard toggle"));
        assert!(text.lines().all(|line| line::width(line) <= 100), "{text}");
    }
}
