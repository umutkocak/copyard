//! What a view asks the running app to do. Views never touch the clipboard, the keyboard or
//! other windows themselves; the [`crate::shell::Shell`] does.

use std::sync::Arc;

use copyard_core::{ClipId, settings::PanelView, transform::Transform};
use copyard_platform::{ocr, screen};
use gpui::SharedString;

use crate::model::stack::Stack;

/// In which form clips are pasted or copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// With all formats, exactly as they were copied.
    Original,
    Plain,
    Changed(Transform),
}

#[derive(Clone, Debug)]
pub enum Request {
    /// Put clips on the clipboard and into the app the user came from.
    Paste(Vec<ClipId>, Form),
    /// Only put them on the clipboard.
    Copy(Vec<ClipId>, Form),
    CopyText(SharedString),
    /// Paste this part of a clip.
    PasteText(ClipId, SharedString),
    /// Type the text of a clip key by key and leave the clipboard alone.
    Type(ClipId),
    /// Paste this one after another, each time the user presses the paste keys.
    PasteStack(Stack),
    /// Put a picture, a PNG file, on the clipboard.
    CopyPicture(Arc<[u8]>),
    /// Let a clip stay on the screen, above all windows.
    KeepOnScreen(ClipId),
    /// The user drags clips out of the panel, to drop them on another program.
    DragOut(Vec<ClipId>),
    /// Open the panel.
    Open,
    /// Open it in this view, just this once.
    OpenAs(PanelView),
    /// Open it with these words in the search.
    Find(SharedString),
    Settings(SettingsPage),
    /// Let the user choose a part of the screen.
    Screenshot(Purpose),
    /// Hide the panel.
    Close,
    Quit,
}

/// What a part of the screen is chosen for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose {
    Picture,
    /// Only the words in it.
    Words,
}

impl Purpose {
    /// Whether this can be done here. What cannot is not offered anywhere.
    pub fn is_available(self) -> bool {
        screen::is_available() && (self == Purpose::Picture || ocr::is_available())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsPage {
    #[default]
    General,
    Shortcuts,
    Panel,
    Appearance,
    Recording,
    Folders,
    Screenshots,
    Import,
    Devices,
    Assistants,
    About,
    /// What Copyard can do. It is no page, but takes the place of all of them.
    Guide,
}

/// What Copyard can be asked for on the command line, as in `copyard toggle`. Made for
/// launchers, and for desktops that keep global shortcuts to themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    Open,
    Hybrid,
    Compact,
    /// Open the panel, or close it if it is open.
    Toggle,
    Close,
    Stack,
    PastePlain,
    Pause,
    Screenshot,
    ReadScreen,
    Settings,
    Guide,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownOrder;

impl Order {
    const ALL: [(&'static str, Order); 13] = [
        ("open", Order::Open),
        ("hybrid", Order::Hybrid),
        ("compact", Order::Compact),
        ("toggle", Order::Toggle),
        ("close", Order::Close),
        ("stack", Order::Stack),
        ("paste-plain", Order::PastePlain),
        ("pause", Order::Pause),
        ("screenshot", Order::Screenshot),
        ("read-screen", Order::ReadScreen),
        ("settings", Order::Settings),
        ("guide", Order::Guide),
        ("quit", Order::Quit),
    ];

    pub fn words() -> [&'static str; 13] {
        Order::ALL.map(|(word, _)| word)
    }

    pub fn word(self) -> &'static str {
        Order::ALL[self as usize].0
    }

    /// Whether there is nothing to do when Copyard is not running.
    pub fn ends_something(self) -> bool {
        matches!(self, Order::Close | Order::Quit)
    }
}

impl std::str::FromStr for Order {
    type Err = UnknownOrder;

    fn from_str(word: &str) -> Result<Order, UnknownOrder> {
        Order::ALL.iter().find(|(known, _)| *known == word).map(|(_, order)| *order).ok_or(UnknownOrder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_order_has_its_own_word() {
        for (word, order) in Order::ALL {
            assert_eq!((order.word(), word.parse()), (word, Ok(order)));
        }
        assert_eq!("copy".parse::<Order>(), Err(UnknownOrder));
    }

    #[test]
    fn the_help_explains_every_order() {
        let explained: Vec<&str> = crate::terminal::help::ORDERS.iter().map(|(order, _)| *order).collect();
        assert_eq!(explained, Order::words());
    }
}
