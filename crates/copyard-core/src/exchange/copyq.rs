//! CopyQ, on every system. Each tab is a file, written with the `QDataStream` of Qt.
//!
//! A tab begins with the number of its items. An item is a list of MIME types and their data,
//! with a number in front that says how the list is written. The first versions packed all
//! data, later ones only long texts, and since version 8 large data is in files of its own.
//! Nothing says when something was copied, only the order is known.

use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{self, BufReader, Read},
    ops::ControlFlow,
    path::{Path, PathBuf},
    time::SystemTime,
};

use zip::read::{ZipReadOptions, read_zipfile_from_stream_with_options};

use super::{App, Error, Found, Homes, Item, Result, Source, formats, offer::Offer};
use crate::{
    Capture, Millis,
    store::{NewFolder, Newcomer},
    transform::Transform,
};

/// CopyQ itself reads no more of a tab.
const MAX_ITEMS: u64 = 100_000;

/// All formats of one clip together, unpacked.
const MAX_BYTES: u64 = 256 << 20;

/// In bytes. MIME types are short, so more is damage.
const MAX_NAME: u64 = 4096;

/// How the list of an item is written. A number that is not negative is the length of a list
/// from the first versions.
const SHORT_NAMES: i32 = -2;
const LOCKED: i32 = -3;

/// The plugins write a file of their own in place of the tab, which begins with such a word:
/// "CopyQ_encrypted_tab" or "CopyQ_itemsync_tab".
const PLUGIN: &str = "CopyQ_";

/// In front of the MIME type of data that is in a file of its own.
const APART: &str = "FILE:";

/// What the first digit of a shortened MIME type stands for.
const STARTS: [&str; 12] = [
    "",
    "application/x-copyq-owner-window-title",
    "application/x-copyq-item-notes",
    "application/x-copyq-",
    "text/plain",
    "text/html",
    "text/uri-list",
    "image/",
    "text/",
    "application/",
    "audio/",
    "video/",
];

pub fn places(homes: &Homes) -> Vec<PathBuf> {
    let data = |dir: PathBuf| dir.join("copyq").join("copyq");
    let flatpak = homes.home.as_ref().map(|home| home.join(".var/app/com.github.hluk.copyq"));
    let places = [
        // Since version 17, which moves the tabs there when it starts.
        homes.local.clone().map(data),
        homes.config.as_ref().map(|dir| dir.join("copyq")),
        flatpak.as_ref().map(|dir| data(dir.join("data"))),
        flatpak.as_ref().map(|dir| dir.join("config").join("copyq")),
    ];
    places.into_iter().flatten().filter(|dir| is_one(dir)).collect()
}

/// Whether it is a tab or a folder with tabs.
pub fn is_one(path: &Path) -> bool {
    if path.is_dir() { !tabs_in(path).is_empty() } else { tab_name(path).is_some() }
}

fn tabs_in(dir: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    entries.map(|entry| entry.path()).filter(|path| tab_name(path).is_some()).collect()
}

/// The name of a tab, which is in the name of its file: `copyq_tab_JmNsaXBib2FyZA==.dat`.
fn tab_name(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_str()?.strip_prefix("copyq")?.strip_suffix(".dat")?;
    let (_session, name) = name.rsplit_once("_tab_")?;
    Transform::Base64Decode.apply(&name.replace('-', "/")).ok()
}

/// The folders for a tab. A slash puts one tab below another. An "&" marks the letter that
/// opens the tab, and two of them are the character itself.
fn folder(name: &str) -> Vec<String> {
    let name = name.replace("&&", "\0").replace('&', "").replace('\0', "&");
    // Everything that is copied goes here, like into the history.
    if name.eq_ignore_ascii_case("clipboard") {
        return Vec::new();
    }
    name.split('/').map(str::trim).filter(|part| !part.is_empty()).map(str::to_owned).collect()
}

struct Tab {
    path: PathBuf,
    folder: Vec<String>,
    clips: u64,
    /// When the newest item came in, more or less.
    changed: Millis,
    bytes: u64,
}

