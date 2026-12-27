//! Everything in one ZIP file that opens without Copyard, and the way back.
//!
//! `clips.jsonl` has one line for each clip, in the order they were used. Formatted texts,
//! images and everything else that is no plain text are files of their own, named after the
//! clip and sorted into its folders. `copyard.json` knows the folders and their rules.

use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, BufRead, BufReader, BufWriter, Read, Write},
    ops::ControlFlow,
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

use serde::{Deserialize, Serialize};
use zip::{CompressionMethod, DateTime, ZipArchive, ZipWriter, write::SimpleFileOptions};

use super::{App, Error, Found, Item, Progress, Result, Source};
use crate::{
    Capture, ClipId, Condition, Format, Group, GroupColor, GroupId, Kind, Millis, Payload, Scope, SourceApp,
    Store, StoreError,
    store::{Leaver, NewFolder, Newcomer},
    time,
};

const CLIPS: &str = "clips.jsonl";
const ABOUT: &str = "copyard.json";
const README: &str = "README.txt";

/// A newer version is for files an older Copyard would misunderstand. New fields alone are
/// none.
const VERSION: u32 = 1;

/// Browsers take a page without this for something else than UTF-8.
const HTML_START: &str = "<!doctype html><meta charset=\"utf-8\">\n";

/// Nothing larger is read from a file that could come from anywhere.
const MAX_BYTES: u64 = 256 << 20;

/// Characters of a title or text that make the name of a file.
const NAME_CHARS: usize = 60;

#[derive(Serialize, Deserialize)]
struct About {
    version: u32,
    #[serde(default)]
    made: String,
    #[serde(default)]
    clips: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    newest: Option<String>,
    #[serde(default)]
    folders: Vec<Folder>,
}

#[derive(Serialize, Deserialize)]
struct Folder {
    path: Vec<String>,
    #[serde(default)]
    color: Option<GroupColor>,
    #[serde(default)]
    auto: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rules: Vec<Condition>,
}

/// One line of the list. Everything but the text may be missing.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Line {
    copied: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    used: Option<String>,
    #[serde(skip_serializing_if = "is_zero")]
    uses: u32,
    kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    app: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    app_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    page: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    folder: Vec<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pinned: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    text_in_image: Option<String>,
    formats: Vec<Stored>,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    r#type: String,
    /// Without a file it is the text of the line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    file: Option<String>,
}

fn is_zero(number: &u32) -> bool {
    *number == 0
}

