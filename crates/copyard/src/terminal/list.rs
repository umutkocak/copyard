//! `copyard list`, `copyard search` and `copyard folders`.

use std::{
    collections::HashMap,
    io::{self, BufWriter, Write},
};

use copyard_core::{
    App, ClipRow, Group, GroupId, Kind, Millis, Query, Scope, Store,
    meaning::{self, Sense},
    search, time,
};
use copyard_platform::clock;
use serde::Serialize;

use super::{
    Outcome, Stop, Style, arguments::Arguments, line, named_folder, no_such_folder, open_reader, search_in,
};
use crate::{
    clip::when,
    phrase::{Phrase, quoted},
};

/// Clips that are shown without `--limit`.
const USUAL: usize = 20;
/// Clips that are read at once.
const STEP: usize = 500;

pub const HIDDEN: &str = "Password or key";

/// The names that belong to the numbers in a clip.
struct Names {
    apps: Vec<App>,
    groups: Vec<Group>,
}

impl Names {
    fn app(&self, row: &ClipRow) -> Option<&str> {
        self.apps.iter().find(|app| Some(app.id) == row.app).map(|app| &*app.name)
    }

    fn folder(&self, row: &ClipRow) -> Option<&str> {
        self.groups.iter().find(|group| Some(group.id) == row.group).map(|group| &*group.name)
    }

    /// The app or the folder that was understood.
    fn of(&self, sense: &Sense) -> &str {
        match sense {
            Sense::App(id) => self.apps.iter().find(|app| app.id == *id).map(|app| &*app.name),
            Sense::Folder(id) => self.groups.iter().find(|group| group.id == *id).map(|group| &*group.name),
            _ => None,
        }
        .unwrap_or_default()
    }

    /// The search for `words`, with their filters, within `base`.
    fn query(&self, words: &str, base: &Query) -> Query {
        search::parse(words, base, &self.apps, &self.groups, time::now())
    }
}

pub fn run(arguments: &Arguments, needs_words: bool) -> Outcome {
    if needs_words && arguments.words.is_empty() {
        return Err(Stop::WrongUse("“copyard search” needs words to look for.".to_owned()));
    }
    let limit = match arguments.value("limit").map(str::parse::<usize>) {
        None => USUAL,
        Some(Ok(0)) => usize::MAX,
        Some(Ok(limit)) => limit,
        Some(Err(_)) => return Err(Stop::WrongUse("--limit takes a number.".to_owned())),
    };
    let store = open_reader()?;
    let names = Names { apps: store.apps()?, groups: store.groups()? };
    let (words, base) = (line::search_text(&arguments.words), base(arguments, &names)?);
    let query = names.query(&words, &base);
    let mut output = BufWriter::new(io::stdout().lock());
    if arguments.has("json") {
        let count = write_json(&store, &query, limit, &names, &mut output)?;
        output.flush()?;
        return if count == 0 { Err(nothing_found()) } else { Ok(()) };
    }
    let style = Style::of_output();
    let count = write_table(&store, &query, limit, &names, style, &mut output)?;
    // A program that reads the output counts on hits only.
    if count == 0 && style.width.is_some() && !words.is_empty() {
        let (sentence, query) = meant(&store, &names, &words, &base)?;
        let Some(query) = query else { return Err(Stop::NothingFound(sentence)) };
        writeln!(output, "{sentence}")?;
        write_table(&store, &query, limit, &names, style, &mut output)?;
        return Ok(output.flush()?);
    }
    output.flush()?;
    if count == 0 { Err(nothing_found()) } else { Ok(()) }
}

fn nothing_found() -> Stop {
    Stop::NothingFound("Nothing found.".to_owned())
}

