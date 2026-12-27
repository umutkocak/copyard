//! The icon in the notification area or menu bar.

use copyard_core::{t, tn};

use crate::{Result, sys};

/// What the user chose from the icon or its menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    /// The icon itself was clicked.
    Open,
    /// It was clicked once more right away, as in a double click.
    OpenAgain,
    Screenshot,
    ToggleStack,
    TogglePause,
    /// Put away the clips that stay on the screen.
    ClearScreen,
    /// See the newer version.
    Update,
    Settings,
    Quit,
}

/// What the icon and its menu show.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrayState {
    pub paused: bool,
    /// `Some(n)` while a stack with `n` clips is active.
    pub stack: Option<u32>,
    /// The shortcut that opens the panel, for the menu: "Ctrl+Shift+V".
    pub shortcut: String,
    /// The shortcut for a screenshot, which may be empty. `None` where none can be taken.
    pub screenshot_shortcut: Option<String>,
    /// Whether clips stay on the screen, which can then be put away.
    pub has_cards: bool,
    /// Whether there is a newer version of Copyard.
    pub has_update: bool,
}

pub struct Tray {
    inner: sys::tray::Tray,
}

impl Tray {
    /// Shows the icon. It runs on a thread of its own on Windows and Linux; on macOS this
    /// must be called on the main thread.
    pub fn new(state: TrayState, on_event: impl Fn(TrayEvent) + Send + 'static) -> Result<Tray> {
        sys::tray::Tray::new(state, on_event).map(|inner| Tray { inner })
    }

    pub fn update(&self, state: TrayState) {
        self.inner.update(state);
    }
}

/// One line of the menu. The platforms draw the same lines in the same order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MenuItem<'a> {
    pub event: TrayEvent,
    pub label: &'static str,
    /// Shown at the right edge, unless it is empty.
    pub shortcut: &'a str,
    pub checked: bool,
    /// A separator goes above this line.
    pub starts_section: bool,
}

pub(crate) fn menu(state: &TrayState) -> Vec<MenuItem<'_>> {
    let item = |event, label| MenuItem { event, label, shortcut: "", checked: false, starts_section: false };
    let clear = state.has_cards.then(|| item(TrayEvent::ClearScreen, t!("Put away what is on the screen")));
    let update = state.has_update.then(|| item(TrayEvent::Update, t!("A new version is out")));
    let mut items = vec![MenuItem { shortcut: &state.shortcut, ..item(TrayEvent::Open, t!("Open Copyard")) }];
    items.extend(
        state
            .screenshot_shortcut
            .as_deref()
            .map(|shortcut| MenuItem { shortcut, ..item(TrayEvent::Screenshot, t!("Take a screenshot")) }),
    );
    items.extend(clear);
    items.extend([
        MenuItem {
            checked: state.stack.is_some(),
            starts_section: true,
            ..item(TrayEvent::ToggleStack, t!("Collect a stack"))
        },
        MenuItem { checked: state.paused, ..item(TrayEvent::TogglePause, t!("Pause recording")) },
        MenuItem { starts_section: true, ..item(TrayEvent::Settings, t!("Settings")) },
    ]);
    items.extend(update);
    items.push(item(TrayEvent::Quit, t!("Quit Copyard")));
    items
}

/// The text shown when the pointer rests on the icon.
pub(crate) fn tooltip(state: &TrayState) -> String {
    let stack = state.stack.map(|clips| tn!(clips, "{n} clip in the stack", "{n} clips in the stack"));
    match (stack, state.paused) {
        (None, false) => "Copyard".to_owned(),
        (None, true) => format!("Copyard: {}", t!("paused")),
        (Some(stack), false) => format!("Copyard: {stack}"),
        (Some(stack), true) => format!("Copyard: {stack}, {}", t!("paused")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_checks_what_is_on() {
        let checked = |state: &TrayState| -> Vec<TrayEvent> {
            menu(state).iter().filter(|item| item.checked).map(|item| item.event).collect()
        };
        assert_eq!(checked(&TrayState::default()), []);
        assert_eq!(checked(&TrayState { paused: true, ..Default::default() }), [TrayEvent::TogglePause]);
        assert_eq!(checked(&TrayState { stack: Some(0), ..Default::default() }), [TrayEvent::ToggleStack]);
    }

    #[test]
    fn some_lines_are_only_there_when_they_are_needed() {
        let has = |event, state: TrayState| menu(&state).iter().any(|item| item.event == event);
        for event in [TrayEvent::ClearScreen, TrayEvent::Update] {
            assert!(!has(event, TrayState::default()));
        }
        assert!(has(TrayEvent::ClearScreen, TrayState { has_cards: true, ..Default::default() }));
        assert!(has(TrayEvent::Update, TrayState { has_update: true, ..Default::default() }));
    }

    #[test]
    fn a_screenshot_is_only_offered_where_one_can_be_taken() {
        let offers = |shortcut: Option<&str>| {
            let state = TrayState { screenshot_shortcut: shortcut.map(str::to_owned), ..Default::default() };
            let menu = menu(&state);
            menu.iter().find(|item| item.event == TrayEvent::Screenshot).map(|item| item.shortcut.to_owned())
        };
        assert_eq!(offers(None), None);
        assert_eq!(offers(Some("")).as_deref(), Some(""));
        assert_eq!(offers(Some("Ctrl+Print")).as_deref(), Some("Ctrl+Print"));
    }

    #[test]
    fn tooltip_counts_the_stack() {
        let tooltip = |paused, stack| tooltip(&TrayState { paused, stack, ..Default::default() });
        assert_eq!(tooltip(false, None), "Copyard");
        assert_eq!(tooltip(true, None), "Copyard: paused");
        assert_eq!(tooltip(false, Some(1)), "Copyard: 1 clip in the stack");
        assert_eq!(tooltip(true, Some(3)), "Copyard: 3 clips in the stack, paused");
    }
}