/// What to take along.
#[derive(Clone, Copy, Debug)]
pub struct Export {
    pub scope: Scope,
    /// Texts that look like passwords and keys come along too.
    pub secrets: bool,
    /// The difference between local time and UTC, for the times of the files.
    pub offset_minutes: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Exported {
    pub clips: u64,
    pub folders: u64,
    /// Clips that look like passwords and stayed behind.
    pub secrets: u64,
    /// Clips whose content could not be read.
    pub broken: u64,
    /// The size of the file.
    pub bytes: u64,
}

/// Writes a part of the history into a ZIP file. It appears under its name when it is
/// complete, and an older file of that name stays until then.
///
/// Only reads, so a store from [`Store::open_reader`] on another thread will do.
pub fn export(
    store: &Store,
    path: &Path,
    options: &Export,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(Progress),
) -> Result<Exported> {
    let mut unfinished = path.as_os_str().to_owned();
    unfinished.push(".part");
    let unfinished = PathBuf::from(unfinished);
    let written = write(store, &unfinished, options, stop, progress)
        .and_then(|exported| fs::rename(&unfinished, path).map(|()| exported).map_err(Error::from));
    if written.is_err() {
        let _ = fs::remove_file(&unfinished);
    }
    written
}

fn write(
    store: &Store,
    path: &Path,
    options: &Export,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(Progress),
) -> Result<Exported> {
    let groups = leaving_groups(store, options.scope)?;
    let rules = store.rules()?;
    let clips = store.clips_in(options.scope)?;
    let mut exporter = Exporter {
        store,
        options,
        folders: groups.iter().map(|(group, path)| (group.id, path.clone())).collect(),
        zip: ZipWriter::new(BufWriter::new(fs::File::create(path)?)),
        names: Names::default(),
        files: HashMap::new(),
    };
    let mut exported = Exported { folders: groups.len() as u64, ..Exported::default() };
    let steps = 2 * clips.len();
    let mut step = |number: usize| {
        if stop.load(Ordering::Relaxed) {
            return Err(Error::Stopped);
        }
        if number.is_multiple_of(256) || number == steps {
            progress(Progress { done: number as u64 / 2, total: clips.len() as u64 });
        }
        Ok(())
    };

    // The files come first, because only one part of a ZIP file can be written at a time.
    for (number, clip) in clips.iter().enumerate() {
        step(number)?;
        exporter.write_files(*clip)?;
    }
    let mut newest = None;
    exporter.start(CLIPS, None, true)?;
    for (number, clip) in clips.iter().enumerate() {
        step(clips.len() + number)?;
        match exporter.write_line(*clip)? {
            Written::Yes(used_at) => {
                exported.clips += 1;
                newest = newest.max(Some(used_at));
            }
            Written::Secret => exported.secrets += 1,
            Written::Broken => exported.broken += 1,
        }
    }
    let folders = groups.into_iter().map(|(group, path)| Folder {
        path,
        color: Some(group.color),
        auto: group.auto,
        rules: rules.iter().filter(|rule| rule.group == group.id).map(|rule| rule.when.clone()).collect(),
    });
    let about = About {
        version: VERSION,
        made: time::stamp(time::now()),
        clips: exported.clips,
        newest: newest.map(time::stamp),
        folders: folders.collect(),
    };
    exporter.start(ABOUT, None, false)?;
    serde_json::to_writer_pretty(&mut exporter.zip, &about).map_err(io::Error::from)?;
    exporter.start(README, None, false)?;
    exporter.zip.write_all(readme(&exported).replace('\n', "\r\n").as_bytes())?;

    let file = exporter.zip.finish()?.into_inner().map_err(io::IntoInnerError::into_error)?;
    file.sync_all()?;
    exported.bytes = file.metadata()?.len();
    step(steps)?;
    Ok(exported)
}

/// The folders that come along, with their paths. A folder that is taken along alone is the
/// outermost one afterwards.
fn leaving_groups(store: &Store, scope: Scope) -> Result<Vec<(Group, Vec<String>)>> {
    let mut paths: HashMap<GroupId, Vec<String>> = HashMap::new();
    let mut leaving = Vec::new();
    // Parents come before their children.
    for group in store.groups()? {
        let outer = group.parent.and_then(|parent| paths.get(&parent));
        let is_chosen = match scope {
            Scope::All | Scope::Pinned | Scope::For(_) => true,
            Scope::Ungrouped => false,
            // They come along with the folders they are in.
            Scope::Topic(_) => true,
            Scope::Group(chosen) => group.id == chosen || outer.is_some(),
        };
        if !is_chosen {
            continue;
        }
        let path: Vec<String> =
            outer.into_iter().flatten().cloned().chain([group.name.to_string()]).collect();
        paths.insert(group.id, path.clone());
        leaving.push((group, path));
    }
    Ok(leaving)
}

enum Written {
    /// When the clip was last used.
    Yes(Millis),
    Secret,
    Broken,
}

struct Exporter<'a> {
    store: &'a Store,
    options: &'a Export,
    folders: HashMap<GroupId, Vec<String>>,
    zip: ZipWriter<BufWriter<fs::File>>,
    names: Names,
    /// The files of each clip that has some, by their format. The same content can be copied
    /// again with other formats before its line is written.
    files: HashMap<ClipId, Vec<(Format, String)>>,
}

