//! The system's clipboard object.

use std::{
    env,
    sync::{LazyLock, Mutex, MutexGuard, PoisonError, TryLockError},
};

use objc2::{
    rc::Retained,
    runtime::{NSObjectProtocol, ProtocolObject},
    sel,
};
use objc2_app_kit::{
    NSPasteboard, NSPasteboardAccessBehavior as Access, NSPasteboardItem, NSPasteboardWriting,
};
use objc2_foundation::{NSArray, NSData, NSString, NSURL, NSUTF8StringEncoding};

use super::{bitmap, types};

/// The object is not made for two threads at once.
static IN_USE: Mutex<()> = Mutex::new(());

/// The clipboard all programs share, or one with the name in `COPYARD_PASTEBOARD`. What lies on
/// the shared one belongs to whoever uses this Mac, and shows up on their other devices too, so
/// tests bring a clipboard of their own.
fn board() -> Retained<NSPasteboard> {
    static NAME: LazyLock<Option<String>> = LazyLock::new(|| env::var("COPYARD_PASTEBOARD").ok());
    match &*NAME {
        Some(name) => NSPasteboard::pasteboardWithName(&NSString::from_str(name)),
        None => NSPasteboard::generalPasteboard(),
    }
}

pub struct Pasteboard {
    board: Retained<NSPasteboard>,
    _in_use: MutexGuard<'static, ()>,
}

impl Pasteboard {
    /// Waits until no other thread uses the clipboard.
    pub fn open() -> Pasteboard {
        let in_use = IN_USE.lock().unwrap_or_else(PoisonError::into_inner);
        Pasteboard { board: board(), _in_use: in_use }
    }

    /// Does not wait, for a thread that must not stand still.
    pub fn try_open() -> Option<Pasteboard> {
        let in_use = match IN_USE.try_lock() {
            Ok(in_use) => in_use,
            Err(TryLockError::Poisoned(error)) => error.into_inner(),
            Err(TryLockError::WouldBlock) => return None,
        };
        Some(Pasteboard { board: board(), _in_use: in_use })
    }

    /// Whether macOS hands over what other apps copy without asking the user each time. Since
    /// version 15.4 they can decide that for every app that had to ask once.
    pub fn is_allowed(&self) -> bool {
        !self.board.respondsToSelector(sel!(accessBehavior))
            || !matches!(self.board.accessBehavior(), Access::Ask | Access::AlwaysDeny)
    }

    /// A number that grows each time a program puts something on the clipboard.
    pub fn changes(&self) -> isize {
        self.board.changeCount()
    }

    /// All types on offer. Those of the items come second: older programs name theirs only
    /// for the whole clipboard, and some marks are on a later item.
    pub fn types(&self) -> Vec<String> {
        let mut names = Vec::new();
        let mut add = |types: &NSArray<NSString>| names.extend(types.iter().map(|name| name.to_string()));
        if let Some(types) = self.board.types() {
            add(&types);
        }
        for item in self.items() {
            add(&item.types());
        }
        names
    }

    /// The content the shared rules call `name`, unless it is larger than `max` bytes.
    pub fn fetch(&self, name: &str, max: u64) -> Option<Vec<u8>> {
        let kind = types::kind(name)?;
        let content = match kind {
            types::TEXT => self.text(types::TEXT)?.into_bytes(),
            types::PNG => self.data(kind).map(|png| png.to_vec()).or_else(|| self.tiff_as_png(max))?,
            types::FILE => self.files().join("\n").into_bytes(),
            _ => self.data(kind)?.to_vec(),
        };
        (content.len() as u64 <= max).then_some(content)
    }

    /// The texts of all items, one after the other.
    pub fn text(&self, kind: &str) -> Option<String> {
        let text = self.board.stringForType(&NSString::from_str(kind))?;
        // Copied text can be cut in the middle of a character, which Rust's strings cannot be.
        let bytes = text.dataUsingEncoding_allowLossyConversion(NSUTF8StringEncoding, true)?;
        Some(String::from_utf8_lossy(&bytes.to_vec()).into_owned())
    }

    /// Replaces what is on the clipboard. Returns `false` when another program was faster.
    pub fn write(&self, items: &[Retained<NSPasteboardItem>]) -> bool {
        let items: Vec<&ProtocolObject<dyn NSPasteboardWriting>> =
            items.iter().map(|item| ProtocolObject::from_ref(&**item)).collect();
        self.board.clearContents();
        self.board.writeObjects(&NSArray::from_slice(&items))
    }

    fn items(&self) -> Vec<Retained<NSPasteboardItem>> {
        self.board.pasteboardItems().map(|items| items.to_vec()).unwrap_or_default()
    }

    fn data(&self, kind: &str) -> Option<Retained<NSData>> {
        self.board.dataForType(&NSString::from_str(kind)).filter(|data| !data.is_empty())
    }

    fn tiff_as_png(&self, max_pixels: u64) -> Option<Vec<u8>> {
        bitmap::tiff_to_png(&*self.data(types::TIFF)?, max_pixels)
    }

    /// The addresses of the copied files.
    fn files(&self) -> Vec<String> {
        let address = |item: Retained<NSPasteboardItem>| {
            let file = item.stringForType(&NSString::from_str(types::FILE))?;
            // Finder calls files by a number. This finds the path behind it.
            let file = NSURL::URLWithString(&file)?.filePathURL()?;
            file.absoluteString().map(|address| address.to_string())
        };
        self.items().into_iter().filter_map(address).collect()
    }
}