/// What was meant with words that no clip has, as a sentence, and the search for that if it finds
/// something. The panel does the same.
fn meant(store: &Store, names: &Names, words: &str, base: &Query) -> Result<(String, Option<Query>), Stop> {
    let plain = names.query(words, base);
    let apps: Vec<App> = names.apps.iter().filter(|app| app.count > 0).cloned().collect();
    let mut meaning = meaning::read(words, &apps, &names.groups, &when::calendar(time::now()));
    // What the options say already is no news.
    meaning.senses.retain(|sense| {
        let mut query = plain.clone();
        sense.narrow(&mut query);
        query != plain
    });
    let mut understood = names.query(&meaning.rest, base);
    meaning.senses.iter().for_each(|sense| sense.narrow(&mut understood));

    let phrase = |is_one| Phrase::new(&meaning, is_one, base, |sense| names.of(sense).to_owned());
    if !meaning.is_empty() {
        let says = match store.page(&understood, 0, 1)?.total {
            0 => None,
            1 => Some(format!("This is the only {}", phrase(true))),
            _ => Some(format!("These are {}", phrase(false))),
        };
        if let Some(says) = says {
            return Ok((format!("Nothing contains {}. {says}.", quoted(words)), Some(understood)));
        }
    }
    for query in [&understood, &plain] {
        if let Some(close) = store.close_to(query)? {
            let (word, query) = close.words[0].clone();
            let typed = quoted(&close.typed);
            return Ok((format!("Nothing contains {typed}. These clips have “{word}”."), Some(query)));
        }
    }
    let sentence = match meaning.is_empty() {
        true => format!("Nothing contains {}.", quoted(words)),
        false => format!("Nothing contains {}. There are no {} either.", quoted(words), phrase(false)),
    };
    Ok((sentence, None))
}

/// The filters in the options.
fn base(arguments: &Arguments, names: &Names) -> Result<Query, Stop> {
    let mut base = Query::default();
    let understood = |filter: &str, value: &str| {
        let query = search_in(&format!("{filter}:{}", line::quoted(value)), &names.apps, &names.groups);
        query.text.is_empty().then_some(query)
    };
    for value in arguments.values("type") {
        let kinds = understood("type", value).ok_or_else(|| {
            Stop::WrongUse(format!(
                "There is no type “{value}”. The types are text, link, email, phone, color, code, image and files."
            ))
        })?;
        base.kinds.0 |= kinds.kinds.0;
    }
    if let Some(name) = arguments.value("folder") {
        let folder = named_folder(name, &names.groups)
            .ok_or_else(|| Stop::WrongUse(no_such_folder(name, &names.groups)))?;
        base.scope = Scope::Group(folder.id);
    }
    if let Some(name) = arguments.value("app") {
        base.app = understood("app", name)
            .ok_or_else(|| Stop::WrongUse(format!("No clips come from an app named “{name}”.")))?
            .app;
    }
    if let Some(value) = arguments.value("since") {
        base.since = understood("since", value)
            .ok_or_else(|| {
                Stop::WrongUse("--since takes today, yesterday, or a span such as 12h, 7d or 4w.".to_owned())
            })?
            .since;
    }
    Ok(base)
}

// For programs

/// One clip for other programs. These names are documented and must not change.
#[derive(Serialize)]
struct ClipJson<'a> {
    id: i64,
    #[serde(rename = "type")]
    kind: String,
    text: Option<&'a str>,
    /// Whether `text` is all of it.
    complete: bool,
    title: Option<&'a str>,
    app: Option<&'a str>,
    site: Option<&'a str>,
    folder: Option<&'a str>,
    pinned: bool,
    hidden: bool,
    copied_at: String,
    used_at: String,
    chars: Option<u32>,
    lines: Option<u32>,
    bytes: Option<u64>,
    width: Option<u32>,
    height: Option<u32>,
    files: Option<u32>,
    language: Option<&'a str>,
}

