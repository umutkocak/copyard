//! What the settings and the shell tell each other about the global shortcuts.

use std::{collections::HashMap, sync::Arc};

use gpui::Context;

use super::{Change, Model};

#[derive(Default)]
pub struct Shortcuts {
    released: bool,
    /// Why a shortcut does not work, by its text in the settings.
    problems: HashMap<String, Arc<str>>,
}

impl Model {
    /// Whether all global shortcuts are switched off, so the keys of any of them can be
    /// pressed to choose a new one.
    pub fn shortcuts_released(&self) -> bool {
        self.shortcuts.released
    }

    /// Asks the shell to let go of the global shortcuts, or to take them again.
    pub fn release_shortcuts(&mut self, released: bool, cx: &mut Context<Self>) {
        if self.shortcuts.released != released {
            self.shortcuts.released = released;
            cx.emit(Change::Shortcuts);
        }
    }

    /// Why the shortcut with this text in the settings does not work, if it does not.
    pub fn shortcut_problem(&self, keys: &str) -> Option<Arc<str>> {
        self.shortcuts.problems.get(keys).cloned()
    }

    pub fn set_shortcut_problem(&mut self, keys: &str, problem: Option<Arc<str>>, cx: &mut Context<Self>) {
        let changed = match problem {
            Some(problem) => {
                self.shortcuts.problems.insert(keys.to_owned(), problem.clone()).as_ref() != Some(&problem)
            }
            None => self.shortcuts.problems.remove(keys).is_some(),
        };
        if changed {
            cx.notify();
        }
    }
}
