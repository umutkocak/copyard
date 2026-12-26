//! What the pointer is over while clips are dragged.

use std::cell::Cell;

use windows::{
    Win32::{
        Foundation::{HWND, POINT},
        UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetParent, WindowFromPoint},
    },
    core::Result,
};

use crate::windows::{
    foreground::{Target, class_name},
    process,
};

/// The part of a window that shows files. Explorer has it, the desktop, and the windows in
/// which programs ask for a file.
const FILE_VIEW: &str = "SHELLDLL_DefView";
/// The windows of Explorer, with the tree of folders and the path.
const EXPLORER: [&str; 2] = ["CabinetWClass", "ExploreWClass"];
/// Other programs that show folders.
const FILE_MANAGERS: [&str; 9] = [
    "files.exe",
    "totalcmd.exe",
    "totalcmd64.exe",
    "dopus.exe",
    "doublecmd.exe",
    "xyplorer.exe",
    "freecommander.exe",
    "onecommander.exe",
    "q-dir.exe",
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Place {
    /// One of Copyard's own windows.
    Copyard,
    /// Takes files and nothing else.
    Folder,
    /// Any other window that keys can be pressed in.
    Window,
    /// The taskbar, or the window of a program that is out of reach.
    #[default]
    Nothing,
}

/// Remembers the answer for a window, because the question comes with every move of the mouse.
#[derive(Default)]
pub struct Ground {
    window: Cell<HWND>,
    place: Cell<Place>,
}

impl Ground {
    pub fn at(&self, point: POINT) -> Place {
        let window = unsafe { WindowFromPoint(point) };
        if window != self.window.replace(window) {
            self.place.set(look(window, point));
        }
        self.place.get()
    }
}

fn look(window: HWND, point: POINT) -> Place {
    if process::id_of_window(window) == Some(std::process::id()) {
        return Place::Copyard;
    }
    if shows_files(window) {
        return Place::Folder;
    }
    match Target::at(point) {
        Some(target) if FILE_MANAGERS.contains(&target.program().as_str()) => Place::Folder,
        Some(target) if !target.is_out_of_reach() => Place::Window,
        _ => Place::Nothing,
    }
}

fn shows_files(window: HWND) -> bool {
    let root = unsafe { GetAncestor(window, GA_ROOT) };
    let parent = |window: &HWND| -> Option<HWND> {
        let parent: Result<HWND> = unsafe { GetParent(*window) };
        parent.ok()
    };
    EXPLORER.contains(&class_name(root).as_str())
        || std::iter::successors(Some(window), parent).any(|window| class_name(window) == FILE_VIEW)
}

/// Whether the window there is a text field of the kind that Windows has always had. Newer
/// programs draw theirs themselves, but those take what is dropped on them.
pub fn is_text_field(point: POINT) -> bool {
    let class = class_name(unsafe { WindowFromPoint(point) }).to_ascii_lowercase();
    class.contains("edit")
}
