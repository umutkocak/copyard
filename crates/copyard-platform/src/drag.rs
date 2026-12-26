//! Dragging clips out of Copyard and into another program.

use std::{path::PathBuf, sync::Arc};

use copyard_core::Payload;

use crate::{Result, foreground::Target, sys};

/// What is dragged.
#[derive(Clone, Debug, Default)]
pub struct Goods {
    pub payloads: Vec<Payload>,
    /// The address, when it is a link.
    pub link: Option<String>,
    pub files: Vec<File>,
    /// Whether every program may have the files. Otherwise only those that show folders get
    /// them, because an editor would open a file instead of taking the text.
    pub files_for_all: bool,
    /// Where the files are made when a program asks for them. A folder for this drag alone, so
    /// that they can keep their names.
    pub folder: PathBuf,
}

/// What a clip becomes in a folder.
#[derive(Clone)]
pub struct File {
    pub name: String,
    pub content: Arc<[u8]>,
}

impl std::fmt::Debug for File {
    /// Never prints the content, like the clip it comes from.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "File({} bytes)", self.content.len())
    }
}

/// What hangs at the pointer: a small picture, or else a few words.
#[derive(Clone)]
pub struct Label {
    pub text: String,
    pub picture: Option<Picture>,
    /// How many clips there are.
    pub count: usize,
    pub colors: Colors,
    /// Physical pixels for each logical one.
    pub scale: f32,
}

/// Rows of pixels from the top, each blue, green, red and alpha.
#[derive(Clone)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Red, green and blue.
#[derive(Clone, Copy, Debug)]
pub struct Colors {
    pub ground: [u8; 3],
    pub ink: [u8; 3],
    pub seam: [u8; 3],
    pub on_seam: [u8; 3],
}

/// How a drag ended.
#[derive(Clone, Debug)]
pub enum Landing {
    /// The program under the pointer took the clips.
    Taken(Option<Target>),
    /// This window takes nothing that is dropped on it, but it may take a paste.
    Refused(Target),
    /// The user pressed Escape, or let go where there is nothing to put clips in.
    Nowhere,
}

/// Whether this system lets Copyard do that.
pub fn is_available() -> bool {
    sys::drag::is_available()
}

/// Drags `goods` until the user lets go of the mouse, and only then returns. The messages of
/// this thread are still handled in the meantime.
///
/// Works only on the thread of the window in which the mouse button went down, and has to be
/// called outside of any update of the interface.
pub fn carry(goods: Goods, label: &Label) -> Result<Landing> {
    sys::drag::carry(goods, label)
}
