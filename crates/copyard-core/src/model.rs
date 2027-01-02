//! The types every other part of Copyard shares.

use std::{fmt, sync::Arc};

use serde::{Deserialize, Serialize};

use crate::{mark, topics::Topic};

/// Milliseconds since the Unix epoch.
pub type Millis = i64;

macro_rules! id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub i64);

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

id!(
    /// Identifies one clip for as long as it is stored.
    ClipId
);
id!(
    /// Identifies a group the user made.
    GroupId
);
id!(
    /// Identifies an application clips were copied from.
    AppId
);
id!(
    /// Identifies one time clips were brought in from elsewhere.
    ImportId
);

/// What a clip is, as the interface shows it.
///
/// This is decided once, when the clip is stored. The stored numbers must not change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum Kind {
    Text = 0,
    Link = 1,
    Email = 2,
    Phone = 3,
    Color = 4,
    Code = 5,
    Image = 6,
    Files = 7,
}

impl Kind {
    pub const ALL: [Kind; 8] =
        [Kind::Text, Kind::Link, Kind::Email, Kind::Phone, Kind::Color, Kind::Code, Kind::Image, Kind::Files];

    /// The stored number back as a kind. Unknown numbers read as text, so a database
    /// written by a newer version still opens.
    pub fn from_u8(value: u8) -> Kind {
        Kind::ALL.into_iter().find(|kind| *kind as u8 == value).unwrap_or(Kind::Text)
    }

    /// The word shown in the interface, in English. It is also stored, so [`text`](crate::lang::text)
    /// translates it where it is shown.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Text => mark!("Text"),
            Kind::Link => mark!("Link"),
            Kind::Email => mark!("Email"),
            Kind::Phone => mark!("Phone"),
            Kind::Color => mark!("Color"),
            Kind::Code => mark!("Code"),
            Kind::Image => mark!("Image"),
            Kind::Files => mark!("Files"),
        }
    }
}

/// A set of kinds, for filters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct KindSet(pub u16);

impl KindSet {
    pub const EMPTY: KindSet = KindSet(0);

    pub fn of(kinds: &[Kind]) -> KindSet {
        KindSet(kinds.iter().fold(0, |bits, kind| bits | 1 << *kind as u8))
    }

    pub fn contains(self, kind: Kind) -> bool {
        self.0 & (1 << kind as u8) != 0
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn iter(self) -> impl Iterator<Item = Kind> {
        Kind::ALL.into_iter().filter(move |kind| self.contains(*kind))
    }
}

/// One representation of a clip, as another program offered it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Format {
    /// UTF-8 text, line endings normalised to `\n`.
    Text,
    /// An HTML fragment in UTF-8, without the Windows `CF_HTML` header.
    Html,
    /// Rich Text Format, bytes as received.
    Rtf,
    /// An image, always PNG.
    Png,
    /// File paths in UTF-8, one per line.
    Files,
    /// Any other format worth keeping, under the name the platform gave it.
    Other(String),
}

impl Format {
    pub fn as_str(&self) -> &str {
        match self {
            Format::Text => "text/plain",
            Format::Html => "text/html",
            Format::Rtf => "text/rtf",
            Format::Png => "image/png",
            Format::Files => "text/uri-list",
            Format::Other(name) => name,
        }
    }

    pub fn parse(name: &str) -> Format {
        match name {
            "text/plain" => Format::Text,
            "text/html" => Format::Html,
            "text/rtf" => Format::Rtf,
            "image/png" => Format::Png,
            "text/uri-list" => Format::Files,
            other => Format::Other(other.to_owned()),
        }
    }
}

/// The bytes of one format.
#[derive(Clone, PartialEq, Eq)]
pub struct Payload {
    pub format: Format,
    pub data: Arc<[u8]>,
}

impl Payload {
    pub fn new(format: Format, data: impl Into<Arc<[u8]>>) -> Payload {
        Payload { format, data: data.into() }
    }

    pub fn text(text: &str) -> Payload {
        Payload::new(Format::Text, text.as_bytes())
    }

    /// The bytes as text, if they are valid UTF-8.
    pub fn as_str(&self) -> Option<&str> {
        std::str::from_utf8(&self.data).ok()
    }
}

