//! `copyard import` and `copyard export`.

use std::{
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use copyard_core::{
    Store,
    exchange::{
        App, End, Error, Homes, Progress, command,
        summary::{
            arrived, file_name, how_far, left_out, number_of, reading_failed, stayed_behind, writing_failed,
        },
    },
    message::Message,
    settings::Settings,
    time,
};
use copyard_platform::{clock, dirs, instance, others};

use super::{Outcome, Stop, arguments::Arguments, clips_dir, no_such_folder, open_reader};

pub fn import(arguments: &Arguments) -> Outcome {
    let what = arguments.word("the name of a program, a file or a folder")?;
    let settings = Settings::peek(&dirs::data().join("settings.json")).unwrap_or_default().capture;
    let homes = Homes { ditto: others::ditto_database(), ..Homes::here() };
    let mut store = Store::open(&clips_dir())?;
    let mut counter = Counter::default();
    let result = command::import(&mut store, what, &homes, &settings, &mut |progress| {
        counter.show(progress, "Looking through it")
    });
    counter.clear();
    let outcome = result.map_err(|error| match error {
        Error::NotFound(program) => {
            Stop::NothingFound(format!("There are no clips of {program} on this computer."))
        }
        error => Stop::Failed(format!("Nothing came in from {}. {}", name(what), reading_failed(&error))),
    })?;
    // The windows of a running Copyard do not see what another program stores.
    let _ = instance::send(&Message::Changed.to_string());
    let said = format!("{}. {}", arrived(&outcome, &name(what)), stayed_behind(&outcome));
    match outcome.end {
        End::Failed(_) => Err(Stop::Failed(said.trim_end().to_owned())),
        End::Finished | End::Stopped => Ok(writeln!(io::stdout(), "{}", said.trim_end())?),
    }
}

/// "Ditto" for "ditto", and the last part of a path.
fn name(what: &str) -> String {
    let program = App::PROGRAMS.into_iter().find(|app| app.name().eq_ignore_ascii_case(what.trim()));
    match (program, Path::new(what).file_name()) {
        (Some(program), _) => program.name().to_owned(),
        (None, Some(name)) => name.to_string_lossy().into_owned(),
        (None, None) => what.to_owned(),
    }
}

pub fn export(arguments: &Arguments) -> Outcome {
    let now = time::now();
    let offset_minutes = clock::utc_offset_minutes_at(now);
    // In a folder it gets the name the settings would propose.
    let mut path = PathBuf::from(arguments.word("the file to write")?);
    if path.is_dir() {
        path.push(file_name(now, offset_minutes));
    }
    if path.exists() && !arguments.has("replace") {
        return Err(Stop::WrongUse(format!(
            "“{}” is there already. Choose another name, or add --replace.",
            path.display()
        )));
    }
    let store = open_reader()?;
    let (folder, secrets) = (arguments.value("folder"), arguments.has("secrets"));
    let mut counter = Counter::default();
    let result = command::export(&store, &path, folder, secrets, offset_minutes, &mut |progress| {
        counter.show(progress, "Starting")
    });
    counter.clear();
    let exported = match (result, folder) {
        (Ok(exported), _) => exported,
        (Err(Error::NoFolder), Some(name)) => {
            return Err(Stop::WrongUse(no_such_folder(name, &store.groups()?)));
        }
        (Err(error), _) => return Err(Stop::Failed(writing_failed(&error).to_owned())),
    };
    let said = format!("Saved {} in {}, {}", number_of(exported.clips), path.display(), left_out(&exported));
    writeln!(io::stdout(), "{}.", said.trim_end_matches('.'))?;
    Ok(())
}

/// A line that counts while something takes long, only for people.
#[derive(Default)]
struct Counter {
    last: Option<Instant>,
    letters: usize,
}

impl Counter {
    const PAUSE: Duration = Duration::from_millis(100);

    fn show(&mut self, progress: Progress, before: &'static str) {
        let is_soon = self.last.is_some_and(|last| last.elapsed() < Counter::PAUSE);
        if is_soon || !io::stderr().is_terminal() {
            return;
        }
        self.last = Some(Instant::now());
        self.write(&how_far(progress, false, before));
    }

    fn clear(&mut self) {
        if self.letters > 0 {
            self.write("");
            self.write("");
        }
    }

    /// Writes over what the line said before.
    fn write(&mut self, text: &str) {
        let letters = text.chars().count();
        let rest = " ".repeat(self.letters.saturating_sub(letters));
        let _ = write!(io::stderr(), "\r{text}{rest}");
        self.letters = letters;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_source_has_a_name_for_people() {
        for (what, expected) in [
            ("ditto", "Ditto"),
            (" KWIKPASTE ", "KwikPaste"),
            ("a/b/Copyard.zip", "Copyard.zip"),
            ("notes/", "notes"),
        ] {
            assert_eq!(name(what), expected);
        }
    }
}
