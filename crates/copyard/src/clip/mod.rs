//! How clips look, whatever they are shown in.

pub mod actions;
mod card;
pub mod carry;
pub mod content;
pub mod detail;
pub mod fate;
mod file;
pub mod highlight;
pub mod item;
mod line;
pub mod parts;
pub mod pieces;
pub mod when;
pub mod words;

pub use card::Card;
pub use item::Item;
pub use line::{Emphasis, LINE_HEIGHT, Line};

use copyard_core::Kind;

use crate::ui::Icon;

pub fn kind_icon(kind: Kind) -> Icon {
    match kind {
        Kind::Text => Icon::Text,
        Kind::Link => Icon::Link,
        Kind::Email => Icon::Mail,
        Kind::Phone => Icon::Phone,
        Kind::Color => Icon::Color,
        Kind::Code => Icon::Code,
        Kind::Image => Icon::Image,
        Kind::Files => Icon::Files,
    }
}

/// The word for several clips of a kind, for filters: "Links", "Images".
pub fn kind_plural(kind: Kind) -> &'static str {
    match kind {
        Kind::Text => "Text",
        Kind::Link => "Links",
        Kind::Email => "Emails",
        Kind::Phone => "Phone numbers",
        Kind::Color => "Colors",
        Kind::Code => "Code",
        Kind::Image => "Images",
        Kind::Files => "Files",
    }
}
