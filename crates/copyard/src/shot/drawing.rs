//! What was drawn on the picture, with everything that can be undone.

use std::sync::Arc;

use gpui::point;

use super::{
    geometry::{Area, Spot},
    style::{Size, Style, Tool},
};

/// One thing that was drawn. All places are pixels of the screen, so it stays where it is
/// when the selection changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub tool: Tool,
    /// All spots of a freehand line, both ends of everything that is pulled from one spot to
    /// another, the middle of a number, two corners of the space text takes.
    pub spots: Vec<Spot>,
    pub ink: usize,
    pub size: Size,
    pub text: String,
}

impl Mark {
    pub fn new(tool: Tool, at: Spot, style: Style) -> Mark {
        let at = if tool.is_stamp() { whole(at) } else { at };
        let spots = if tool == Tool::Number || tool.is_freehand() { vec![at] } else { vec![at, at] };
        Mark { tool, spots, ink: style.ink, size: style.size, text: String::new() }
    }

    pub fn start(&self) -> Spot {
        self.spots.first().copied().unwrap_or_default()
    }

    pub fn end(&self) -> Spot {
        self.spots.last().copied().unwrap_or_default()
    }

    pub fn moved(&self, x: f32, y: f32) -> Mark {
        let by = if self.tool.is_stamp() { whole(point(x, y)) } else { point(x, y) };
        let spots = self.spots.iter().map(|spot| point(spot.x + by.x, spot.y + by.y)).collect();
        Mark { spots, ..self.clone() }
    }

    /// The pixels between both ends, for shapes and for the blur.
    pub fn area(&self, screen: Area) -> Area {
        Area::between(self.start(), self.end(), screen)
    }

    /// Left, top, right and bottom of all spots, without the thickness of the line.
    pub fn extent(&self) -> (Spot, Spot) {
        let start = self.start();
        self.spots.iter().fold((start, start), |(least, most), spot| {
            (point(least.x.min(spot.x), least.y.min(spot.y)), point(most.x.max(spot.x), most.y.max(spot.y)))
        })
    }

    /// Whether there is anything to see. A click with a tool that wants to be pulled is not.
    pub fn is_visible(&self) -> bool {
        match self.tool {
            Tool::Text => !self.text.trim().is_empty(),
            Tool::Number | Tool::Pen | Tool::Marker => true,
            _ => {
                let (least, most) = self.extent();
                (most.x - least.x).max(most.y - least.y) >= 3.
            }
        }
    }
}

/// Text and numbers are pictures, which are only sharp on whole pixels.
fn whole(spot: Spot) -> Spot {
    point(spot.x.round(), spot.y.round())
}

/// The marks from the lowest to the highest, and the way back.
#[derive(Clone, Debug, Default)]
pub struct Drawing {
    marks: Vec<Arc<Mark>>,
    past: Vec<Vec<Arc<Mark>>>,
    future: Vec<Vec<Arc<Mark>>>,
}

impl Drawing {
    pub fn marks(&self) -> &[Arc<Mark>] {
        &self.marks
    }

    pub fn is_empty(&self) -> bool {
        self.marks.is_empty()
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    fn change(&mut self, change: impl FnOnce(&mut Vec<Arc<Mark>>)) {
        let before = self.marks.clone();
        change(&mut self.marks);
        self.past.push(before);
        self.future.clear();
    }

    pub fn add(&mut self, mark: Mark) {
        self.change(|marks| marks.push(Arc::new(mark)));
    }

    /// Does nothing when the mark stays as it was, so undo never seems stuck.
    pub fn replace(&mut self, index: usize, mark: Mark) {
        if self.marks.get(index).is_some_and(|old| **old != mark) {
            self.change(|marks| marks[index] = Arc::new(mark));
        }
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.marks.len() {
            self.change(|marks| {
                marks.remove(index);
            });
        }
    }

    pub fn undo(&mut self) -> bool {
        let Some(before) = self.past.pop() else { return false };
        self.future.push(std::mem::replace(&mut self.marks, before));
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(after) = self.future.pop() else { return false };
        self.past.push(std::mem::replace(&mut self.marks, after));
        true
    }

    /// The number in a dot: they always count up from one, also after one was deleted.
    pub fn number(&self, index: usize) -> usize {
        self.marks.iter().take(index).filter(|mark| mark.tool == Tool::Number).count() + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(tool: Tool, x: f32) -> Mark {
        Mark::new(tool, point(x, 0.), Style::default())
    }

    fn places(drawing: &Drawing) -> Vec<f32> {
        drawing.marks().iter().map(|mark| mark.start().x).collect()
    }

    #[test]
    fn everything_can_be_undone_and_done_again() {
        let mut drawing = Drawing::default();
        assert!(!drawing.undo() && !drawing.redo());
        drawing.add(mark(Tool::Pen, 1.));
        drawing.add(mark(Tool::Pen, 2.));
        drawing.replace(0, mark(Tool::Pen, 5.));
        drawing.remove(1);
        assert_eq!(places(&drawing), [5.]);
        assert!(drawing.undo());
        assert_eq!(places(&drawing), [5., 2.]);
        assert!(drawing.undo());
        assert_eq!(places(&drawing), [1., 2.]);
        assert!(drawing.undo() && drawing.undo());
        assert!(drawing.is_empty() && !drawing.can_undo());
        while drawing.redo() {}
        assert_eq!(places(&drawing), [5.]);
    }

    #[test]
    fn a_new_mark_ends_the_way_forward() {
        let mut drawing = Drawing::default();
        drawing.add(mark(Tool::Pen, 1.));
        drawing.undo();
        assert!(drawing.can_redo());
        drawing.add(mark(Tool::Pen, 2.));
        assert!(!drawing.can_redo());
        assert_eq!(places(&drawing), [2.]);
    }

    #[test]
    fn changes_that_change_nothing_are_not_remembered() {
        let mut drawing = Drawing::default();
        drawing.add(mark(Tool::Pen, 1.));
        drawing.replace(0, mark(Tool::Pen, 1.));
        drawing.replace(7, mark(Tool::Pen, 1.));
        drawing.remove(7);
        drawing.undo();
        assert!(!drawing.can_undo());
    }

    #[test]
    fn numbers_close_the_gap() {
        let mut drawing = Drawing::default();
        for tool in [Tool::Number, Tool::Pen, Tool::Number, Tool::Number] {
            drawing.add(mark(tool, 0.));
        }
        assert_eq!([0, 2, 3].map(|index| drawing.number(index)), [1, 2, 3]);
        drawing.remove(0);
        assert_eq!([1, 2].map(|index| drawing.number(index)), [1, 2]);
    }

    #[test]
    fn a_click_is_no_shape() {
        assert!(!mark(Tool::Arrow, 1.).is_visible());
        assert!(mark(Tool::Number, 1.).is_visible());
        assert!(!mark(Tool::Text, 1.).is_visible(), "empty text");
        let mut arrow = mark(Tool::Arrow, 1.);
        arrow.spots[1] = point(1., 40.);
        assert!(arrow.is_visible());
    }
}
