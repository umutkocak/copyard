//! The main menu every Mac app has. Nobody sees this one, because Copyard has only an icon in the
//! menu bar. But a Mac finds Cmd+Q in there, and also Cmd+C and Cmd+V for its own dialogs, such as
//! the one that saves a file.

use gpui::{App, KeyBinding, Menu, MenuItem, OsAction, actions};
use gpui_base::input::{Copy, Cut, Paste, SelectAll};

actions!(copyard, [Quit]);

/// The names of the keys come from the bindings, so these have to be there before.
pub fn set_up(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
    cx.set_menus([
        // The first one always is the menu of the app itself.
        Menu::new("Copyard").items([MenuItem::action("Quit Copyard", Quit)]),
        Menu::new("Edit").items([
            MenuItem::os_action("Cut", Cut, OsAction::Cut),
            MenuItem::os_action("Copy", Copy, OsAction::Copy),
            MenuItem::os_action("Paste", Paste, OsAction::Paste),
            MenuItem::os_action("Select All", SelectAll, OsAction::SelectAll),
        ]),
    ]);
}
