//! `copyard copy` and `copyard add`, which need the running Copyard if there is one.

use std::{
    io::{self, IsTerminal, Read, Write},
    thread,
    time::{Duration, Instant},
};

use copyard_core::{
    ClipId, Query, Store,
    message::Message,
    secrets,
    settings::Settings,
    store::{Ingested, NewClip},
    time,
};
use copyard_platform::{
    dirs,
    instance::{self, Sent},
};

use super::{
    Outcome, Stop, arguments::Arguments, clip_id, clips_dir, named_folder, no_such_folder, open_reader,
};

pub fn copy(arguments: &Arguments) -> Outcome {
    let id = clip_id(arguments.word("the number of a clip")?)?;
    open_reader()?.row(id)?;
    match instance::send(&Message::Copy(id).to_string()) {
        Sent::Delivered => {}
        Sent::NotRunning => {
            return Err(Stop::Failed(
                "Copyard is not running, and only it can fill the clipboard. Start it and try again."
                    .to_owned(),
            ));
        }
        Sent::NoAnswer => return Err(no_answer()),
    }
    if io::stdout().is_terminal() {
        writeln!(io::stdout(), "Clip {id} is on the clipboard.")?;
    }
    Ok(())
}

pub fn add(arguments: &Arguments) -> Outcome {
    let text = match arguments.words.as_slice() {
        [] => from_input()?,
        [dash] if dash == "-" => from_input()?,
        words => words.join(" "),
    };
    let folder = match arguments.value("folder") {
        None => None,
        Some(name) => {
            // Without any history there are no folders either.
            let groups = open_reader().ok().map(|store| store.groups()).transpose()?.unwrap_or_default();
            let folder = named_folder(name, &groups).map(|group| group.id);
            Some(folder.ok_or_else(|| Stop::WrongUse(no_such_folder(name, &groups)))?)
        }
    };
    let title = arguments.value("title").map(str::to_owned);
    let id = save(NewClip { text, title, folder, assistant: None, at: time::now() })?;
    let mut output = io::stdout();
    if output.is_terminal() {
        writeln!(output, "Added as clip {id}.")?;
    } else {
        writeln!(output, "{id}")?;
    }
    Ok(())
}

fn from_input() -> Result<String, Stop> {
    let mut input = io::stdin();
    if input.is_terminal() {
        return Err(Stop::WrongUse(
            "“copyard add” needs a text, or standard input to read it from.".to_owned(),
        ));
    }
    let mut bytes = Vec::new();
    input
        .read_to_end(&mut bytes)
        .map_err(|error| Stop::Failed(format!("Standard input could not be read: {error}.")))?;
    let text =
        String::from_utf8(bytes).map_err(|_| Stop::Failed("Standard input is not UTF-8 text.".to_owned()))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let text = text.strip_suffix('\n').map_or(text, |text| text.strip_suffix('\r').unwrap_or(text));
    Ok(text.to_owned())
}

/// Puts a text into the history, through the running Copyard if there is one.
pub fn save(clip: NewClip) -> Result<ClipId, Stop> {
    let settings = match Settings::peek(&dirs::data().join("settings.json")) {
        // Without them nobody knows what an assistant must not see.
        None if clip.assistant.is_some() => {
            return Err(Stop::Failed("The settings of Copyard cannot be read right now.".to_owned()));
        }
        settings => settings.unwrap_or_default(),
    };
    if clip.text.trim().is_empty() {
        return Err(Stop::WrongUse("There is no text to add.".to_owned()));
    }
    let max = settings.capture.max_text;
    if max > 0 && clip.text.len() as u64 > max {
        let limit = time::bytes(max);
        return Err(Stop::Failed(format!("The text is longer than the {limit} that Copyard keeps.")));
    }
    if settings.capture.skip_secrets && secrets::detect(&clip.text).is_some() {
        return Err(Stop::Failed(
            "This looks like a password or key, and Copyard is set not to keep those.".to_owned(),
        ));
    }
    let at = clip.at;
    match instance::send(&Message::Add(clip.clone()).to_string()) {
        Sent::Delivered => find_saved(at),
        Sent::NoAnswer => Err(no_answer()),
        Sent::NotRunning => match Store::open(&clips_dir())?.save(&clip, &settings)? {
            Ingested::Added(row) | Ingested::Bumped(row) => Ok(row.id),
            Ingested::Skipped(_) => Err(Stop::Failed("Copyard did not keep this text.".to_owned())),
        },
    }
}

/// Waits for the clip the running Copyard was sent. It stores the moment it was given.
fn find_saved(at: i64) -> Result<ClipId, Stop> {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(4) {
        if let Ok(store) = open_reader() {
            // Something else that was copied in the same moment moves it down a little.
            let newest = store.page(&Query { since: Some(at - 1), ..Query::default() }, 0, 50)?.rows;
            if let Some(row) = newest.iter().find(|row| row.copied_at == at) {
                return Ok(row.id);
            }
        }
        thread::sleep(Duration::from_millis(5));
    }
    Err(Stop::Failed("Copyard took the text but did not store it.".to_owned()))
}

fn no_answer() -> Stop {
    Stop::Failed("Copyard is running but does not answer.".to_owned())
}
