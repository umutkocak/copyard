//! What follows a command: words and options.

use super::{
    Stop,
    help::{Command, Takes},
};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Arguments {
    pub words: Vec<String>,
    options: Vec<(&'static str, String)>,
}

impl Arguments {
    /// Whether a switch like `--json` was given.
    pub fn has(&self, name: &str) -> bool {
        self.options.iter().any(|(option, _)| *option == name)
    }

    /// The value of an option. If it was given twice, the last one counts.
    pub fn value(&self, name: &str) -> Option<&str> {
        self.options.iter().rfind(|(option, _)| *option == name).map(|(_, value)| value.as_str())
    }

    pub fn values<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        self.options.iter().filter(move |(option, _)| *option == name).map(|(_, value)| value.as_str())
    }

    /// The only word, for commands that take one.
    pub fn word(&self, what: &str) -> Result<&str, Stop> {
        match self.words.as_slice() {
            [word] => Ok(word),
            _ => Err(Stop::WrongUse(format!("This command takes {what}."))),
        }
    }

    pub fn no_words(&self) -> Result<(), Stop> {
        match self.words.first() {
            None => Ok(()),
            Some(word) => Err(Stop::WrongUse(format!("This command takes no words, but got “{word}”."))),
        }
    }
}

/// Takes `--limit 5` and `--limit=5`. Behind `--` everything is a word.
pub fn parse(raw: &[String], command: &Command) -> Result<Arguments, Stop> {
    let mut arguments = Arguments::default();
    let mut rest = raw.iter();
    while let Some(argument) = rest.next() {
        if argument == "--" {
            arguments.words.extend(rest.cloned());
            break;
        }
        // A single dash stands for standard input.
        let Some(name) = argument.strip_prefix('-').filter(|name| !name.is_empty()) else {
            arguments.words.push(argument.clone());
            continue;
        };
        let (name, given) = match name.split_once('=') {
            Some((name, value)) => (name, Some(value.to_owned())),
            None => (name, None),
        };
        let name = name.strip_prefix('-').unwrap_or(if name == "n" { "limit" } else { name });
        let Some(option) = command.options.iter().find(|option| option.name == name) else {
            return Err(Stop::WrongUse(format!(
                "“{argument}” is not an option of “copyard {0}”. “copyard help {0}” lists them.",
                command.word
            )));
        };
        let value = match (option.takes, given) {
            (Takes::Nothing, None) => String::new(),
            (Takes::Nothing, Some(_)) => {
                return Err(Stop::WrongUse(format!("--{name} takes no value.")));
            }
            (Takes::Value(_), Some(value)) => value,
            (Takes::Value(what), None) => rest
                .next()
                .cloned()
                .ok_or_else(|| Stop::WrongUse(format!("--{name} needs a value: --{name} <{what}>.")))?,
        };
        arguments.options.push((option.name, value));
    }
    Ok(arguments)
}

#[cfg(test)]
mod tests {
    use super::{super::help, *};

    fn parsed(raw: &str) -> Result<Arguments, Stop> {
        let raw: Vec<String> = raw.split(' ').filter(|word| !word.is_empty()).map(str::to_owned).collect();
        parse(&raw, help::command("search").unwrap())
    }

    #[test]
    fn options_and_words_can_be_mixed() {
        let arguments = parsed("harbour --limit 5 type:link --json --app=Google -n 7 -- --json -x").unwrap();
        assert_eq!(arguments.words, ["harbour", "type:link", "--json", "-x"]);
        assert_eq!(arguments.value("limit"), Some("7"));
        assert_eq!(arguments.value("app"), Some("Google"));
        assert!(arguments.has("json") && !arguments.has("folder"));
        assert_eq!(parsed("-").unwrap().words, ["-"]);
    }

    #[test]
    fn mistakes_are_told_in_one_sentence() {
        for (raw, words) in [
            ("--limt 5", "“--limt” is not an option"),
            ("--json=yes", "--json takes no value"),
            ("--limit", "--limit <number>"),
            ("-x", "“-x” is not an option"),
        ] {
            let Err(Stop::WrongUse(text)) = parsed(raw) else { panic!("{raw}") };
            assert!(text.contains(words) && !text.contains('\n'), "{text}");
        }
    }
}
