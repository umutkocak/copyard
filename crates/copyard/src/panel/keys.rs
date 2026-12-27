//! The panel's keyboard. The search field always has the focus, so every binding is made
//! for the field inside the panel. They are added after the field's own ones and win.

use copyard_core::mark;
use copyard_platform::typing;
use gpui::{Action, App, actions};

use crate::{clip::pieces, ui::key};

actions!(
    panel,
    [
        Next,
        Previous,
        ExtendNext,
        ExtendPrevious,
        PageNext,
        PagePrevious,
        First,
        Last,
        MarkAll,
        PasteClip,
        PastePlain,
        TypeClip,
        PasteOneByOne,
        CopyClip,
        TogglePreview,
        ShowAround,
        KeepOnScreen,
        RemoveFilter,
        GoRight,
        GoLeft,
        NextPlace,
        PreviousPlace,
        SwitchView,
        FocusSearch,
        DeleteClip,
        TogglePin,
        EditClip,
        Rename,
        MoveToGroup,
        ShowActions,
        Undo,
        OpenClip,
        SaveAs,
        OpenSettings,
        Dismiss,
    ]
);

/// What the keys do, in the words and the order of the list in the settings. The keys come
/// from the bindings below, so the list says what really works. What needs no words, like
/// the arrow keys for one step, is left out.
pub const WORDS: [(&str, &str); 28] = [
    ("panel::PasteClip", mark!("Paste")),
    ("panel::PastePlain", mark!("Paste as plain text")),
    ("panel::TypeClip", mark!("Type it out key by key")),
    ("panel::PasteOneByOne", mark!("Paste its lines or cells one by one")),
    ("panel::PasteNumber", mark!("Paste the clip with this number")),
    ("panel::CopyClip", mark!("Copy")),
    ("panel::TogglePreview", mark!("Show the details")),
    ("panel::ShowAround", mark!("Show copies around it")),
    ("panel::KeepOnScreen", mark!("Keep on screen")),
    ("panel::ShowActions", mark!("Everything else you can do")),
    ("panel::TogglePin", mark!("Pin")),
    ("panel::MoveToGroup", mark!("Move to a folder")),
    ("panel::EditClip", mark!("Edit the text")),
    ("panel::Rename", mark!("Give it a name")),
    ("panel::OpenClip", mark!("Open the link or file")),
    ("panel::SaveAs", mark!("Save as a file")),
    ("panel::DeleteClip", mark!("Delete")),
    ("panel::Undo", mark!("Undo")),
    ("panel::ExtendNext", mark!("Mark the next clip too")),
    ("panel::MarkAll", mark!("Mark all")),
    ("panel::PageNext", mark!("One page down")),
    ("panel::PagePrevious", mark!("One page up")),
    ("panel::NextPlace", mark!("Next folder or place")),
    ("panel::PreviousPlace", mark!("Previous folder or place")),
    ("panel::FocusSearch", mark!("Search")),
    ("panel::SwitchView", mark!("The other view")),
    ("panel::OpenSettings", mark!("Settings")),
    ("panel::Dismiss", mark!("Close")),
];

/// Pastes the clip with this number on screen.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = panel, no_json)]
pub struct PasteNumber(pub usize);

/// Pastes the piece of the clip in the details with this number.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = panel, no_json)]
pub struct PastePiece(pub usize);

/// The search field of the panel.
const FIELD: &str = "Panel > Input && !Menu && !Form && !Preview";
/// `empty` is set while nothing is typed.
const EMPTY_FIELD: &str = "Panel && empty > Input && !Menu && !Form && !Preview";
/// `numbers` is set while plain digits paste, in the compact view.
const NUMBERED_FIELD: &str = "Panel && numbers > Input && !Menu && !Form && !Preview";
/// The editor in the preview.
const EDITOR: &str = "Preview > Input";

