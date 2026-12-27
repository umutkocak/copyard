//! Moving in and moving out: taking over the clips of other clipboard managers, and taking
//! everything along again in a format every program can read.
//!
//! Each other program is one small module that says what is there and hands over its clips
//! one by one. [`run`] turns them into clips of the history, whatever they come from.
//! Nothing in here writes to the files of another program, not even while it is running.

use std::{
    env, fmt, io,
    ops::ControlFlow,
    path::{Path, PathBuf},
};

use crate::{
    Millis,
    store::{NewFolder, Newcomer, StoreError},
};

mod archive;
pub mod command;
mod copyq;
mod ditto;
mod ecopaste;
mod files;
mod formats;
mod maccy;
mod offer;
mod rtf;
mod run;
mod sqlite;
pub mod summary;
#[cfg(test)]
mod tests;

pub use archive::{Export, Exported, export};
pub use run::{End, Outcome, Progress, Skipped, Writer, run};
pub use sqlite::remove_leftovers;

/// Why something could not be taken over or written.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("the file could not be read or written: {0}")]
    File(#[from] io::Error),
    #[error("the database could not be read: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("the ZIP file could not be read or written: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("there are no clips Copyard can read in {0}")]
    Unknown(PathBuf),
    #[error("this file was written by a newer version of Copyard")]
    TooNew,
    #[error("{0} was not found on this computer")]
    NotFound(&'static str),
    #[error("there is no folder with this name")]
    NoFolder,
    #[error("it was stopped")]
    Stopped,
}

pub type Result<T> = std::result::Result<T, Error>;

/// Where clips can come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum App {
    Ditto,
    EcoPaste,
    KwikPaste,
    CopyQ,
    Maccy,
    /// What Windows shows for Win+V. The clips come from `copyard-platform`.
    WindowsHistory,
    /// A file that [`export`] wrote, or the folder it was unpacked into.
    Copyard,
    /// Any folder with texts and pictures.
    Folder,
}

impl App {
    /// The programs [`find`] looks for.
    pub const PROGRAMS: [App; 5] = [App::Ditto, App::EcoPaste, App::KwikPaste, App::CopyQ, App::Maccy];

    pub fn name(self) -> &'static str {
        match self {
            App::Ditto => "Ditto",
            App::EcoPaste => "EcoPaste",
            App::KwikPaste => "KwikPaste",
            App::CopyQ => "CopyQ",
            App::Maccy => "Maccy",
            App::WindowsHistory => "Windows clipboard history",
            App::Copyard => "Copyard",
            App::Folder => "Folder",
        }
    }

    /// The databases it uses unless its user chose another place, the likeliest first. For
    /// CopyQ, which has none, these are folders.
    fn places(self, homes: &Homes) -> Vec<PathBuf> {
        match self {
            App::Ditto => ditto::places(homes),
            App::EcoPaste | App::KwikPaste => ecopaste::places(self, homes),
            App::CopyQ => copyq::places(homes),
            App::Maccy => maccy::places(homes),
            App::WindowsHistory | App::Copyard | App::Folder => Vec::new(),
        }
    }
}

impl fmt::Display for App {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The folders programs keep their data in.
#[derive(Clone, Debug, Default)]
pub struct Homes {
    /// `%APPDATA%` on Windows.
    pub roaming: Option<PathBuf>,
    /// `%LOCALAPPDATA%` on Windows, `~/Library/Application Support` on macOS and
    /// `~/.local/share` on Linux.
    pub local: Option<PathBuf>,
    /// `%APPDATA%` on Windows and `~/.config` on macOS and Linux.
    pub config: Option<PathBuf>,
    /// `~` on macOS and Linux, for programs that are kept apart from the others.
    pub home: Option<PathBuf>,
    /// Where Ditto says its database is, if its user moved it.
    pub ditto: Option<PathBuf>,
}

impl Homes {
    /// The folders of the person who is logged in.
    pub fn here() -> Homes {
        let folder = |name: &str| env::var_os(name).filter(|path| !path.is_empty()).map(PathBuf::from);
        if cfg!(windows) {
            let roaming = folder("APPDATA");
            let config = roaming.clone();
            return Homes { roaming, local: folder("LOCALAPPDATA"), config, home: None, ditto: None };
        }
        let home = folder("HOME");
        let at_home = |path: &str| home.as_ref().map(|home| home.join(path));
        let local = if cfg!(target_os = "macos") {
            at_home("Library/Application Support")
        } else {
            folder("XDG_DATA_HOME").or_else(|| at_home(".local/share"))
        };
        let config = folder("XDG_CONFIG_HOME").or_else(|| at_home(".config"));
        Homes { roaming: None, local, config, home, ditto: None }
    }
}

/// Clips that could be taken over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub app: App,
    pub path: PathBuf,
    pub clips: u64,
    pub folders: u64,
    pub newest: Option<Millis>,
    /// The size of the file they are in.
    pub bytes: u64,
}