impl Tab {
    /// `None` for a tab that is encrypted or that a plugin keeps elsewhere.
    fn look_at(path: PathBuf) -> io::Result<Option<Tab>> {
        let (mut stream, about) = Stream::open(&path)?;
        let clips = stream.signed()?;
        let changed = about.modified().ok().and_then(|at| at.duration_since(SystemTime::UNIX_EPOCH).ok());
        let mut start = Vec::new();
        stream.from.take(PLUGIN.len() as u64 * 2).read_to_end(&mut start)?;
        let is_plugin = start.iter().copied().eq(PLUGIN.encode_utf16().flat_map(u16::to_be_bytes));
        if is_plugin || start.starts_with(&LOCKED.to_be_bytes()) {
            return Ok(None);
        }
        Ok(Some(Tab {
            folder: folder(&tab_name(&path).unwrap_or_default()),
            path,
            // Even an empty item takes four bytes, so a damaged number does not get far.
            clips: u64::try_from(clips).map_err(|_| damaged())?.min(MAX_ITEMS).min((about.len() - 4) / 4),
            changed: changed.map_or(0, |at| at.as_millis() as Millis),
            bytes: about.len(),
        }))
    }

    fn items(&self) -> io::Result<Stream> {
        let (mut stream, _) = Stream::open(&self.path)?;
        // How many there are.
        stream.signed()?;
        Ok(stream)
    }

    /// Data that is in a file of its own.
    ///
    /// The path is part of the tab, and a tab that someone prepared could name any file. So it
    /// has to look like the ones CopyQ makes, and nothing is opened over a network.
    fn read_apart(&self, path: &[u8], most: u64) -> std::result::Result<Vec<u8>, Lost> {
        let path = std::str::from_utf8(path).map_err(|_| Lost::Broken)?;
        let names: Vec<&str> = path.rsplit(['/', '\\']).take(4).collect();
        let is_hash = |name: &&str| name.len() == 16 && name.bytes().all(|byte| byte.is_ascii_hexdigit());
        let [file, third, second, first] = names[..] else { return Err(Lost::Broken) };
        if ![first, second, third, file.strip_suffix(".dat").unwrap_or_default()].iter().all(is_hash) {
            return Err(Lost::Broken);
        }
        let nearby = self.path.with_file_name("items").join(first).join(second).join(third).join(file);
        // Someone may have brought the folder along from another computer.
        let path = if nearby.is_file() { &nearby } else { Path::new(path) };
        let is_in_network =
            path.as_os_str().as_encoded_bytes().iter().take(2).all(|c| matches!(c, b'/' | b'\\'));
        if path != nearby && (is_in_network || !path.is_absolute()) {
            return Err(Lost::Broken);
        }
        let mut data = Vec::new();
        File::open(path)?.take(most + 1).read_to_end(&mut data)?;
        if data.len() as u64 > most { Err(Lost::TooLarge) } else { Ok(data) }
    }

    /// Reads the next item. An error means that the rest of the tab cannot be made out either.
    fn read(&self, stream: &mut Stream, index: u64) -> io::Result<Item> {
        let form = stream.signed()?;
        if form == LOCKED {
            stream.signed()?;
            let length = stream.length()?;
            stream.skip(length)?;
            return Ok(Item::Broken);
        }
        let formats = if form == SHORT_NAMES { stream.signed()? } else { form };
        if formats < 0 {
            return Err(damaged());
        }
        let mut clip = Clip::default();
        for _ in 0..formats {
            let mut name = stream.text()?;
            let mut is_packed = true;
            if form == SHORT_NAMES {
                name = long_name(&name).ok_or_else(damaged)?;
                is_packed = stream.flag()?;
            }
            let length = stream.length()?;
            let apart = name.strip_prefix(APART);
            let Some(what) = What::of(apart.unwrap_or(&name)) else {
                stream.skip(length)?;
                continue;
            };
            let left = MAX_BYTES - clip.bytes;
            if length > left {
                stream.skip(length)?;
                clip.is_too_large = true;
                continue;
            }
            let data = stream.take(length)?;
            let data = match apart {
                Some(_) => self.read_apart(&data, left),
                None if is_packed && !data.is_empty() => unpack(&data, left),
                None => Ok(data),
            };
            match data {
                Ok(data) => clip.add(what, data),
                Err(Lost::TooLarge) => clip.is_too_large = true,
                Err(Lost::Broken) => {}
            }
        }
        Ok(clip.finish(self, index))
    }
}