impl fmt::Debug for Payload {
    /// Never prints the content: clips can hold passwords and logs get shared.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Payload({}, {} bytes)", self.format.as_str(), self.data.len())
    }
}

/// The program a clip was copied from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceApp {
    /// Stable across restarts: the lower-case executable path on Windows, the bundle
    /// identifier on macOS, the desktop file id or window class on Linux.
    pub key: String,
    /// The name to show, for example "Google Chrome".
    pub name: String,
}

/// Everything the platform layer read from the clipboard after one copy.
#[derive(Clone, Debug)]
pub struct Capture {
    /// Best format first, in the order the source offered them.
    pub payloads: Vec<Payload>,
    pub source: Option<SourceApp>,
    /// The page the content came from, when a browser said so.
    pub source_url: Option<String>,
    pub at: Millis,
}

impl Capture {
    pub fn text(text: &str, at: Millis) -> Capture {
        Capture { payloads: vec![Payload::text(text)], source: None, source_url: None, at }
    }

    pub fn payload(&self, format: &Format) -> Option<&Payload> {
        self.payloads.iter().find(|payload| payload.format == *format)
    }
}

/// What a list needs to draw one clip. Cheap to copy around: the full content stays in
/// the database until someone asks for it.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipRow {
    pub id: ClipId,
    pub kind: Kind,
    /// A name the user gave the clip.
    pub title: Option<Arc<str>>,
    /// The start of the text, at most [`PREVIEW_CHARS`] characters. During a search it is
    /// the part of the text around the first match instead.
    pub preview: Arc<str>,
    pub app: Option<AppId>,
    pub group: Option<GroupId>,
    pub pinned: bool,
    pub copied_at: Millis,
    /// When the clip was last copied or pasted. Lists are ordered by this.
    pub used_at: Millis,
    /// How often it was pasted from Copyard.
    pub uses: u32,
    /// Bytes of all formats together.
    pub size: u64,
    pub chars: u32,
    pub lines: u32,
    /// Width and height in pixels.
    pub image: Option<(u32, u32)>,
    /// Number of files, for [`Kind::Files`].
    pub files: u32,
    /// The programming language, for [`Kind::Code`], when it could be told.
    pub language: Option<Arc<str>>,
    /// Formatting (HTML or RTF) is stored next to the plain text.
    pub rich: bool,
    /// The text looks like a password, key or card number. Lists hide it.
    pub sensitive: bool,
    pub has_note: bool,
    /// The host of the page it was copied from, without `www.`.
    pub site: Option<Arc<str>>,
    /// The name of the other device it was copied on.
    pub device: Option<Arc<str>>,
}

/// Characters kept in [`ClipRow::preview`].
pub const PREVIEW_CHARS: usize = 400;

/// One clip with everything the details pane shows.
#[derive(Clone, Debug)]
pub struct ClipDetail {
    pub row: ClipRow,
    /// The whole plain text. Empty for images without recognised text.
    pub text: Arc<str>,
    pub note: Option<String>,
    /// The page it was copied from.
    pub source_url: Option<String>,
    /// Every stored format with its size in bytes.
    pub formats: Vec<(Format, u64)>,
    /// Absolute paths, for [`Kind::Files`].
    pub files: Vec<String>,
    /// From when the time counts after which it is erased: its last use, its import, or the
    /// moment its pin or its folder stopped protecting it.
    pub aging_since: Millis,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub id: GroupId,
    pub name: Arc<str>,
    pub color: GroupColor,
    /// Groups nest like folders.
    pub parent: Option<GroupId>,
    /// Order among the groups with the same parent, starting at 0.
    pub position: u32,
    /// Clips in this group, not counting nested groups.
    pub count: u32,
    /// Clips the learner is certain about go into this group without asking.
    pub auto: bool,
}

/// A condition the user wrote: new clips that match go into the group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub id: i64,
    pub group: GroupId,
    pub when: Condition,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "type", content = "value")]
pub enum Condition {
    /// Copied from the app with this [`SourceApp::key`].
    App(String),
    /// Copied from a page on this host, or a link to it. Subdomains match too.
    Site(String),
    /// The text contains this, ignoring case and accents.
    Contains(String),
    Kind(Kind),
}