/// Something clips can be taken from.
pub trait Source: Send {
    fn found(&self) -> Result<Found>;

    /// The folders to make before the first clip, with what is known about them.
    fn folders(&mut self) -> Result<Vec<NewFolder>> {
        Ok(Vec::new())
    }

    /// Hands over every clip until `take` says to stop. A clip that cannot be read is an
    /// [`Item::Broken`] and no reason to give up.
    fn clips(&mut self, take: &mut dyn FnMut(Item) -> ControlFlow<()>) -> Result<()>;
}

/// One clip of a [`Source`].
#[derive(Debug)]
pub enum Item {
    Clip(Box<Newcomer>, Option<Picture>),
    /// Something is there, but it cannot be read.
    Broken,
    /// It is larger than anything Copyard would keep.
    TooLarge,
}

impl Item {
    fn clip(clip: Newcomer) -> Item {
        Item::Clip(Box::new(clip), None)
    }
}

/// An image that still has to become a PNG. That takes long, so [`run`] does it on several
/// threads.
pub enum Picture {
    /// A device independent bitmap without the header of a file.
    Bitmap(Vec<u8>),
    /// The content of an image file.
    File(Vec<u8>),
}

impl fmt::Debug for Picture {
    /// Never prints the content, like [`crate::Payload`].
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (kind, data) = match self {
            Picture::Bitmap(data) => ("Bitmap", data),
            Picture::File(data) => ("File", data),
        };
        write!(f, "{kind}({} bytes)", data.len())
    }
}

/// The content of an image file as a PNG, or `None` when it cannot be read.
pub fn to_png(file: Vec<u8>) -> Option<Vec<u8>> {
    formats::png(Picture::File(file)).ok()
}

/// Looks for other clipboard managers in their usual places. Takes a moment, so call it
/// from a background thread, and only when someone wants to know.
pub fn find(homes: &Homes) -> Vec<Found> {
    let mut found = Vec::new();
    for app in App::PROGRAMS {
        for path in app.places(homes).into_iter().filter(|path| path.exists()) {
            match open(app, &path).and_then(|source| source.found()) {
                Ok(one) if one.clips > 0 => found.push(one),
                Ok(_) => {}
                Err(error) => log::warn!("the clips of {app} cannot be read: {error}"),
            }
        }
    }
    found
}

/// Opens a file or a folder the user chose, whatever it is from.
pub fn recognise(path: &Path) -> Result<Box<dyn Source>> {
    let unknown = || Error::Unknown(path.to_owned());
    if path.is_dir() {
        let app = if archive::is_unpacked(path) {
            App::Copyard
        } else if copyq::is_one(path) {
            App::CopyQ
        } else {
            App::Folder
        };
        return open(app, path);
    }
    if archive::is_zip(path)? {
        return open(App::Copyard, path);
    }
    if copyq::is_one(path) {
        return open(App::CopyQ, path);
    }
    if !sqlite::is_database(path)? {
        return Err(unknown());
    }
    let conn = sqlite::open(path)?;
    let app = if ditto::is_one(&conn) {
        App::Ditto
    } else if ecopaste::is_one(&conn) {
        ecopaste::which(&conn)
    } else if maccy::is_one(&conn) {
        App::Maccy
    } else {
        return Err(unknown());
    };
    open(app, path)
}

/// Opens what is known to be from `app`.
pub fn open(app: App, path: &Path) -> Result<Box<dyn Source>> {
    match app {
        App::Ditto => Ok(Box::new(ditto::Ditto::open(path)?)),
        App::EcoPaste | App::KwikPaste => Ok(Box::new(ecopaste::EcoPaste::open(app, path)?)),
        App::CopyQ => Ok(Box::new(copyq::CopyQ::open(path)?)),
        App::Maccy => Ok(Box::new(maccy::Maccy::open(path)?)),
        App::Copyard => Ok(Box::new(archive::Archive::open(path)?)),
        App::Folder => Ok(Box::new(files::Files::open(path)?)),
        App::WindowsHistory => Err(Error::Unknown(path.to_owned())),
    }
}

/// Clips that are in memory already, such as the clipboard history of Windows.
pub struct Ready {
    pub app: App,
    pub clips: Vec<Newcomer>,
}

impl Source for Ready {
    fn found(&self) -> Result<Found> {
        let sizes = self.clips.iter().flat_map(|clip| &clip.capture.payloads);
        Ok(Found {
            app: self.app,
            path: PathBuf::new(),
            clips: self.clips.len() as u64,
            folders: 0,
            newest: self.clips.iter().map(|clip| clip.capture.at).max(),
            bytes: sizes.map(|payload| payload.data.len() as u64).sum(),
        })
    }

    fn clips(&mut self, take: &mut dyn FnMut(Item) -> ControlFlow<()>) -> Result<()> {
        for clip in self.clips.drain(..) {
            if take(Item::clip(clip)).is_break() {
                break;
            }
        }
        Ok(())
    }
}