/// What a part of an item is good for.
enum What {
    Text,
    Html,
    Rtf,
    Addresses,
    /// With the ending of such files.
    Image(String),
    Note,
    Pin,
}

impl What {
    fn of(name: &str) -> Option<What> {
        match name {
            // The first has no fixed encoding, but comes first, so that the other one wins.
            "text/plain" | "text/plain;charset=utf-8" => Some(What::Text),
            "text/html" => Some(What::Html),
            "text/rtf" | "application/rtf" | "text/richtext" => Some(What::Rtf),
            "text/uri-list" => Some(What::Addresses),
            "application/x-copyq-item-notes" => Some(What::Note),
            "application/x-copyq-item-pinned" => Some(What::Pin),
            name => {
                let kind = name.strip_prefix("image/").filter(|kind| formats::is_image_ending(kind))?;
                Some(What::Image(kind.to_owned()))
            }
        }
    }
}

#[derive(Default)]
struct Clip {
    offer: Offer,
    note: Option<String>,
    pinned: bool,
    bytes: u64,
    is_too_large: bool,
}

impl Clip {
    fn add(&mut self, what: What, data: Vec<u8>) {
        self.bytes += data.len() as u64;
        match what {
            What::Text => self.offer.add_text(&data),
            What::Html => self.offer.add_html(&data),
            What::Rtf => self.offer.add_rtf(&data),
            What::Addresses => self.offer.add_addresses(&data),
            What::Image(kind) => self.offer.add_image(&kind, data),
            What::Note => self.note = Some(formats::any_text(&data)),
            What::Pin => self.pinned = true,
        }
    }

    fn finish(self, tab: &Tab, index: u64) -> Item {
        let Some((payloads, picture)) = self.offer.choose() else {
            return if self.is_too_large { Item::TooLarge } else { Item::Broken };
        };
        // The newest item comes first. A millisecond between them keeps the order.
        let at = (tab.changed - index as Millis).max(0);
        let clip = Newcomer {
            note: self.note,
            pinned: self.pinned,
            folder: tab.folder.clone(),
            ..Newcomer::new(Capture { payloads, source: None, source_url: None, at })
        };
        Item::Clip(Box::new(clip), picture)
    }
}

/// Why a part of an item is missing.
#[derive(Debug, PartialEq)]
enum Lost {
    TooLarge,
    Broken,
}

impl From<io::Error> for Lost {
    fn from(_: io::Error) -> Lost {
        Lost::Broken
    }
}

fn long_name(short: &str) -> Option<String> {
    let start = STARTS.get(short.chars().next()?.to_digit(16)? as usize)?;
    Some(format!("{start}{}", &short[1..]))
}

/// What `qCompress` made: the length of the data, then the data as a zlib stream.
///
/// Between its first two and its last four bytes, such a stream is what a ZIP file has inside.
/// So the crate for those reads it, once the header of a file is in front.
fn unpack(packed: &[u8], most: u64) -> std::result::Result<Vec<u8>, Lost> {
    let (length, stream) = packed.split_first_chunk::<4>().ok_or(Lost::Broken)?;
    let length = u32::from_be_bytes(*length);
    if u64::from(length) > most {
        return Err(Lost::TooLarge);
    }
    let end = stream.len().checked_sub(4).ok_or(Lost::Broken)?;
    let deflated = stream.get(2..end).ok_or(Lost::Broken)?;
    let mut header = b"PK\x03\x04\x14\0\0\0\x08\0\0\0\0\0\0\0\0\0".to_vec();
    header.extend((deflated.len() as u32).to_le_bytes());
    header.extend(length.to_le_bytes());
    header.extend([0; 4]);

    let mut file = header.chain(deflated);
    let options = ZipReadOptions::default().ignore_crc32(true);
    let file = read_zipfile_from_stream_with_options(&mut file, options).ok().flatten();
    let mut data = Vec::new();
    // One byte more than there should be is enough to know that something is wrong.
    file.ok_or(Lost::Broken)?.take(u64::from(length) + 1).read_to_end(&mut data)?;
    if data.is_empty() || data.len() != length as usize { Err(Lost::Broken) } else { Ok(data) }
}