impl Exporter<'_> {
    fn write_files(&mut self, id: ClipId) -> Result<()> {
        let Some(clip) = self.leaver(id)? else { return Ok(()) };
        if clip.sensitive && !self.options.secrets {
            return Ok(());
        }
        let folder = self.folder(&clip);
        let mut name = None;
        for format in &clip.formats {
            let is_text = *format == main_format(clip.kind);
            // A text that is no UTF-8 cannot stand in the list.
            if is_text && self.text(id, format)?.is_some() {
                continue;
            }
            let Some(data) = unless_gone(self.store.payload(id, format))?.flatten() else { continue };
            let name = match &name {
                Some(name) => name,
                None => name.insert(self.name(id, &clip)?),
            };
            let path = self.names.path(&folder, name, ending(format));
            self.start(&path, Some((clip.clip.capture.at, data.len())), *format != Format::Png)?;
            if *format == Format::Html {
                self.zip.write_all(HTML_START.as_bytes())?;
            }
            self.zip.write_all(&data)?;
            self.files.entry(id).or_default().push((format.clone(), path));
        }
        Ok(())
    }

    fn write_line(&mut self, id: ClipId) -> Result<Written> {
        let Some(clip) = self.leaver(id)? else { return Ok(Written::Broken) };
        if clip.sensitive && !self.options.secrets {
            return Ok(Written::Secret);
        }
        let folder = self.folder(&clip);
        let mut files = self.files.remove(&id).unwrap_or_default();
        let main = main_format(clip.kind);
        let mut text = None;
        let mut formats = Vec::new();
        for format in &clip.formats {
            let file = files.iter().position(|(of, _)| of == format).map(|at| files.swap_remove(at).1);
            if file.is_none() {
                // Only the text can stand in the list. Any other format has lost its content.
                if *format != main {
                    continue;
                }
                text = self.text(id, format)?;
                if text.is_none() {
                    continue;
                }
            }
            formats.push(Stored { r#type: format.as_str().to_owned(), file });
        }
        if formats.is_empty() {
            return Ok(Written::Broken);
        }
        let Leaver { clip, kind, .. } = clip;
        let used_at = clip.used_at.unwrap_or(clip.capture.at);
        let (app, app_id) = clip.capture.source.map(|app| (app.name, app.key)).unzip();
        let line = Line {
            copied: time::stamp(clip.capture.at),
            used: (used_at != clip.capture.at).then(|| time::stamp(used_at)),
            uses: clip.uses,
            kind: kind.label().to_lowercase(),
            app,
            app_id,
            page: clip.capture.source_url,
            title: clip.title,
            note: clip.note,
            folder,
            pinned: clip.pinned,
            text,
            text_in_image: clip.image_text,
            formats,
        };
        serde_json::to_writer(&mut self.zip, &line).map_err(io::Error::from)?;
        self.zip.write_all(b"\n")?;
        Ok(Written::Yes(used_at))
    }

    /// `None` when the clip was deleted meanwhile.
    fn leaver(&self, id: ClipId) -> Result<Option<Leaver>> {
        unless_gone(self.store.leaver(id))
    }

    fn folder(&self, clip: &Leaver) -> Vec<String> {
        clip.group.and_then(|group| self.folders.get(&group)).cloned().unwrap_or_default()
    }

    fn text(&self, id: ClipId, format: &Format) -> Result<Option<String>> {
        let data = unless_gone(self.store.payload(id, format))?.flatten();
        Ok(data.and_then(|data| String::from_utf8(data).ok()))
    }

    /// What the files of a clip are called: its title, the start of its text or, for an
    /// image, its size.
    fn name(&self, id: ClipId, clip: &Leaver) -> Result<String> {
        if clip.sensitive {
            return Ok("Password".to_owned());
        }
        if let Some(title) = &clip.clip.title {
            return Ok(file_name(title));
        }
        if let Some((width, height)) = clip.image {
            return Ok(format!("Image {width} x {height}"));
        }
        let text = self.text(id, &main_format(clip.kind))?.unwrap_or_default();
        let line = text.lines().find(|line| !line.trim().is_empty()).unwrap_or(clip.kind.label());
        // Of a path only the last part says something.
        let line =
            if clip.kind == Kind::Files { line.rsplit(['\\', '/']).next().unwrap_or(line) } else { line };
        Ok(file_name(line))
    }

    fn start(&mut self, name: &str, clip: Option<(Millis, usize)>, pack: bool) -> Result<()> {
        let method = if pack { CompressionMethod::Deflated } else { CompressionMethod::Stored };
        let at = clip.map_or_else(time::now, |(at, _)| at);
        // The list can grow beyond the 4 GB of an ordinary entry.
        let is_large = clip.is_none_or(|(_, bytes)| bytes >= 1 << 31);
        let options = SimpleFileOptions::default()
            .compression_method(method)
            .last_modified_time(file_time(at, self.options.offset_minutes))
            .large_file(is_large);
        self.zip.start_file(name, options)?;
        Ok(())
    }
}

/// The names in use so far.
#[derive(Default)]
struct Names {
    /// In small letters, because some systems do not tell the difference.
    taken: HashMap<String, u32>,
    all: HashSet<String>,
}

impl Names {
    /// A path nothing has yet, with a number behind the name if it needs one.
    fn path(&mut self, folder: &[String], name: &str, ending: &str) -> String {
        let folder: String = folder.iter().map(|name| file_name(name) + "/").collect();
        let wanted = format!("files/{folder}{name}");
        let last = self.taken.entry(format!("{wanted}.{ending}").to_lowercase()).or_default();
        loop {
            *last += 1;
            let path = match *last {
                1 => format!("{wanted}.{ending}"),
                number => format!("{wanted} {number}.{ending}"),
            };
            if self.all.insert(path.to_lowercase()) {
                return path;
            }
        }
    }
}

/// The format that stands as text in the list. An image has none.
fn main_format(kind: Kind) -> Format {
    if kind == Kind::Files { Format::Files } else { Format::Text }
}

fn ending(format: &Format) -> &'static str {
    match format {
        Format::Text | Format::Files => "txt",
        Format::Html => "html",
        Format::Rtf => "rtf",
        Format::Png => "png",
        Format::Other(_) => "bin",
    }
}

