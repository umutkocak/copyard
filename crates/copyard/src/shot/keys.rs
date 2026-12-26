//! The keyboard of the overlay.

use gpui::{Action, App, actions};

use super::style::Tool;
use crate::ui::key;

actions!(
    shot,
    [
        Back,
        Finish,
        SaveFile,
        CopyWords,
        KeepPicture,
        CopyColor,
        TakeAll,
        Next,
        Previous,
        Move,
        Undo,
        Redo,
        DeleteMark,
        Smaller,
        Larger,
        PressButton,
        FinishText,
        NewLine,
        DeleteBack,
        DeleteForward,
        Left,
        Right,
        Home,
        End,
        PasteText,
    ]
);

/// Takes a tool, or puts it away.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = shot, no_json)]
pub struct UseTool(pub Tool);

/// Takes the colour at this place of the row.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = shot, no_json)]
pub struct UseInk(pub usize);

/// Moves the chosen mark or the selection by this many pixels.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = shot, no_json)]
pub struct Nudge(pub i32, pub i32);

/// Makes the selection this many pixels wider and higher.
#[derive(Clone, PartialEq, Action)]
#[action(namespace = shot, no_json)]
pub struct Stretch(pub i32, pub i32);

/// While something is chosen or drawn.
pub const STAGE: &str = "Shot";
/// While text is written, when letters are letters.
pub const WRITING: &str = "ShotText";
/// A button of the bar that has the focus.
pub const BUTTON: &str = "ShotButton";
const ANYWHERE: &str = "Shot || ShotText";

/// How far an arrow key goes with Shift.
const LEAP: i32 = 10;

pub fn bind_keys(cx: &mut App) {
    let mut keys = vec![
        key("escape", Back, STAGE, cx),
        key("enter", Finish, STAGE, cx),
        key("secondary-c", Finish, ANYWHERE, cx),
        key("secondary-s", SaveFile, ANYWHERE, cx),
        key("secondary-t", CopyWords, ANYWHERE, cx),
        key("secondary-p", KeepPicture, ANYWHERE, cx),
        key("secondary-a", TakeAll, STAGE, cx),
        key("c", CopyColor, STAGE, cx),
        key("tab", Next, STAGE, cx),
        key("shift-tab", Previous, STAGE, cx),
        key("v", Move, STAGE, cx),
        key("secondary-z", Undo, ANYWHERE, cx),
        key("secondary-shift-z", Redo, ANYWHERE, cx),
        key("secondary-y", Redo, ANYWHERE, cx),
        key("delete", DeleteMark, STAGE, cx),
        key("backspace", DeleteMark, STAGE, cx),
        key(",", Smaller, STAGE, cx),
        key(".", Larger, STAGE, cx),
        key("enter", PressButton, BUTTON, cx),
        key("space", PressButton, BUTTON, cx),
        key("escape", FinishText, WRITING, cx),
        key("enter", FinishText, WRITING, cx),
        key("shift-enter", NewLine, WRITING, cx),
        key("backspace", DeleteBack, WRITING, cx),
        key("shift-backspace", DeleteBack, WRITING, cx),
        key("delete", DeleteForward, WRITING, cx),
        key("left", Left, WRITING, cx),
        key("right", Right, WRITING, cx),
        key("home", Home, WRITING, cx),
        key("end", End, WRITING, cx),
        key("secondary-v", PasteText, WRITING, cx),
    ];
    keys.extend(Tool::ALL.map(|tool| key(tool.key(), UseTool(tool), STAGE, cx)));
    keys.extend(INK_KEYS.iter().enumerate().map(|(ink, name)| key(name, UseInk(ink), STAGE, cx)));
    for (name, x, y) in [("left", -1, 0), ("right", 1, 0), ("up", 0, -1), ("down", 0, 1)] {
        let with = |modifiers: &str| format!("{modifiers}{name}");
        keys.push(key(name, Nudge(x, y), STAGE, cx));
        keys.push(key(&with("shift-"), Nudge(x * LEAP, y * LEAP), STAGE, cx));
        keys.push(key(&with("secondary-"), Stretch(x, y), STAGE, cx));
        keys.push(key(&with("secondary-shift-"), Stretch(x * LEAP, y * LEAP), STAGE, cx));
    }
    cx.bind_keys(keys);
}

/// The keys of the colours, in their order.
pub const INK_KEYS: [&str; 7] = ["1", "2", "3", "4", "5", "6", "7"];
