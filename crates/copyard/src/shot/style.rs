//! What can be drawn with, and in which colours and sizes.

use copyard_core::mark;
use gpui::{Global, Rgba, rgb};

use crate::{theme::contrast, ui::Icon};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tool {
    Pen,
    Line,
    Arrow,
    Rectangle,
    Ellipse,
    Marker,
    Text,
    Number,
    Blur,
}

impl Tool {
    /// In the order of the bar.
    pub const ALL: [Tool; 9] = [
        Tool::Pen,
        Tool::Line,
        Tool::Arrow,
        Tool::Rectangle,
        Tool::Ellipse,
        Tool::Marker,
        Tool::Text,
        Tool::Number,
        Tool::Blur,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Pen => mark!("Pen"),
            Tool::Line => mark!("Line"),
            Tool::Arrow => mark!("Arrow"),
            Tool::Rectangle => mark!("Rectangle"),
            Tool::Ellipse => mark!("Ellipse"),
            Tool::Marker => mark!("Marker"),
            Tool::Text => mark!("Text"),
            Tool::Number => mark!("Number"),
            Tool::Blur => mark!("Blur"),
        }
    }

    /// The key that takes this tool.
    pub fn key(self) -> &'static str {
        match self {
            Tool::Pen => "p",
            Tool::Line => "l",
            Tool::Arrow => "a",
            Tool::Rectangle => "r",
            Tool::Ellipse => "e",
            Tool::Marker => "m",
            Tool::Text => "t",
            Tool::Number => "n",
            Tool::Blur => "b",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Tool::Pen => Icon::Pen,
            Tool::Line => Icon::Line,
            Tool::Arrow => Icon::ArrowUpRight,
            Tool::Rectangle => Icon::Rectangle,
            Tool::Ellipse => Icon::Ellipse,
            Tool::Marker => Icon::Highlight,
            Tool::Text => Icon::TextT,
            Tool::Number => Icon::NumberCircle,
            Tool::Blur => Icon::Blur,
        }
    }

    /// Whether it draws in a colour.
    pub fn has_ink(self) -> bool {
        self != Tool::Blur
    }

    /// Whether it follows the pointer instead of going straight from one spot to another.
    pub fn is_freehand(self) -> bool {
        matches!(self, Tool::Pen | Tool::Marker)
    }

    /// Whether a click is enough to put it down.
    pub fn is_stamp(self) -> bool {
        matches!(self, Tool::Text | Tool::Number)
    }
}

/// A colour to draw with. It ends up in the picture, so it is the same in the light and in
/// the dark interface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink {
    pub name: &'static str,
    hex: u32,
}

/// Strong enough to be seen on light and on dark pictures.
pub const INKS: [Ink; 7] = [
    Ink { name: mark!("Red"), hex: 0xE5333A },
    Ink { name: mark!("Amber"), hex: 0xF5A30A },
    Ink { name: mark!("Green"), hex: 0x1E9E5A },
    Ink { name: mark!("Denim"), hex: 0x2F66DE },
    Ink { name: mark!("Violet"), hex: 0x8B4FE0 },
    Ink { name: mark!("Black"), hex: 0x15181E },
    Ink { name: mark!("White"), hex: 0xFFFFFF },
];

impl Ink {
    pub fn color(self) -> Rgba {
        rgb(self.hex)
    }

    /// As it is written in an SVG file.
    pub fn css(self) -> String {
        format!("#{:06X}", self.hex)
    }

    /// White or black, whatever can be read on this colour.
    pub fn contrary(self) -> &'static str {
        let on = |hex: u32| contrast(rgb(hex).into(), self.color().into());
        if on(0xFFFFFF) >= 3. { "#FFFFFF" } else { "#15181E" }
    }

    /// The colour of the fine edge around text and numbers, which keeps them readable on
    /// everything.
    pub fn halo(self) -> &'static str {
        if self.name == "White" { "#15181E" } else { "#FFFFFF" }
    }
}

/// How thick lines are and how large text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Size {
    Small,
    Medium,
    Large,
}

impl Size {
    pub const ALL: [Size; 3] = [Size::Small, Size::Medium, Size::Large];

    pub fn label(self) -> &'static str {
        match self {
            Size::Small => mark!("Small"),
            Size::Medium => mark!("Medium"),
            Size::Large => mark!("Large"),
        }
    }

    fn pick(self, sizes: [f32; 3]) -> f32 {
        sizes[self as usize]
    }

    /// The thickness of lines, in points.
    pub fn line(self) -> f32 {
        self.pick([2., 3.5, 6.])
    }

    pub fn marker(self) -> f32 {
        self.pick([12., 20., 32.])
    }

    pub fn text(self) -> f32 {
        self.pick([16., 24., 38.])
    }

    /// How wide a numbered dot is.
    pub fn dot(self) -> f32 {
        self.pick([22., 30., 42.])
    }
}

/// What the next thing is drawn with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub tool: Option<Tool>,
    pub ink: usize,
    pub size: Size,
}

impl Default for Style {
    fn default() -> Style {
        Style { tool: None, ink: 0, size: Size::Medium }
    }
}

/// The style of the last screenshot, for as long as the app runs.
#[derive(Clone, Copy, Debug, Default)]
pub struct LastStyle(pub Style);

impl Global for LastStyle {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_a_key_of_its_own() {
        let mut keys: Vec<&str> = Tool::ALL.iter().map(|tool| tool.key()).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), Tool::ALL.len());
        assert!(!keys.contains(&"c"), "C copies the colour under the pointer");
    }

    #[test]
    fn numbers_can_be_read_on_every_colour() {
        for ink in INKS {
            let text = u32::from_str_radix(&ink.contrary()[1..], 16).unwrap();
            let ratio = contrast(rgb(text).into(), ink.color().into());
            assert!(ratio >= 3., "{}: {ratio}", ink.name);
        }
    }
}