/// A name every system accepts, from words that can contain anything.
fn file_name(words: &str) -> String {
    let is_bad = |c: char| {
        c.is_control() || "<>:\"/\\|?*\u{200e}\u{200f}".contains(c) || ('\u{202a}'..='\u{202e}').contains(&c)
    };
    let clean: String = words.chars().map(|c| if is_bad(c) { ' ' } else { c }).collect();
    let mut name = String::new();
    for word in clean.split_whitespace() {
        if !name.is_empty() {
            name.push(' ');
        }
        name.push_str(word);
        if name.chars().count() > NAME_CHARS {
            break;
        }
    }
    let name: String = name.chars().take(NAME_CHARS).collect();
    let name = name.trim_matches(['.', ' ']);
    let first = name.split('.').next().unwrap_or_default().trim().to_lowercase();
    let is_device = matches!(&*first, "con" | "prn" | "aux" | "nul")
        || (first.len() == 4 && (first.starts_with("com") || first.starts_with("lpt")));
    match name {
        "" => "Clip".to_owned(),
        name if is_device => format!("{name}_"),
        name => name.to_owned(),
    }
}

/// Deleting a clip while it is being written is no error.
fn unless_gone<T>(result: std::result::Result<T, StoreError>) -> Result<Option<T>> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(StoreError::Missing) => Ok(None),
        // Its file is gone, which costs only this one format.
        Err(StoreError::File(error)) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// ZIP files have local times without saying of which place.
fn file_time(at: Millis, offset_minutes: i32) -> DateTime {
    let stamp = time::stamp(at + Millis::from(offset_minutes) * 60_000);
    let part = |from: usize, to: usize| {
        stamp.get(from..to).and_then(|digits| digits.parse::<u16>().ok()).unwrap_or(0)
    };
    let small = |from: usize| part(from, from + 2) as u8;
    DateTime::from_date_and_time(part(0, 4), small(5), small(8), small(11), small(14), small(17))
        .unwrap_or_default()
}

fn readme(exported: &Exported) -> String {
    let secrets = match exported.secrets {
        0 => String::new(),
        1 => "One clip that looks like a password was left out.\n".to_owned(),
        number => format!("{number} clips that look like passwords were left out.\n"),
    };
    format!(
        "Clips from Copyard\n\
         \n\
         files        Images and formatted texts, sorted into your folders.\n\
         clips.jsonl  Every clip as one line of JSON in UTF-8, the oldest first: when it was\n\
         \x20            copied, the app and the page it is from, title, note, folder and text.\n\
         copyard.json Your folders with their colours and rules.\n\
         \n\
         To bring everything back, open the settings of Copyard, go to Import and export, and\n\
         choose this ZIP file. Any text editor or script can read it as well.\n\
         {secrets}"
    )
}

pub fn is_zip(path: &Path) -> io::Result<bool> {
    let mut start = Vec::new();
    fs::File::open(path)?.take(4).read_to_end(&mut start)?;
    Ok(start == b"PK\x03\x04")
}

/// Whether a folder is what comes out of such a ZIP file.
pub fn is_unpacked(dir: &Path) -> bool {
    dir.join(CLIPS).is_file()
}

/// An export, still packed or not.
pub struct Archive {
    path: PathBuf,
    parts: Parts,
    about: About,
}

enum Parts {
    Zip(ZipArchive<BufReader<fs::File>>),
    Dir(PathBuf),
}

impl Parts {
    fn open(path: &Path) -> Result<Parts> {
        if path.is_dir() {
            return Ok(Parts::Dir(path.to_owned()));
        }
        Ok(Parts::Zip(ZipArchive::new(BufReader::new(fs::File::open(path)?))?))
    }

    fn part(&mut self, name: &str) -> Option<Box<dyn Read + '_>> {
        match self {
            Parts::Zip(zip) => Some(Box::new(zip.by_name(name).ok()?)),
            Parts::Dir(dir) => {
                let name = Some(Path::new(name)).filter(|name| is_inside(name))?;
                Some(Box::new(fs::File::open(dir.join(name)).ok()?))
            }
        }
    }

    fn read(&mut self, name: &str) -> Option<Vec<u8>> {
        let mut data = Vec::new();
        self.part(name)?.take(MAX_BYTES).read_to_end(&mut data).ok()?;
        ((data.len() as u64) < MAX_BYTES).then_some(data)
    }
}