impl<'a> ClipJson<'a> {
    fn new(row: &'a ClipRow, names: &'a Names) -> ClipJson<'a> {
        // The size of a password says something about it, and so does the site it belongs to.
        let open = !row.sensitive;
        ClipJson {
            id: row.id.0,
            kind: row.kind.label().to_lowercase(),
            text: open.then_some(&*row.preview),
            complete: open && row.preview.chars().count() == row.chars as usize,
            title: row.title.as_deref(),
            app: names.app(row),
            site: row.site.as_deref().filter(|_| open),
            folder: names.folder(row),
            pinned: row.pinned,
            hidden: row.sensitive,
            copied_at: time::iso(row.copied_at),
            used_at: time::iso(row.used_at),
            chars: open.then_some(row.chars),
            lines: open.then_some(row.lines),
            bytes: open.then_some(row.size),
            width: row.image.map(|(width, _)| width),
            height: row.image.map(|(_, height)| height),
            files: (row.kind == Kind::Files).then_some(row.files),
            language: row.language.as_deref(),
        }
    }
}

fn write_json(
    store: &Store,
    query: &Query,
    limit: usize,
    names: &Names,
    output: &mut impl Write,
) -> Result<usize, Stop> {
    let mut count = 0;
    while count < limit {
        let wanted = STEP.min(limit - count);
        let rows = store.page(query, count, wanted)?.rows;
        for row in &rows {
            write_object(&ClipJson::new(row, names), output)?;
        }
        count += rows.len();
        if rows.len() < wanted {
            break;
        }
    }
    Ok(count)
}

fn write_object(object: &impl Serialize, output: &mut impl Write) -> Outcome {
    let json = serde_json::to_string(object).map_err(io::Error::from)?;
    // PowerShell reads what programs print in an old code page.
    let json = if cfg!(windows) { line::ascii_json(&json) } else { json };
    Ok(writeln!(output, "{json}")?)
}

// For people

/// One clip as the cells of a table.
struct Cells {
    id: String,
    when: String,
    kind: &'static str,
    app: String,
    folder: String,
    title: String,
    text: String,
    is_hidden: bool,
}

impl Cells {
    fn new(row: &ClipRow, names: &Names, now: Millis) -> Cells {
        Cells {
            id: row.id.to_string(),
            when: time::relative(row.used_at, now, clock::utc_offset_minutes_at(row.used_at)),
            kind: row.kind.label(),
            app: line::one_line(names.app(row).unwrap_or_default()),
            folder: line::one_line(names.folder(row).unwrap_or_default()),
            title: line::one_line(row.title.as_deref().unwrap_or_default()),
            text: words(row),
            is_hidden: row.sensitive,
        }
    }
}

/// What a clip is, in one line.
fn words(row: &ClipRow) -> String {
    if row.sensitive {
        return HIDDEN.to_owned();
    }
    let text = line::one_line(&row.preview);
    match row.kind {
        Kind::Image => {
            let (width, height) = row.image.unwrap_or_default();
            format!("{width} × {height}  {text}").trim_end().to_owned()
        }
        Kind::Files => {
            let first = line::one_line(row.preview.lines().next().unwrap_or_default());
            if row.files > 1 { format!("{first} and {} more", row.files - 1) } else { first }
        }
        _ => text,
    }
}

const GAP: &str = "  ";
const MAX_NAME: usize = 18;
/// Below this, names make room for the text.
const MIN_TEXT: usize = 28;

/// How wide each column is. 0 leaves one out.
struct Columns {
    id: usize,
    when: usize,
    kind: usize,
    app: usize,
    folder: usize,
    text: usize,
}