/// A clip the user put into a group, for the learner.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sample {
    pub id: ClipId,
    pub group: GroupId,
    pub kind: Kind,
    /// [`SourceApp::key`].
    pub app: Option<String>,
    pub source_url: Option<String>,
    /// The start of the text, at most 2,000 characters.
    pub text: String,
}

/// How a clip begins, to find out what it is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beginning {
    pub id: ClipId,
    pub kind: Kind,
    /// Of an image, the text in it.
    pub text: String,
    /// The title and the note the user gave it.
    pub named: String,
}

/// The colours a group can have. Names, not values: the theme picks the exact tone for
/// light and dark. The stored numbers must not change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[repr(u8)]
#[serde(rename_all = "lowercase")]
pub enum GroupColor {
    #[default]
    Slate = 0,
    Red = 1,
    Orange = 2,
    Amber = 3,
    Green = 4,
    Teal = 5,
    Blue = 6,
    Violet = 7,
    Pink = 8,
}

impl GroupColor {
    pub const ALL: [GroupColor; 9] = [
        GroupColor::Slate,
        GroupColor::Red,
        GroupColor::Orange,
        GroupColor::Amber,
        GroupColor::Green,
        GroupColor::Teal,
        GroupColor::Blue,
        GroupColor::Violet,
        GroupColor::Pink,
    ];

    pub fn from_u8(value: u8) -> GroupColor {
        GroupColor::ALL.into_iter().find(|color| *color as u8 == value).unwrap_or_default()
    }

    /// The colour for the next new group: the first one that is not used yet.
    pub fn next(used: &[GroupColor]) -> GroupColor {
        const ORDER: [GroupColor; 8] = [
            GroupColor::Blue,
            GroupColor::Orange,
            GroupColor::Violet,
            GroupColor::Green,
            GroupColor::Pink,
            GroupColor::Teal,
            GroupColor::Amber,
            GroupColor::Red,
        ];
        let unused = ORDER.into_iter().find(|color| !used.contains(color));
        unused.unwrap_or(ORDER[used.len() % ORDER.len()])
    }
}

/// Clips that were brought in from elsewhere at one time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    pub id: ImportId,
    /// Where they came from, such as "Ditto".
    pub source: Arc<str>,
    pub at: Millis,
    /// How many of them are still there and were not copied again since.
    pub clips: u32,
}

/// An application clips came from, with how many clips it has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub id: AppId,
    pub key: Arc<str>,
    pub name: Arc<str>,
    pub count: u32,
}

/// Which part of the history a list shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Scope {
    #[default]
    All,
    Pinned,
    /// Clips in this group and in the groups nested inside it.
    Group(GroupId),
    /// Clips that are in no group.
    Ungrouped,
    /// Clips that are usually pasted into this app, then the ones copied from it.
    For(AppId),
    /// Clips that are about this.
    Topic(Topic),
}

/// A list request. The default asks for the whole history, newest first.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Query {
    /// What the user typed, without the parts [`crate::search::parse`] understood.
    pub text: String,
    pub scope: Scope,
    /// Empty means every kind.
    pub kinds: KindSet,
    pub app: Option<AppId>,
    /// Only clips used at or after this time.
    pub since: Option<Millis>,
    /// Only clips used before this time.
    pub until: Option<Millis>,
    /// Only these clips, in this order. The text is not searched for then. Empty means every clip.
    pub only: Vec<ClipId>,
}

/// One slice of a list.
#[derive(Clone, Debug, Default)]
pub struct Page {
    pub rows: Vec<ClipRow>,
    /// How many clips match in total.
    pub total: usize,
    /// How many clips at the start of a [`Scope::For`] are there because they are usually
    /// pasted into the app. The ones behind them were copied from it.
    pub usual: usize,
}

/// Numbers for the sidebar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub all: u32,
    pub pinned: u32,
    pub ungrouped: u32,
    /// Indexed by `Kind as usize`.
    pub kinds: [u32; 8],
    /// Bytes on disk, database and image files together.
    pub bytes: u64,
    /// How many clips are about what, the most first.
    pub topics: Vec<(Topic, u32)>,
}