/// What `QDataStream` wrote. The file can come from anywhere, so every length is compared with
/// what is left of it before anything is made for the data.
struct Stream {
    from: BufReader<File>,
    left: u64,
}

impl Stream {
    fn open(path: &Path) -> io::Result<(Stream, fs::Metadata)> {
        let file = File::open(path)?;
        let about = file.metadata()?;
        Ok((Stream { from: BufReader::new(file), left: about.len() }, about))
    }

    fn bytes<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let mut bytes = [0; N];
        self.from.read_exact(&mut bytes)?;
        self.left = self.left.saturating_sub(N as u64);
        Ok(bytes)
    }

    fn signed(&mut self) -> io::Result<i32> {
        Ok(i32::from_be_bytes(self.bytes()?))
    }

    fn flag(&mut self) -> io::Result<bool> {
        Ok(self.bytes::<1>()? != [0])
    }

    /// The length of what follows. Nothing at all is written as the largest number.
    fn length(&mut self) -> io::Result<u64> {
        match u32::from_be_bytes(self.bytes()?) {
            u32::MAX => Ok(0),
            length if u64::from(length) <= self.left => Ok(length.into()),
            _ => Err(damaged()),
        }
    }

    fn take(&mut self, length: u64) -> io::Result<Vec<u8>> {
        let mut data = Vec::new();
        (&mut self.from).take(length).read_to_end(&mut data)?;
        self.left = self.left.saturating_sub(length);
        if data.len() as u64 == length { Ok(data) } else { Err(damaged()) }
    }

    fn skip(&mut self, length: u64) -> io::Result<()> {
        self.left = self.left.saturating_sub(length);
        self.from.seek_relative(length as i64)
    }

    fn text(&mut self) -> io::Result<String> {
        let length = self.length()?;
        if length > MAX_NAME {
            return Err(damaged());
        }
        let data = self.take(length)?;
        let units: Vec<u16> = data.as_chunks::<2>().0.iter().map(|pair| u16::from_be_bytes(*pair)).collect();
        String::from_utf16(&units).map_err(|_| damaged())
    }
}

fn damaged() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

pub struct CopyQ {
    path: PathBuf,
    tabs: Vec<Tab>,
}

impl CopyQ {
    /// Opens one tab or a folder with tabs.
    pub fn open(path: &Path) -> Result<CopyQ> {
        if !is_one(path) {
            return Err(Error::Unknown(path.to_owned()));
        }
        if path.is_file() {
            let tabs = Tab::look_at(path.to_owned())?.into_iter().collect();
            return Ok(CopyQ { path: path.to_owned(), tabs });
        }
        let (mut tabs, mut left_out) = (Vec::new(), 0);
        for path in tabs_in(path) {
            match Tab::look_at(path) {
                Ok(Some(tab)) => tabs.push(tab),
                Ok(None) => left_out += 1,
                Err(error) => log::warn!("a tab of CopyQ cannot be read: {error}"),
            }
        }
        if left_out > 0 {
            log::info!("tabs of CopyQ that are encrypted or kept elsewhere: {left_out}");
        }
        tabs.sort_by(|a, b| a.folder.cmp(&b.folder));
        Ok(CopyQ { path: path.to_owned(), tabs })
    }

    fn paths(&self) -> BTreeSet<&Vec<String>> {
        self.tabs.iter().map(|tab| &tab.folder).filter(|folder| !folder.is_empty()).collect()
    }
}

