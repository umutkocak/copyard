//! A folder with texts and pictures. Its folders become folders, and the name of a file
//! becomes the title of the clip unless the text begins with it.
//!
//! This is also how clips come over from programs that can only save them as files, such as
//! ClipClip.

use std::{
    ffi::OsStr,
    fs,
    ops::ControlFlow,
    path::{Path, PathBuf},
    time::SystemTime,
};

use super::{App, Error, Found, Item, Picture, Result, Source, formats};
use crate::{Capture, Format, Millis, Payload, store::Newcomer};

/// Folders deeper than this are left out.
const MAX_DEPTH: usize = 32;

/// Files are not counted further than this, so that nobody waits for a whole disk.
const MAX_FILES: usize = 200_000;

/// A larger file is no clip.
const MAX_BYTES: u64 = 256 << 20;

const TEXTS: [&str; 24] = [
    "txt", "text", "md", "markdown", "log", "csv", "tsv", "json", "xml", "yaml", "yml", "toml", "ini", "sql",
    "js", "ts", "css", "py", "rs", "c", "cs", "java", "ps1", "sh",
];

#[derive(Clone, Copy, PartialEq)]
enum Content {
    Text,
    Html,
    Rtf,
    Image,
    /// A link that was saved as a file.
    Link,
}

struct File {
    path: PathBuf,
    folder: Vec<String>,
    content: Content,
    changed: Millis,
    bytes: u64,
}

pub struct Files {
    dir: PathBuf,
    files: Vec<File>,
}

impl Files {
    pub fn open(dir: &Path) -> Result<Files> {
        let mut files = Files { dir: dir.to_owned(), files: Vec::new() };
        files.look_into(dir, &mut Vec::new())?;
        if files.files.is_empty() {
            return Err(Error::Unknown(dir.to_owned()));
        }
        Ok(files)
    }

    fn look_into(&mut self, dir: &Path, folder: &mut Vec<String>) -> Result<()> {
        let mut entries: Vec<fs::DirEntry> = fs::read_dir(dir)?.flatten().collect();
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            // A link could lead anywhere, even back to here.
            let Ok(kind) = entry.file_type() else { continue };
            let name = entry.file_name().to_string_lossy().into_owned();
            if kind.is_symlink() || name.starts_with(['.', '$']) || self.files.len() >= MAX_FILES {
                continue;
            }
            if kind.is_dir() {
                if folder.len() < MAX_DEPTH {
                    folder.push(name);
                    // A folder nobody may open is no reason to leave out the others.
                    let _ = self.look_into(&entry.path(), folder);
                    folder.pop();
                }
            } else if let (Some(content), Ok(about)) = (content(&entry.path()), entry.metadata()) {
                let changed =
                    about.modified().ok().and_then(|at| at.duration_since(SystemTime::UNIX_EPOCH).ok());
                self.files.push(File {
                    path: entry.path(),
                    folder: folder.clone(),
                    content,
                    changed: changed.map_or(0, |at| at.as_millis() as Millis),
                    bytes: about.len(),
                });
            }
        }
        Ok(())
    }
}

fn content(path: &Path) -> Option<Content> {
    let ending = path.extension().and_then(OsStr::to_str)?.to_lowercase();
    match &*ending {
        "html" | "htm" => Some(Content::Html),
        "rtf" => Some(Content::Rtf),
        "url" | "webloc" => Some(Content::Link),
        ending if TEXTS.contains(&ending) => Some(Content::Text),
        ending if formats::is_image_ending(ending) => Some(Content::Image),
        _ => None,
    }
}

impl File {
    fn read(&self) -> Item {
        if self.bytes > MAX_BYTES {
            return Item::TooLarge;
        }
        let Ok(data) = fs::read(&self.path) else { return Item::Broken };
        let mut picture = None;
        let mut payloads = Vec::new();
        match self.content {
            Content::Text => payloads.push(Payload::text(&formats::any_text(&data))),
            Content::Html => payloads.push(Payload::new(Format::Html, formats::any_text(&data).into_bytes())),
            Content::Rtf => payloads.push(Payload::new(Format::Rtf, formats::trim_zeros(&data))),
            Content::Image => picture = Some(Picture::File(data)),
            Content::Link => match address(&formats::any_text(&data)) {
                Some(address) => payloads.push(Payload::text(&address)),
                None => return Item::Broken,
            },
        }
        let capture = Capture { payloads, source: None, source_url: None, at: self.changed };
        let title = self.title(&capture);
        Item::Clip(
            Box::new(Newcomer { title, folder: self.folder.clone(), ..Newcomer::new(capture) }),
            picture,
        )
    }

    /// The name of the file, unless it only repeats how the text begins.
    fn title(&self, capture: &Capture) -> Option<String> {
        let name = self.path.file_stem()?.to_string_lossy().trim().to_owned();
        let text = capture.payload(&Format::Text).and_then(Payload::as_str).unwrap_or_default();
        (!is_start(&name, text)).then_some(name)
    }
}

/// Whether the text begins with these words, however they are written.
pub fn is_start(words: &str, text: &str) -> bool {
    let letters = |text: &str| -> String {
        text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).take(200).collect()
    };
    letters(&text[..text.floor_char_boundary(2_000)]).starts_with(&letters(words))
}

/// Where a saved link leads: a line on Windows, part of a small XML file on macOS.
fn address(text: &str) -> Option<String> {
    let address = text.lines().find_map(|line| line.trim().strip_prefix("URL=")).or_else(|| {
        let (_, rest) = text.split_once("<string>")?;
        Some(rest.split_once("</string>")?.0)
    })?;
    (!address.trim().is_empty()).then(|| address.trim().replace("&amp;", "&"))
}

impl Source for Files {
    fn found(&self) -> Result<Found> {
        let mut folders: Vec<&Vec<String>> = self.files.iter().map(|file| &file.folder).collect();
        folders.sort();
        folders.dedup();
        Ok(Found {
            app: App::Folder,
            path: self.dir.clone(),
            clips: self.files.len() as u64,
            folders: folders.iter().filter(|folder| !folder.is_empty()).count() as u64,
            newest: self.files.iter().map(|file| file.changed).max().filter(|at| *at > 0),
            bytes: self.files.iter().map(|file| file.bytes).sum(),
        })
    }

    fn clips(&mut self, take: &mut dyn FnMut(Item) -> ControlFlow<()>) -> Result<()> {
        for file in &self.files {
            if take(file.read()).is_break() {
                break;
            }
        }
        Ok(())
    }
}