impl Columns {
    fn new(rows: &[Cells], width: Option<usize>) -> Columns {
        let widest =
            |cell: fn(&Cells) -> &str| rows.iter().map(|row| line::width(cell(row))).max().unwrap_or(0);
        let mut columns = Columns {
            id: widest(|row| &row.id),
            when: widest(|row| &row.when),
            kind: widest(|row| row.kind),
            app: widest(|row| &row.app),
            folder: widest(|row| &row.folder),
            text: usize::MAX,
        };
        let Some(width) = width else { return columns };
        columns.app = columns.app.min(MAX_NAME);
        columns.folder = columns.folder.min(MAX_NAME);
        // The last column of a terminal stays free, because some break the line there.
        let left = |columns: &Columns| {
            let others = [columns.id, columns.when, columns.kind, columns.app, columns.folder];
            let gaps = others.iter().filter(|column| **column > 0).count() * GAP.len();
            (width - 1).saturating_sub(others.iter().sum::<usize>() + gaps)
        };
        if left(&columns) < MIN_TEXT {
            columns.app = 0;
        }
        if left(&columns) < MIN_TEXT {
            columns.folder = 0;
        }
        if left(&columns) < MIN_TEXT {
            columns.kind = 0;
        }
        columns.text = left(&columns).max(8);
        columns
    }
}

fn write_table(
    store: &Store,
    query: &Query,
    limit: usize,
    names: &Names,
    style: Style,
    output: &mut impl Write,
) -> Result<usize, Stop> {
    let now = time::now();
    let page = store.page(query, 0, limit)?;
    let rows: Vec<Cells> = page.rows.iter().map(|row| Cells::new(row, names, now)).collect();
    let columns = Columns::new(&rows, style.width);
    for row in &rows {
        writeln!(output, "{}", table_line(row, &columns, &query.text, style))?;
    }
    if style.width.is_some() && page.total > rows.len() {
        // The total of a long search is an estimate.
        let about = if query.text.is_empty() { "" } else { "about " };
        let text = format!("{} of {about}{} clips. --limit shows more.", rows.len(), page.total);
        writeln!(output, "{}", style.dim(&text))?;
    }
    Ok(rows.len())
}

fn table_line(row: &Cells, columns: &Columns, query: &str, style: Style) -> String {
    let mut line = line::fill(&row.id, columns.id) + &style.paint("36", &row.id);
    for (cell, width) in [
        (row.when.as_str(), columns.when),
        (row.kind, columns.kind),
        (&row.app, columns.app),
        (&row.folder, columns.folder),
    ] {
        if width > 0 {
            let cell = line::cut(cell, width);
            line += &format!("{GAP}{}{}", style.dim(&cell), line::fill(&cell, width));
        }
    }
    line += GAP;
    let title = line::cut(&row.title, columns.text);
    line += &style.paint("1", &title);
    let mut left = columns.text.saturating_sub(line::width(&title));
    if !title.is_empty() {
        if left < GAP.len() + 4 {
            return line;
        }
        line += GAP;
        left -= GAP.len();
    }
    let text = line::cut(&row.text, left);
    line += &if row.is_hidden { style.paint("3", &text) } else { marked(&text, query, style) };
    line
}

/// The text with the words of the search in another colour.
fn marked(text: &str, query: &str, style: Style) -> String {
    if !style.colors || query.is_empty() {
        return text.to_owned();
    }
    let mut marked = String::new();
    let mut end = 0;
    for range in search::matches(text, query) {
        marked += &text[end..range.start];
        marked += &style.paint("1;33", &text[range.clone()]);
        end = range.end;
    }
    marked + &text[end..]
}

// Folders

#[derive(Serialize)]
struct FolderJson<'a> {
    id: i64,
    name: &'a str,
    /// The names of the folders around it, the outermost first.
    inside: Vec<&'a str>,
    clips: u32,
}