impl Source for CopyQ {
    fn found(&self) -> Result<Found> {
        Ok(Found {
            app: App::CopyQ,
            path: self.path.clone(),
            clips: self.tabs.iter().map(|tab| tab.clips).sum(),
            folders: self.paths().len() as u64,
            newest: self
                .tabs
                .iter()
                .filter(|tab| tab.clips > 0)
                .map(|tab| tab.changed)
                .max()
                .filter(|at| *at > 0),
            bytes: self.tabs.iter().map(|tab| tab.bytes).sum(),
        })
    }

    fn folders(&mut self) -> Result<Vec<NewFolder>> {
        let paths = self.paths().into_iter();
        Ok(paths.map(|path| NewFolder { path: path.clone(), ..NewFolder::default() }).collect())
    }

    fn clips(&mut self, take: &mut dyn FnMut(Item) -> ControlFlow<()>) -> Result<()> {
        for tab in &self.tabs {
            let mut stream = tab.items().ok();
            for index in 0..tab.clips {
                // Where the items behind a damaged one begin cannot be told.
                let item = stream.as_mut().and_then(|stream| tab.read(stream, index).ok());
                if item.is_none() {
                    stream = None;
                }
                if take(item.unwrap_or(Item::Broken)).is_break() {
                    return Ok(());
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::store::tests::Folder;

    /// "Çay ve simit. " 30 times, as `qCompress` writes it.
    pub const PACKED: &[u8] = b"\x00\x00\x01\xc2\x78\x9c\x3b\xdc\x9e\x58\xa9\x50\x96\xaa\x50\x9c\x99\x9b\x59\
        \xa2\xa7\x70\x78\x94\xab\x30\xc4\xb8\x00\x4c\xd0\xaa\xfb";

    /// Writes like `QDataStream`.
    pub struct Writer(pub Vec<u8>);

    impl Writer {
        pub fn tab(items: i32) -> Writer {
            Writer(Vec::new()).number(items)
        }

        pub fn number(mut self, number: i32) -> Writer {
            self.0.extend(number.to_be_bytes());
            self
        }

        pub fn data(mut self, data: &[u8]) -> Writer {
            self = self.number(data.len() as i32);
            self.0.extend(data);
            self
        }

        pub fn text(self, text: &str) -> Writer {
            self.data(&text.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<_>>())
        }

        /// The types have their short names here, and the flag says whether the data is packed.
        pub fn item(mut self, formats: &[(&str, bool, &[u8])]) -> Writer {
            self = self.number(SHORT_NAMES).number(formats.len() as i32);
            for (name, is_packed, data) in formats {
                self = self.text(name);
                self.0.push(u8::from(*is_packed));
                self = self.data(data);
            }
            self
        }

        /// The first versions packed everything and wrote names as they are.
        pub fn old_item(mut self, formats: &[(&str, &[u8])]) -> Writer {
            self = self.number(formats.len() as i32);
            for (name, data) in formats {
                self = self.text(name).data(data);
            }
            self
        }
    }

    fn read(path: &Path) -> Vec<Item> {
        let mut items = Vec::new();
        let mut source = CopyQ::open(path).unwrap();
        source
            .clips(&mut |item| {
                items.push(item);
                ControlFlow::Continue(())
            })
            .unwrap();
        assert_eq!(items.len() as u64, source.found().unwrap().clips);
        items
    }

    #[test]
    fn packed_data_is_unpacked() {
        let text = "Çay ve simit. ".repeat(30);
        assert_eq!(unpack(PACKED, 450).unwrap(), text.as_bytes());
        assert_eq!(unpack(PACKED, 449), Err(Lost::TooLarge));
        for (at, wrong) in [(3, 0xc1), (3, 0xc3), (6, 0xff), (12, 0xff)] {
            let mut data = PACKED.to_vec();
            data[at] = wrong;
            assert_eq!(unpack(&data, 1_000), Err(Lost::Broken), "{at}");
        }
        for length in 0..PACKED.len() - 4 {
            assert_eq!(unpack(&PACKED[..length], 1_000), Err(Lost::Broken), "{length}");
        }
    }

    #[test]
    fn a_tab_is_named_by_its_file() {
        let name = |file: &str| tab_name(Path::new(file));
        assert_eq!(name("copyq_tab_JmNsaXBib2FyZA==.dat").unwrap(), "&clipboard");
        assert_eq!(name("copyq-work_tab_xLA-Pw==.dat").unwrap(), "İ??");
        for other in
            ["copyq.conf", "copyq_tab_a.dat", "copyq_tab_YQ==.dat.tmp", "copyq_cmds.dat", "a_tab_YQ==.dat"]
        {
            assert_eq!(name(other), None, "{other}");
        }
        assert!(folder("&clipboard").is_empty() && folder("Clipboard").is_empty());
        assert_eq!(folder("&Work/Q&&A/ R&eplies/"), ["Work", "Q&A", "Replies"]);
    }

    #[test]
    fn a_damaged_tab_does_no_harm() {
        let folder = Folder::new();
        let path = folder.path().join("copyq_tab_JmNsaXBib2FyZA==.dat");
        let whole = Writer::tab(4)
            .item(&[("4", false, b"one"), ("4;charset=utf-8", true, PACKED), ("3item-pinned", false, b"")])
            .old_item(&[("text/plain", PACKED), ("text/html", b"")])
            .item(&[("7png", false, b"no image"), ("6", false, b"file:///a"), ("bogg", false, b"sound")])
            .item(&[("0FILE:text/plain", false, b"/etc/passwd"), ("0some/thing", false, b"x")])
            .0;
        fs::write(&path, &whole).unwrap();
        let items = read(&path);
        assert!(matches!(&items[..], [Item::Clip(..), Item::Clip(..), Item::Clip(..), Item::Broken]));

        for at in 0..whole.len() {
            fs::write(&path, &whole[..at]).unwrap();
            if at >= 4 {
                assert!(matches!(read(&path).last(), None | Some(Item::Broken)), "{at}");
            } else {
                assert!(CopyQ::open(&path).is_err());
            }
            for wrong in [0x7f, 0xff] {
                let mut data = whole.clone();
                data[at] = wrong;
                fs::write(&path, data).unwrap();
                if CopyQ::open(&path).is_ok() {
                    read(&path);
                }
            }
        }
    }

    #[test]
    fn only_files_of_copyq_are_opened() {
        let folder = Folder::new();
        let hash = "0123456789abcdef";
        let apart = format!("{hash}/{hash}/{hash}");
        for dir in ["items", "elsewhere"] {
            fs::create_dir_all(folder.path().join(dir).join(&apart)).unwrap();
            fs::write(folder.path().join(dir).join(&apart).join(format!("{hash}.dat")), dir).unwrap();
        }
        fs::write(folder.path().join("private.dat"), "private").unwrap();
        let tab = Tab {
            path: folder.path().join("copyq_tab_YQ==.dat"),
            folder: Vec::new(),
            clips: 1,
            changed: 0,
            bytes: 0,
        };
        let read = |path: &str| tab.read_apart(path.as_bytes(), 9);
        let dir = folder.path().to_str().unwrap();
        // The folder came from another computer.
        assert_eq!(read(&format!("/home/jane/items/{apart}/{hash}.dat")).unwrap(), b"items");
        assert_eq!(tab.read_apart(format!("/{apart}/{hash}.dat").as_bytes(), 4), Err(Lost::TooLarge));
        fs::remove_dir_all(folder.path().join("items")).unwrap();
        assert_eq!(read(&format!("{dir}/elsewhere/{apart}/{hash}.dat")).unwrap(), b"elsewhere");
        for other in [
            format!("{dir}/private.dat"),
            format!("{dir}/elsewhere/{apart}/../{hash}.dat"),
            format!("elsewhere/{apart}/{hash}.dat"),
            format!("//server/share/{apart}/{hash}.dat"),
            format!("\\\\server\\share\\{apart}/{hash}.dat"),
            String::new(),
        ] {
            assert_eq!(read(&other), Err(Lost::Broken), "{other}");
        }
    }
}