const NUMBERS: [(&str, &str); 9] = [
    ("1", "secondary-1"),
    ("2", "secondary-2"),
    ("3", "secondary-3"),
    ("4", "secondary-4"),
    ("5", "secondary-5"),
    ("6", "secondary-6"),
    ("7", "secondary-7"),
    ("8", "secondary-8"),
    ("9", "secondary-9"),
];

pub fn bind_keys(cx: &mut App) {
    let mac = cx.platform_info().is_mac();
    if mac {
        // Many keyboards of a Mac have no key that deletes forwards. This comes before that key,
        // because the settings show the first one. Once something is typed, it is for the text.
        cx.bind_keys([key("cmd-backspace", DeleteClip, EMPTY_FIELD, cx)]);
    }
    cx.bind_keys([
        key("down", Next, FIELD, cx),
        key("up", Previous, FIELD, cx),
        key("shift-down", ExtendNext, FIELD, cx),
        key("shift-up", ExtendPrevious, FIELD, cx),
        key("pagedown", PageNext, FIELD, cx),
        key("pageup", PagePrevious, FIELD, cx),
        key("home", First, EMPTY_FIELD, cx),
        key("end", Last, EMPTY_FIELD, cx),
        key("secondary-a", MarkAll, EMPTY_FIELD, cx),
        key("enter", PasteClip, FIELD, cx),
        key("shift-enter", PastePlain, FIELD, cx),
        key("secondary-enter", PasteOneByOne, FIELD, cx),
        key("secondary-c", CopyClip, FIELD, cx),
        key("space", TogglePreview, EMPTY_FIELD, cx),
        // Cmd+Space belongs to Spotlight, and Cmd+Y shows a file in the Finder.
        key(if mac { "cmd-y" } else { "ctrl-space" }, TogglePreview, FIELD, cx),
        key("alt-enter", ShowAround, FIELD, cx),
        key("secondary-shift-p", KeepOnScreen, FIELD, cx),
        key("backspace", RemoveFilter, FIELD, cx),
        key("right", GoRight, EMPTY_FIELD, cx),
        key("left", GoLeft, EMPTY_FIELD, cx),
        key("tab", NextPlace, FIELD, cx),
        key("shift-tab", PreviousPlace, FIELD, cx),
        key("secondary-b", SwitchView, FIELD, cx),
        key("secondary-f", FocusSearch, FIELD, cx),
        key("delete", DeleteClip, FIELD, cx),
        key("secondary-p", TogglePin, FIELD, cx),
        key("secondary-e", EditClip, FIELD, cx),
        key("f2", Rename, FIELD, cx),
        key("secondary-g", MoveToGroup, FIELD, cx),
        key("secondary-k", ShowActions, FIELD, cx),
        key("secondary-z", Undo, EMPTY_FIELD, cx),
        key("secondary-o", OpenClip, FIELD, cx),
        key("secondary-s", SaveAs, FIELD, cx),
        key("secondary-,", OpenSettings, FIELD, cx),
        key("escape", Dismiss, FIELD, cx),
        key("escape", Dismiss, EDITOR, cx),
        key("secondary-s", SaveAs, EDITOR, cx),
        key("secondary-enter", SaveAs, EDITOR, cx),
        key("/", FocusSearch, NUMBERED_FIELD, cx),
    ]);
    if mac {
        cx.bind_keys([key("cmd-w", Dismiss, FIELD, cx), key("cmd-w", Dismiss, EDITOR, cx)]);
    }
    if typing::IS_AVAILABLE {
        cx.bind_keys([key("secondary-shift-enter", TypeClip, FIELD, cx)]);
    }
    for (index, (plain, with_modifier)) in NUMBERS.into_iter().enumerate() {
        let paste = PasteNumber(index + 1);
        cx.bind_keys([key(with_modifier, paste.clone(), FIELD, cx), key(plain, paste, NUMBERED_FIELD, cx)]);
        cx.bind_keys([key(pieces::KEYS[index], PastePiece(index + 1), FIELD, cx)]);
    }
}
