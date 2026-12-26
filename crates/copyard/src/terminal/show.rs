//! `copyard show`: one clip, byte for byte.

use std::{
    fs,
    io::{self, IsTerminal, Write},
};

use copyard_core::{Format, Kind, Payload};

use super::{Outcome, Stop, arguments::Arguments, clip_id, open_reader};

pub fn run(arguments: &Arguments) -> Outcome {
    let id = clip_id(arguments.word("the number of a clip")?)?;
    let wanted = arguments.value("format").map(format_named).transpose()?;
    let out = arguments.value("out").filter(|file| *file != "-");
    let to_terminal = out.is_none() && io::stdout().is_terminal();

    let store = open_reader()?;
    let row = store.row(id)?;
    if row.sensitive && !arguments.has("reveal") {
        return Err(Stop::WrongUse(format!(
            "Clip {id} looks like a password or key. Add --reveal to print it."
        )));
    }
    let format = wanted.unwrap_or(match row.kind {
        Kind::Image => Format::Png,
        Kind::Files => Format::Files,
        _ => Format::Text,
    });
    if format == Format::Png && to_terminal {
        return Err(Stop::WrongUse(format!(
            "A terminal cannot show an image. Use --out picture.png, or --format text for the words in clip {id}."
        )));
    }
    let content = if format == Format::Text && matches!(row.kind, Kind::Image | Kind::Files) {
        Some(Payload::text(&store.text(id)?)).filter(|text| !text.data.is_empty())
    } else {
        store.payloads(id)?.into_iter().find(|payload| payload.format == format)
    };
    let Some(content) = content else {
        return Err(Stop::NothingFound(format!("Clip {id} has no {}.", name(&format))));
    };
    if let Some(file) = out {
        return fs::write(file, &content.data)
            .map_err(|error| Stop::Failed(format!("{file} could not be written: {error}.")));
    }
    let mut output = io::stdout().lock();
    output.write_all(&content.data)?;
    // Otherwise the prompt would follow right behind the text.
    if to_terminal && !content.data.ends_with(b"\n") {
        output.write_all(b"\n")?;
    }
    Ok(output.flush()?)
}

const FORMATS: [(&str, Format); 5] = [
    ("text", Format::Text),
    ("html", Format::Html),
    ("rtf", Format::Rtf),
    ("png", Format::Png),
    ("files", Format::Files),
];

fn format_named(word: &str) -> Result<Format, Stop> {
    let known = FORMATS.into_iter().find(|(name, _)| name.eq_ignore_ascii_case(word));
    known.map(|(_, format)| format).ok_or_else(|| {
        Stop::WrongUse(format!("“{word}” is not a format. The formats are text, html, rtf, png and files."))
    })
}

fn name(format: &Format) -> &str {
    match format {
        Format::Text => "text",
        Format::Html => "HTML",
        Format::Rtf => "RTF",
        Format::Png => "image",
        Format::Files => "files",
        Format::Other(name) => name,
    }
}