pub fn folders(arguments: &Arguments) -> Outcome {
    arguments.no_words()?;
    let groups = open_reader()?.groups()?;
    let style = Style::of_output();
    let mut output = BufWriter::new(io::stdout().lock());
    let tree = tree(&groups);
    let widest = tree.iter().map(|(group, inside)| 2 * inside.len() + line::width(&group.name)).max();
    for (group, inside) in &tree {
        if arguments.has("json") {
            let folder =
                FolderJson { id: group.id.0, name: &group.name, inside: inside.clone(), clips: group.count };
            write_object(&folder, &mut output)?;
            continue;
        }
        let name = format!("{}{}", "  ".repeat(inside.len()), line::one_line(&group.name));
        let space = line::fill(&name, widest.unwrap_or(0));
        let clips = if group.count == 1 { "1 clip".to_owned() } else { format!("{} clips", group.count) };
        writeln!(output, "{name}{space}{GAP}{}", style.dim(&clips))?;
    }
    output.flush()?;
    if tree.is_empty() { Err(Stop::NothingFound("There are no folders yet.".to_owned())) } else { Ok(()) }
}

/// Every folder right before the ones inside it, with the names of those around it.
pub fn tree(groups: &[Group]) -> Vec<(&Group, Vec<&str>)> {
    fn walk<'a>(
        parent: Option<GroupId>,
        around: &[&'a str],
        children: &HashMap<Option<GroupId>, Vec<&'a Group>>,
        tree: &mut Vec<(&'a Group, Vec<&'a str>)>,
    ) {
        for group in children.get(&parent).into_iter().flatten() {
            tree.push((group, around.to_vec()));
            let around: Vec<&str> = around.iter().copied().chain([&*group.name]).collect();
            walk(Some(group.id), &around, children, tree);
        }
    }
    let mut children: HashMap<Option<GroupId>, Vec<&Group>> = HashMap::new();
    for group in groups {
        // An assistant may see an inner folder without the one around it.
        let parent = group.parent.filter(|parent| groups.iter().any(|group| group.id == *parent));
        children.entry(parent).or_default().push(group);
    }
    for siblings in children.values_mut() {
        siblings.sort_by_key(|group| group.position);
    }
    let mut tree = Vec::new();
    walk(None, &[], &children, &mut tree);
    tree
}

#[cfg(test)]
mod tests {
    use copyard_core::{Capture, GroupColor, SourceApp, settings};

    use super::*;

    const HOUR: Millis = 60 * 60 * 1000;
    const TOKEN: &str = concat!("ghp_", "16C7e42F292c6912E7710c838347Ae178B4a");

    /// Three clips: a long text, a password with a title, and a link in a folder.
    fn store() -> (Store, Names) {
        let mut store = Store::in_memory().unwrap();
        let now = time::now();
        let source = |name: &str| Some(SourceApp { key: name.to_lowercase(), name: name.to_owned() });
        let long = format!("The harbour\nis quiet \u{1b}[31mtonight {}", "word ".repeat(40));
        let clips = [
            (long.as_str(), source("Notes"), 5 * HOUR),
            (TOKEN, source("Terminal"), 3 * HOUR),
            ("https://example.com/harbour", source("A browser with a long name"), 0),
        ];
        for (text, source, ago) in clips {
            let capture = Capture { source, ..Capture::text(text, now - ago) };
            store.ingest(&capture, &settings::Capture::default()).unwrap();
        }
        let folder = store.add_group("Work", GroupColor::Blue, None).unwrap();
        store.set_group(&[copyard_core::ClipId(3)], Some(folder)).unwrap();
        store.set_title(copyard_core::ClipId(2), "Build server").unwrap();
        let names = Names { apps: store.apps().unwrap(), groups: store.groups().unwrap() };
        (store, names)
    }

    fn table(query: &str, style: Style) -> String {
        let (store, names) = store();
        let query = search_in(query, &names.apps, &names.groups);
        let mut output = Vec::new();
        write_table(&store, &query, 20, &names, style, &mut output).unwrap();
        String::from_utf8(output).unwrap()
    }

