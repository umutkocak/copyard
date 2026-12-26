//! Copyard in the terminal: commands that read the history and add to it. Nothing here
//! starts the interface.

mod arguments;
mod exchange;
pub mod help;
mod line;
mod list;
mod mcp;
mod send;
mod show;

use std::{
    io::{self, ErrorKind, IsTerminal, Write},
    path::PathBuf,
};

use copyard_core::{App, ClipId, Group, Store, StoreError, words::capitalized};
use copyard_platform::{console, dirs};

/// Exit codes. 0 means that it worked.
pub const NOTHING_FOUND: i32 = 1;
pub const WRONG_USE: i32 = 2;
pub const FAILED: i32 = 3;

/// Why a command ends early, in one sentence for people.
#[derive(Debug, PartialEq, Eq)]
enum Stop {
    NothingFound(String),
    WrongUse(String),
    Failed(String),
    /// Whoever read the output has seen enough.
    NobodyReads,
}

type Outcome = Result<(), Stop>;

impl From<StoreError> for Stop {
    fn from(error: StoreError) -> Stop {
        match error {
            StoreError::Missing => Stop::NothingFound("There is no such clip.".to_owned()),
            error => Stop::Failed(sentence(&error.to_string())),
        }
    }
}

impl From<io::Error> for Stop {
    fn from(error: io::Error) -> Stop {
        match error.kind() {
            ErrorKind::BrokenPipe => Stop::NobodyReads,
            _ => Stop::Failed(format!("The output could not be written: {error}.")),
        }
    }
}

/// Runs the command in `arguments` and returns its exit code. `None` when they are for the
/// app with its windows.
pub fn run(arguments: &[String]) -> Option<i32> {
    let (word, rest) = arguments.split_first()?;
    let outcome = match word.as_str() {
        // Options are written by the system when it starts Copyard.
        word if word.starts_with('-') && !is_help(word) && !is_version(word) => return None,
        word if help::is_order(word) && !rest.iter().any(|argument| is_help(argument)) => return None,
        _ => {
            console::attach();
            start(word, rest)
        }
    };
    Some(finish(outcome))
}

fn finish(outcome: Outcome) -> i32 {
    let (code, text) = match outcome {
        Ok(()) | Err(Stop::NobodyReads) => return 0,
        Err(Stop::NothingFound(text)) => (NOTHING_FOUND, text),
        Err(Stop::WrongUse(text)) => (WRONG_USE, text),
        Err(Stop::Failed(text)) => (FAILED, text),
    };
    let _ = writeln!(io::stderr(), "{text}");
    code
}

fn start(word: &str, rest: &[String]) -> Outcome {
    match word {
        word if is_version(word) => {
            return Ok(writeln!(io::stdout(), "Copyard {}", env!("CARGO_PKG_VERSION"))?);
        }
        // Without `--help` this would be for the app.
        word if help::is_order(word) => return help::print(Some(word)),
        word if word == "help" || is_help(word) => return help::print(rest.first().map(String::as_str)),
        _ => {}
    }
    let Some(command) = help::command(word) else {
        return Err(Stop::WrongUse(help::unknown(word)));
    };
    if rest.iter().take_while(|argument| *argument != "--").any(|argument| is_help(argument)) {
        return help::print(Some(word));
    }
    let arguments = arguments::parse(rest, command)?;
    match command.word {
        "list" | "search" => list::run(&arguments, command.word == "search"),
        "show" => show::run(&arguments),
        "copy" => send::copy(&arguments),
        "add" => send::add(&arguments),
        "folders" => list::folders(&arguments),
        "import" => exchange::import(&arguments),
        "export" => exchange::export(&arguments),
        "mcp" => mcp::run(&arguments),
        _ => Err(Stop::WrongUse(help::unknown(word))),
    }
}

fn is_version(argument: &str) -> bool {
    matches!(argument, "version" | "--version" | "-V")
}

fn is_help(argument: &str) -> bool {
    matches!(argument, "--help" | "-h" | "/?")
}

fn clips_dir() -> PathBuf {
    dirs::data().join("clips")
}

/// The clips, read only, whether Copyard is running or not.
fn open_reader() -> Result<Store, Stop> {
    let clips = clips_dir();
    if !clips.join("clips.db").exists() {
        return Err(Stop::NothingFound("There are no clips yet.".to_owned()));
    }
    match Store::open_reader(&clips) {
        // Copyard was updated and has not been started since.
        Err(StoreError::TooOld) => {
            drop(Store::open(&clips)?);
            Ok(Store::open_reader(&clips)?)
        }
        store => Ok(store?),
    }
}

fn clip_id(word: &str) -> Result<ClipId, Stop> {
    let number = word.strip_prefix('#').unwrap_or(word).parse();
    number.map(ClipId).map_err(|_| {
        Stop::WrongUse(format!("“{word}” is not the number of a clip. “copyard list” shows the numbers."))
    })
}

/// The folder or app whose name fits best, the way the search field finds it.
fn named_folder<'a>(name: &str, groups: &'a [Group]) -> Option<&'a Group> {
    let query = search_in(&format!("in:{}", line::quoted(name)), &[], groups);
    match query.scope {
        copyard_core::Scope::Group(id) => groups.iter().find(|group| group.id == id),
        _ => None,
    }
}

fn search_in(words: &str, apps: &[App], groups: &[Group]) -> copyard_core::Query {
    copyard_core::search::parse(words, &Default::default(), apps, groups, copyard_core::time::now())
}

fn no_such_folder(name: &str, groups: &[Group]) -> String {
    let names: Vec<&str> = groups.iter().map(|group| &*group.name).collect();
    match names.as_slice() {
        [] => format!("There is no folder “{name}”, and no other one yet."),
        names => format!("There is no folder “{name}”. There are: {}.", names.join(", ")),
    }
}

/// How standard output wants its text.
#[derive(Clone, Copy, Debug, Default)]
struct Style {
    /// The columns of the terminal. `None` when a file or a program reads the output.
    width: Option<usize>,
    colors: bool,
}

impl Style {
    fn of_output() -> Style {
        if !io::stdout().is_terminal() {
            return Style::default();
        }
        let wants_colors = std::env::var_os("NO_COLOR").is_none_or(|value| value.is_empty());
        Style { width: Some(console::width().unwrap_or(80)), colors: wants_colors && console::allow_colors() }
    }

    /// `text` in the colour with this number, if there are colours.
    fn paint(self, code: &str, text: &str) -> String {
        if self.colors && !text.is_empty() { format!("\x1b[{code}m{text}\x1b[0m") } else { text.to_owned() }
    }

    fn dim(self, text: &str) -> String {
        self.paint("2", text)
    }
}

/// An error of the store starts with a small letter and has no full stop.
fn sentence(error: &str) -> String {
    format!("{}.", capitalized(error.trim_end_matches('.')))
}