/// Whether a file that an export names is one of its own. Has to be known before the file is
/// opened: for one on another computer, Windows signs in there.
fn is_inside(name: &Path) -> bool {
    name.components().all(|part| matches!(part, Component::Normal(_)))
}

impl Archive {
    pub fn open(path: &Path) -> Result<Archive> {
        let mut parts = Parts::open(path)?;
        if parts.part(CLIPS).is_none() {
            return Err(Error::Unknown(path.to_owned()));
        }
        let about = parts.read(ABOUT).and_then(|json| serde_json::from_slice::<About>(&json).ok());
        let about = about.unwrap_or(About {
            version: VERSION,
            made: String::new(),
            clips: 0,
            newest: None,
            folders: Vec::new(),
        });
        if about.version > VERSION {
            return Err(Error::TooNew);
        }
        Ok(Archive { path: path.to_owned(), parts, about })
    }

    fn item(&mut self, line: &[u8]) -> Item {
        let Ok(line) = serde_json::from_slice::<Line>(line) else { return Item::Broken };
        let mut payloads = Vec::new();
        for stored in &line.formats {
            let format = Format::parse(&stored.r#type);
            let data = match (&stored.file, &line.text) {
                (Some(file), _) => self.parts.read(file),
                (None, text) => text.as_ref().map(|text| text.clone().into_bytes()),
            };
            let Some(mut data) = data else { continue };
            if format == Format::Html && data.starts_with(HTML_START.as_bytes()) {
                data.drain(..HTML_START.len());
            }
            payloads.push(Payload::new(format, data));
        }
        // Someone may have written the list by hand.
        if line.formats.is_empty() {
            payloads.extend(line.text.as_deref().map(Payload::text));
        }
        if payloads.is_empty() {
            return Item::Broken;
        }
        let source =
            line.app.map(|name| SourceApp { key: line.app_id.unwrap_or_else(|| name.to_lowercase()), name });
        Item::clip(Newcomer {
            capture: Capture {
                payloads,
                source,
                source_url: line.page,
                at: time::parse_stamp(&line.copied).unwrap_or(0),
            },
            used_at: line.used.as_deref().and_then(time::parse_stamp),
            uses: line.uses,
            title: line.title,
            note: line.note,
            pinned: line.pinned,
            folder: line.folder,
            image_text: line.text_in_image,
        })
    }
}

impl Source for Archive {
    fn found(&self) -> Result<Found> {
        Ok(Found {
            app: App::Copyard,
            path: self.path.clone(),
            clips: self.about.clips,
            folders: self.about.folders.len() as u64,
            newest: self.about.newest.as_deref().and_then(time::parse_stamp),
            bytes: self.path.metadata().map_or(0, |file| file.len()),
        })
    }

    fn folders(&mut self) -> Result<Vec<NewFolder>> {
        let folders = std::mem::take(&mut self.about.folders).into_iter();
        Ok(folders
            .map(|folder| NewFolder {
                path: folder.path,
                color: folder.color,
                auto: folder.auto,
                rules: folder.rules,
            })
            .collect())
    }

    fn clips(&mut self, take: &mut dyn FnMut(Item) -> ControlFlow<()>) -> Result<()> {
        // The list is read while other parts are, so it is opened a second time.
        let mut list = Parts::open(&self.path)?;
        let mut list = BufReader::new(list.part(CLIPS).ok_or_else(|| Error::Unknown(self.path.clone()))?);
        let mut line = Vec::new();
        loop {
            line.clear();
            if (&mut list).take(MAX_BYTES).read_until(b'\n', &mut line)? == 0 {
                return Ok(());
            }
            if line.trim_ascii().is_empty() {
                continue;
            }
            if take(self.item(&line)).is_break() {
                return Ok(());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_export_only_names_files_of_its_own() {
        assert!(is_inside(Path::new("files/Work/a.png")));
        for name in ["../a.png", "files/../../a.png", "/a.png", "//server/share/a.png"] {
            assert!(!is_inside(Path::new(name)), "{name}");
        }
        #[cfg(windows)]
        for name in [r"\\server\share\a.png", r"\\.\pipe\a", r"C:\a.png", "C:a.png", r"files\..\..\a.png"] {
            assert!(!is_inside(Path::new(name)), "{name}");
        }
    }
}