    #[test]
    fn a_table_fits_the_terminal() {
        let text = table("", Style { width: Some(80), colors: false });
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "3  Just now  Link  A browser with a…   Work  https://example.com/harbour");
        assert_eq!(lines[1], "2  3 h ago   Text  Terminal                  Build server  Password or key");
        assert!(lines[2].ends_with('…') && lines.iter().all(|line| line::width(line) < 80), "{text}");
        for width in [20, 40, 60, 200] {
            let text = table("", Style { width: Some(width), colors: false });
            assert!(text.lines().all(|line| line::width(line) < width.max(30)), "{text}");
        }
    }

    #[test]
    fn a_program_gets_the_text_without_cuts_or_colors() {
        let text = table("tonight", Style::default());
        assert!(text.contains("The harbour is quiet [31mtonight word word"), "{text}");
        assert!(!text.contains(['…', '\u{1b}']) && text.lines().count() == 1);
    }

    #[test]
    fn hits_are_marked() {
        let text = table("harbour type:link", Style { width: Some(90), colors: true });
        assert!(text.contains("https://example.com/\u{1b}[1;33mharbour\u{1b}[0m"), "{text}");
        assert!(text.starts_with("\u{1b}[36m3\u{1b}[0m"), "{text}");
    }

    #[test]
    fn words_that_no_clip_has_are_understood() {
        let (store, names) = store();
        let meant = |words: &str, base: Query| {
            let (sentence, query) = meant(&store, &names, words, &base).unwrap();
            let rows = query.map(|query| store.page(&query, 0, 9).unwrap().rows).unwrap_or_default();
            (sentence, rows.iter().map(|row| row.id.0).collect::<Vec<_>>())
        };
        let only = |text: &str| format!("Nothing contains {text}");
        for (words, sentence, clips) in [
            ("links in work", "“links in work”. This is the only link in Work.", &[3][..]),
            ("texts from notes", "“texts from notes”. This is the only text from Notes.", &[1]),
            ("harbor", "“harbor”. These clips have “harbour”.", &[3, 1]),
            ("images from notes", "“images from notes”. There are no images from Notes either.", &[]),
            ("xylophone", "“xylophone”.", &[]),
        ] {
            assert_eq!(meant(words, Query::default()), (only(sentence), clips.to_vec()));
        }
        // An option says it already.
        let links = Query { kinds: copyard_core::KindSet::of(&[Kind::Link]), ..Query::default() };
        assert_eq!(meant("links", links).0, only("“links”."));
    }

    #[test]
    fn json_keeps_passwords_to_itself() {
        let (store, names) = store();
        let mut output = Vec::new();
        assert_eq!(write_json(&store, &Query::default(), 2, &names, &mut output).unwrap(), 2);
        let output = String::from_utf8(output).unwrap();
        let clips: Vec<serde_json::Value> =
            output.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
        assert_eq!(clips[0]["text"], "https://example.com/harbour");
        assert_eq!((&clips[0]["type"], &clips[0]["folder"]), (&"link".into(), &"Work".into()));
        assert_eq!(clips[0]["complete"], true);
        assert_eq!(clips[1]["hidden"], true);
        for unknown in ["text", "chars", "lines", "bytes"] {
            assert!(clips[1][unknown].is_null(), "{unknown}");
        }
        assert!(!output.contains("ghp_"));
    }

    #[test]
    fn folders_come_as_a_tree() {
        let mut store = Store::in_memory().unwrap();
        let one = store.add_group("One", GroupColor::Blue, None).unwrap();
        store.add_group("Two", GroupColor::Blue, None).unwrap();
        let inner = store.add_group("Inner", GroupColor::Blue, Some(one)).unwrap();
        store.add_group("Core", GroupColor::Blue, Some(inner)).unwrap();
        let groups = store.groups().unwrap();
        let names: Vec<_> =
            tree(&groups).iter().map(|(group, inside)| (&*group.name, inside.join("/"))).collect();
        let expected = [("One", ""), ("Inner", "One"), ("Core", "One/Inner"), ("Two", "")]
            .map(|(a, b)| (a, b.to_owned()));
        assert_eq!(names, expected);
        assert_eq!(tree(&groups[2..]).len(), groups.len() - 2);
    }
}
