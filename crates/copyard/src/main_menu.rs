//! The main menu every Mac app has. Nobody sees this one, because Copyard has only an icon in the
//! menu bar. But a Mac finds Cmd+Q in there, and also Cmd+C and Cmd+V for its own dialogs, such as
//! the one that saves a file.

use copyard_core::t;
use gpui::{App, KeyBinding, Menu, MenuItem, OsAction, actions};
use gpui_base::input::{Copy, Cut, Paste, SelectAll};

actions!(copyard, [Quit]);

/// The names of the keys come from the bindings, so these have to be there before.
pub fn set_up(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
    cx.set_menus([
        // The first one always is the menu of the app itself.
        Menu::new("Copyard").items([MenuItem::action(t!("Quit Copyard"), Quit)]),
        Menu::new(t!("Edit", in "the menu bar")).items([
            MenuItem::os_action(t!("Cut"), Cut, OsAction::Cut),
            MenuItem::os_action(t!("Copy"), Copy, OsAction::Copy),
            MenuItem::os_action(t!("Paste"), Paste, OsAction::Paste),
            MenuItem::os_action(t!("Select All"), SelectAll, OsAction::SelectAll),
        ]),
    ]);
}
