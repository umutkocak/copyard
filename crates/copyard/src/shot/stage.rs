//! What happens on one frozen screen: a part of it is chosen, and things are drawn on it.
//! Knows nothing of windows and events, so every step can be tried out in a test.

use std::{ops::Range, rc::Rc, sync::Arc};

use gpui::{CursorStyle, point};

use super::{
    drawing::{Drawing, Mark},
    geometry::{Area, Handle, Spot, squared, straightened},
    outline,
    style::{Size, Style, Tool},
};

/// How far the pointer moves before a click becomes a drag, in points.
const SLACK: f32 = 4.;
/// How close to the edge of the selection the pointer has to be to take it, in points.
const REACH: f32 = 7.;
/// How much text can be pasted. All of it is drawn again after every key, so a whole file would
/// bring the overlay to a stop, which covers everything else.
const MOST_LINES: usize = 20;
const MOST_LETTERS: usize = 1_000;

/// Tells how wide and high the text of a mark is, in pixels.
pub type Measure = Rc<dyn Fn(&Mark) -> (f32, f32)>;

/// What a release of the pointer has led to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// A part of the screen is chosen now.
    Chosen,
    /// Letters can be typed now.
    Typing,
}

/// What the pressed pointer is doing.
#[derive(Clone, Copy, Debug)]
enum Press {
    /// Nothing is chosen yet: a click takes the window below, a drag its own part.
    Choose {
        from: Spot,
        pulled: bool,
    },
    Move {
        from: Spot,
        area: Area,
    },
    Resize {
        from: Spot,
        area: Area,
        handle: Handle,
    },
    Draw,
    /// Moves a mark. `write` is set when a click on it should open its text.
    Shift {
        from: Spot,
        index: usize,
        write: bool,
    },
}

/// Text while it is written.
#[derive(Clone, Debug)]
pub struct Typing {
    pub mark: Mark,
    /// The mark that is changed. `None` for a new one.
    index: Option<usize>,
    /// Where the next letter goes, in bytes.
    pub caret: usize,
    /// What an input method is still composing.
    pub composed: Option<Range<usize>>,
}

/// A mark to draw, with the number it would show.
#[derive(Clone)]
pub struct Shown {
    pub mark: Arc<Mark>,
    pub number: usize,
}

pub struct Stage {
    pub screen: Area,
    pub scale: f32,
    windows: Vec<Area>,
    measure: Measure,
    /// The window that a click would take.
    highlight: Option<usize>,
    selection: Option<Area>,
    /// The window whose frame was taken as it is.
    taken: Option<usize>,
    /// Whether the selection comes from the click just before. A second one takes everything.
    fresh: bool,
    drawing: Drawing,
    style: Style,
    live: Option<Mark>,
    chosen: Option<usize>,
    shift: Option<(f32, f32)>,
    typing: Option<Typing>,
    press: Option<Press>,
}

impl Stage {
    /// The windows are given from front to back.
    pub fn new(screen: Area, scale: f32, windows: Vec<Area>, style: Style, measure: Measure) -> Stage {
        Stage {
            screen,
            scale,
            windows,
            measure,
            highlight: None,
            selection: None,
            taken: None,
            fresh: false,
            drawing: Drawing::default(),
            style,
            live: None,
            chosen: None,
            shift: None,
            typing: None,
            press: None,
        }
    }

    pub fn selection(&self) -> Option<Area> {
        self.selection
    }

    /// The part that stays bright: the selection, or what a click would take.
    pub fn bright(&self) -> Option<Area> {
        self.selection.or_else(|| self.highlight.map(|index| self.windows[index]))
    }

    /// The window that was taken with its exact frame, as its place in the list.
    pub fn taken(&self) -> Option<usize> {
        self.taken
    }

    pub fn style(&self) -> Style {
        self.style
    }

    pub fn typing(&self) -> Option<&Typing> {
        self.typing.as_ref()
    }

    pub fn chosen(&self) -> Option<&Arc<Mark>> {
        self.chosen.and_then(|index| self.drawing.marks().get(index))
    }

    pub fn can_undo(&self) -> bool {
        self.drawing.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.drawing.can_redo()
    }

    /// Whether the size of the selection is being changed, so its numbers matter.
    pub fn is_sizing(&self) -> bool {
        matches!(self.press, Some(Press::Choose { pulled: true, .. } | Press::Resize { .. }))
    }

    /// Whether the selection is on its way to another place or size.
    pub fn is_moving(&self) -> bool {
        self.is_sizing() || matches!(self.press, Some(Press::Move { .. }))
    }

    pub fn is_drawing(&self) -> bool {
        matches!(self.press, Some(Press::Draw | Press::Shift { .. }))
    }

    pub fn is_pressed(&self) -> bool {
        self.press.is_some()
    }

    /// Whether nothing is chosen, and nothing is drawn that waits for the next selection.
    pub fn is_empty(&self) -> bool {
        self.selection.is_none() && self.press.is_none() && self.drawing.is_empty()
    }

    /// Everything to draw from the lowest to the highest, with what is changing right now.
    pub fn marks(&self) -> Vec<Shown> {
        let shift = self.shift;
        let typed = self.typing.as_ref();
        let mut shown = Vec::with_capacity(self.drawing.marks().len() + 1);
        for (index, mark) in self.drawing.marks().iter().enumerate() {
            let mark = match shift.filter(|_| self.chosen == Some(index)) {
                Some((x, y)) => Arc::new(mark.moved(x, y)),
                None => mark.clone(),
            };
            let mark = match typed.filter(|typing| typing.index == Some(index)) {
                Some(typing) => Arc::new(typing.mark.clone()),
                None => mark,
            };
            shown.push(Shown { mark, number: self.drawing.number(index) });
        }
        let number = self.drawing.number(self.drawing.marks().len());
        let new = typed.filter(|typing| typing.index.is_none()).map(|typing| &typing.mark);
        for mark in new.into_iter().chain(&self.live) {
            shown.push(Shown { mark: Arc::new(mark.clone()), number });
        }
        shown
    }

    /// The mark that is chosen, where it is drawn right now.
    pub fn chosen_place(&self) -> Option<(Spot, Spot)> {
        let mark = self.chosen()?;
        let (x, y) = self.shift.unwrap_or_default();
        let (least, most) = mark.moved(x, y).extent();
        let room = match mark.tool {
            Tool::Marker => mark.size.marker(),
            Tool::Number => mark.size.dot(),
            Tool::Arrow => mark.size.line() * 4.,
            Tool::Text | Tool::Blur => 0.,
            _ => mark.size.line(),
        } * self.scale
            / 2.
            + 4. * self.scale;
        Some((point(least.x - room, least.y - room), point(most.x + room, most.y + room)))
    }

    // Choosing

    /// The pointer moved without a button. Returns whether something changed.
    pub fn hover(&mut self, spot: Option<Spot>) -> bool {
        if self.selection.is_some() || self.press.is_some() {
            return false;
        }
        let before = self.highlight;
        self.highlight = spot.and_then(|spot| self.windows.iter().position(|window| window.contains(spot)));
        before != self.highlight
    }

    /// Goes through the windows with the keyboard.
    pub fn next_window(&mut self, by: isize) {
        let count = self.windows.len() as isize;
        if count == 0 || self.selection.is_some() {
            return;
        }
        let next = match self.highlight {
            Some(index) => (index as isize + by).rem_euclid(count),
            None if by > 0 => 0,
            None => count - 1,
        };
        self.highlight = Some(next as usize);
    }

    /// Takes the highlighted window, or the whole screen when there is none.
    pub fn take_highlight(&mut self) -> bool {
        if self.selection.is_some() {
            return false;
        }
        self.selection = Some(self.highlight.map_or(self.screen, |index| self.windows[index]));
        self.taken = self.highlight.take();
        true
    }

    pub fn take_all(&mut self) {
        self.finish_typing();
        self.end_press();
        self.selection = Some(self.screen);
        self.taken = None;
        self.highlight = None;
        self.fresh = false;
    }

    fn set_selection(&mut self, area: Area) {
        if self.selection != Some(area) {
            self.selection = Some(area);
            self.taken = None;
        }
    }

    // The pointer

    /// Gives up what the pressed pointer is doing, with everything that belongs to it. Returns
    /// whether it was doing something.
    fn end_press(&mut self) -> bool {
        self.live = None;
        self.shift = None;
        self.press.take().is_some()
    }

    pub fn press(&mut self, spot: Spot, clicks: usize) {
        // The system does not tell when the button is let go of in another program.
        self.end_press();
        if self.typing.is_some() {
            // The click only ends the text. Otherwise it would be easy to draw by accident.
            self.finish_typing();
            return;
        }
        let Some(area) = self.selection else {
            self.press = Some(Press::Choose { from: spot, pulled: false });
            return;
        };
        if clicks == 2 && std::mem::take(&mut self.fresh) {
            return self.take_all();
        }
        self.fresh = false;
        if let Some(handle) = Handle::at(area, spot, REACH * self.scale) {
            self.press = Some(Press::Resize { from: spot, area, handle });
        } else if !area.contains(spot) {
            if self.drawing.is_empty() {
                self.selection = None;
                self.taken = None;
                self.press = Some(Press::Choose { from: spot, pulled: false });
            }
        } else {
            self.press_inside(spot, clicks, area);
        }
    }

    fn press_inside(&mut self, spot: Spot, clicks: usize, area: Area) {
        let below = self.mark_at(spot);
        // Text and numbers are taken by their own tool as well: nobody wants two on top of
        // each other.
        let takes = |tool: Tool| match self.style.tool {
            None => true,
            Some(own) => own == tool && matches!(own, Tool::Text | Tool::Number),
        };
        if let Some(index) = below.filter(|index| takes(self.drawing.marks()[*index].tool)) {
            let is_text = self.drawing.marks()[index].tool == Tool::Text;
            let write = is_text && (clicks == 2 || self.style.tool.is_some());
            self.chosen = Some(index);
            self.press = Some(Press::Shift { from: spot, index, write });
            return;
        }
        self.chosen = None;
        let Some(tool) = self.style.tool else {
            self.press = Some(Press::Move { from: spot, area });
            return;
        };
        let mut mark = Mark::new(tool, spot, self.style);
        if tool == Tool::Text {
            // The first line is where the pointer is, not below it.
            let (_, height) = (self.measure)(&mark);
            mark = mark.moved(0., -height / 2.);
        }
        self.live = Some(mark);
        self.press = Some(Press::Draw);
    }

    /// The pointer moved with the button pressed. `straight` is the Shift key.
    pub fn pull(&mut self, spot: Spot, straight: bool) {
        let Some(press) = self.press else { return };
        let moved = |from: Spot| (spot.x - from.x, spot.y - from.y);
        let whole = |from: Spot| (moved(from).0.round() as i32, moved(from).1.round() as i32);
        let is_far = |from: Spot, scale: f32| moved(from).0.hypot(moved(from).1) >= SLACK * scale;
        match press {
            Press::Choose { from, pulled } => {
                if pulled || is_far(from, self.scale) {
                    let to = if straight { squared(from, spot) } else { spot };
                    self.set_selection(Area::between(from, to, self.screen));
                    self.highlight = None;
                    self.press = Some(Press::Choose { from, pulled: true });
                }
            }
            Press::Move { from, area } => {
                let (x, y) = whole(from);
                self.set_selection(area.moved(x, y, self.screen));
            }
            Press::Resize { from, area, handle } => {
                let (x, y) = whole(from);
                self.set_selection(area.resized(handle, x, y, self.screen));
            }
            Press::Shift { from, index, .. } => {
                if self.shift.is_some() || is_far(from, self.scale) {
                    self.shift = Some(moved(from));
                    self.press = Some(Press::Shift { from, index, write: false });
                }
            }
            Press::Draw => self.draw(spot, straight),
        }
    }

    fn draw(&mut self, spot: Spot, straight: bool) {
        let Some(mark) = &mut self.live else { return };
        let start = mark.start();
        match mark.tool {
            Tool::Text => {}
            Tool::Number => mark.spots = vec![spot],
            tool if tool.is_freehand() => {
                if straight {
                    mark.spots = vec![start, straightened(start, spot)];
                    return;
                }
                let end = mark.end();
                // Spots that are closer only make the line shaky.
                if (spot.x - end.x).hypot(spot.y - end.y) >= 1.5 * self.scale {
                    mark.spots.push(spot);
                }
            }
            tool => {
                let end = match (straight, tool) {
                    (false, _) => spot,
                    (true, Tool::Line | Tool::Arrow) => straightened(start, spot),
                    (true, _) => squared(start, spot),
                };
                mark.spots = vec![start, end];
            }
        }
    }

    pub fn release(&mut self) -> Option<Outcome> {
        match self.press.take()? {
            Press::Choose { pulled: true, .. } => {
                self.fresh = false;
                Some(Outcome::Chosen)
            }
            Press::Choose { from, .. } => {
                self.hover(Some(from));
                self.take_highlight();
                self.fresh = true;
                Some(Outcome::Chosen)
            }
            Press::Move { .. } | Press::Resize { .. } => None,
            Press::Shift { index, write, .. } => {
                if let Some((x, y)) = self.shift.take()
                    && let Some(mark) = self.drawing.marks().get(index)
                {
                    self.drawing.replace(index, mark.moved(x, y));
                }
                write.then(|| self.write(index)).flatten()
            }
            Press::Draw => {
                let mark = self.live.take()?;
                if mark.tool == Tool::Text {
                    self.typing = Some(Typing { mark, index: None, caret: 0, composed: None });
                    return Some(Outcome::Typing);
                }
                if mark.is_visible() {
                    self.drawing.add(mark);
                }
                None
            }
        }
    }

    /// The highest mark under the pointer.
    fn mark_at(&self, spot: Spot) -> Option<usize> {
        self.drawing.marks().iter().rposition(|mark| outline::hits(mark, spot, self.scale))
    }

    pub fn cursor(&self, spot: Spot) -> CursorStyle {
        match self.press {
            Some(Press::Resize { handle, .. }) => return handle.cursor(),
            Some(Press::Move { .. } | Press::Shift { .. }) => return CursorStyle::ClosedHand,
            Some(_) => return CursorStyle::Crosshair,
            None => {}
        }
        let Some(area) = self.selection else { return CursorStyle::Crosshair };
        if let Some(handle) = Handle::at(area, spot, REACH * self.scale) {
            return handle.cursor();
        }
        if !area.contains(spot) {
            return if self.drawing.is_empty() { CursorStyle::Crosshair } else { CursorStyle::Arrow };
        }
        match self.style.tool {
            Some(Tool::Text) => CursorStyle::IBeam,
            Some(_) => CursorStyle::Crosshair,
            None => match self.mark_at(spot) {
                Some(_) => CursorStyle::PointingHand,
                None => CursorStyle::OpenHand,
            },
        }
    }

    // The keyboard

    /// Moves the chosen mark, or the selection when none is chosen.
    pub fn nudge(&mut self, x: i32, y: i32) {
        if let Some(index) = self.chosen {
            if let Some(mark) = self.drawing.marks().get(index) {
                self.drawing.replace(index, mark.moved(x as f32, y as f32));
            }
        } else if let Some(area) = self.selection {
            self.set_selection(area.moved(x, y, self.screen));
        }
    }

    /// Moves the right and the lower edge of the selection.
    pub fn stretch(&mut self, x: i32, y: i32) {
        let Some(area) = self.selection else { return };
        let width = (area.width + x).clamp(1, self.screen.right() - area.x);
        let height = (area.height + y).clamp(1, self.screen.bottom() - area.y);
        self.set_selection(Area { width, height, ..area });
    }

    /// Goes back one step. Returns `false` when there is none left, so the overlay closes.
    pub fn back(&mut self) -> bool {
        if self.typing.is_some() {
            self.finish_typing();
        } else if let Some(press) = self.press {
            self.end_press();
            if let Press::Move { area, .. } | Press::Resize { area, .. } = press {
                self.selection = Some(area);
            } else if let Press::Choose { .. } = press {
                self.selection = None;
            }
        } else if self.chosen.is_some() {
            self.chosen = None;
        } else if self.style.tool.is_some() && self.selection.is_some() {
            self.style.tool = None;
        } else if self.selection.is_some() {
            // What was drawn waits for the next selection.
            self.selection = None;
            self.taken = None;
        } else {
            return false;
        }
        true
    }

    // Drawing

    /// Takes a tool, or puts it away when it is already in use.
    pub fn pick_tool(&mut self, tool: Option<Tool>) {
        // Fast hands press the key before the button is up. What they drew stays.
        if self.is_drawing() {
            self.release();
        }
        self.finish_typing();
        self.chosen = None;
        self.style.tool = tool.filter(|_| self.style.tool != tool);
    }

    /// Chooses a colour, also for the chosen mark and for the text that is being written.
    pub fn pick_ink(&mut self, ink: usize) {
        self.style.ink = ink;
        self.restyle(|mark| mark.ink = ink);
    }

    pub fn pick_size(&mut self, size: Size) {
        self.style.size = size;
        self.restyle(|mark| mark.size = size);
    }

    fn restyle(&mut self, change: impl Fn(&mut Mark)) {
        let measure = self.measure.clone();
        if let Some(typing) = &mut self.typing {
            change(&mut typing.mark);
            fit(&mut typing.mark, &measure);
        } else if let Some(index) = self.chosen
            && let Some(mark) = self.drawing.marks().get(index)
        {
            let mut mark = Mark::clone(mark);
            change(&mut mark);
            fit(&mut mark, &measure);
            self.drawing.replace(index, mark);
        }
    }

    pub fn delete_chosen(&mut self) {
        self.end_press();
        if let Some(index) = self.chosen.take() {
            self.drawing.remove(index);
        }
    }

    pub fn undo(&mut self) {
        self.finish_typing();
        self.chosen = None;
        // What is on its way is the last thing there is to take back.
        if !self.end_press() {
            self.drawing.undo();
        }
    }

    pub fn redo(&mut self) {
        self.finish_typing();
        self.chosen = None;
        self.end_press();
        self.drawing.redo();
    }

    // Text

    /// Opens the text of a mark.
    fn write(&mut self, index: usize) -> Option<Outcome> {
        let mark = self.drawing.marks().get(index).filter(|mark| mark.tool == Tool::Text)?;
        let mark = Mark::clone(mark);
        self.chosen = None;
        self.style = Style { ink: mark.ink, size: mark.size, ..self.style };
        self.typing = Some(Typing { caret: mark.text.len(), mark, index: Some(index), composed: None });
        Some(Outcome::Typing)
    }

    /// Changes the text that is being written.
    pub fn edit(&mut self, change: impl FnOnce(&mut Typing)) {
        if let Some(typing) = &mut self.typing {
            change(typing);
            fit(&mut typing.mark, &self.measure);
        }
    }

    /// Keeps the text. An empty one disappears.
    pub fn finish_typing(&mut self) {
        let Some(Typing { mark, index, .. }) = self.typing.take() else { return };
        match (index, mark.is_visible()) {
            (Some(index), true) => self.drawing.replace(index, mark),
            (Some(index), false) => self.drawing.remove(index),
            (None, true) => self.drawing.add(mark),
            (None, false) => {}
        }
    }
}

/// Remembers how much room the text takes.
fn fit(mark: &mut Mark, measure: &Measure) {
    if mark.tool == Tool::Text {
        let (start, (width, height)) = (mark.start(), measure(mark));
        mark.spots = vec![start, point(start.x + width, start.y + height)];
    }
}

impl Typing {
    /// Puts text in place of a part, or at the caret.
    pub fn replace(&mut self, range: Option<Range<usize>>, text: &str) {
        let range = range.or(self.composed.take()).unwrap_or(self.caret..self.caret);
        let range = self.inside(range);
        self.mark.text.replace_range(range.clone(), text);
        self.caret = range.start + text.len();
        self.composed = None;
    }

    /// Puts text from another program at the caret, as much of it as there is room for.
    pub fn paste(&mut self, text: &str) {
        let lines = MOST_LINES.saturating_sub(self.mark.text.matches('\n').count());
        let letters = MOST_LETTERS.saturating_sub(self.mark.text.chars().count());
        let text = text.replace("\r\n", "\n");
        let first: Vec<&str> = text.split('\n').take(lines).collect();
        let first: String = first.join("\n").chars().take(letters).collect();
        self.replace(None, &first);
    }

    /// Letters can be longer than a byte: moves both ends to where letters start.
    fn inside(&self, range: Range<usize>) -> Range<usize> {
        let letter = |at: usize| {
            let at = at.min(self.mark.text.len());
            (0..=at).rev().find(|at| self.mark.text.is_char_boundary(*at)).unwrap_or(0)
        };
        let start = letter(range.start);
        start..letter(range.end).max(start)
    }

    fn before(&self) -> usize {
        let text = &self.mark.text[..self.caret];
        text.char_indices().next_back().map_or(0, |(at, _)| at)
    }

    fn after(&self) -> usize {
        let text = &self.mark.text[self.caret..];
        text.chars().next().map_or(self.caret, |letter| self.caret + letter.len_utf8())
    }

    pub fn left(&mut self) {
        self.caret = self.before();
    }

    pub fn right(&mut self) {
        self.caret = self.after();
    }

    /// To the start of the line.
    pub fn home(&mut self) {
        self.caret = self.mark.text[..self.caret].rfind('\n').map_or(0, |at| at + 1);
    }

    pub fn end(&mut self) {
        let rest = &self.mark.text[self.caret..];
        self.caret += rest.find('\n').unwrap_or(rest.len());
    }

    pub fn delete_back(&mut self) {
        self.replace(Some(self.before()..self.caret), "");
    }

    pub fn delete_forward(&mut self) {
        self.replace(Some(self.caret..self.after()), "");
    }

    /// The line of the caret and the text in front of it.
    pub fn caret_line(&self) -> (usize, &str) {
        let before = &self.mark.text[..self.caret];
        (before.matches('\n').count(), before.rsplit('\n').next().unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Area = Area { x: 0, y: 0, width: 2560, height: 1440 };
    const FRONT: Area = Area { x: 100, y: 100, width: 800, height: 600 };
    const BACK: Area = Area { x: 0, y: 0, width: 1400, height: 1200 };

    fn stage() -> Stage {
        let measure = Rc::new(|mark: &Mark| {
            let lines = mark.text.split('\n').map(|line| line.chars().count()).max().unwrap_or(0);
            (lines as f32 * 10., mark.text.split('\n').count() as f32 * 20.)
        });
        Stage::new(SCREEN, 1., vec![FRONT, BACK], Style::default(), measure)
    }

    fn drag(stage: &mut Stage, from: (f32, f32), to: (f32, f32)) -> Option<Outcome> {
        stage.press(point(from.0, from.1), 1);
        stage.pull(point((from.0 + to.0) / 2., (from.1 + to.1) / 2.), false);
        stage.pull(point(to.0, to.1), false);
        stage.release()
    }

    fn click(stage: &mut Stage, x: f32, y: f32, clicks: usize) -> Option<Outcome> {
        stage.press(point(x, y), clicks);
        stage.release()
    }

    /// A stage with a selection and a tool.
    fn drawing_with(tool: Tool) -> Stage {
        let mut stage = stage();
        drag(&mut stage, (500., 500.), (999., 899.));
        stage.pick_tool(Some(tool));
        stage
    }

    #[test]
    fn a_click_takes_the_window_in_front() {
        let mut stage = stage();
        assert!(stage.hover(Some(point(200., 200.))));
        assert_eq!(stage.bright(), Some(FRONT));
        assert!(stage.hover(Some(point(50., 50.))));
        assert_eq!(stage.bright(), Some(BACK));
        assert_eq!(click(&mut stage, 200., 200., 1), Some(Outcome::Chosen));
        assert_eq!((stage.selection(), stage.taken()), (Some(FRONT), Some(0)));
    }

    #[test]
    fn a_click_beside_all_windows_takes_the_screen() {
        let mut stage = stage();
        click(&mut stage, 2000., 1300., 1);
        assert_eq!((stage.selection(), stage.taken()), (Some(SCREEN), None));
    }

    #[test]
    fn a_double_click_takes_the_screen() {
        let mut stage = stage();
        click(&mut stage, 200., 200., 1);
        click(&mut stage, 200., 200., 2);
        assert_eq!((stage.selection(), stage.taken()), (Some(SCREEN), None));
        let mut stage = self::stage();
        drag(&mut stage, (500., 500.), (600., 600.));
        click(&mut stage, 550., 550., 2);
        assert_eq!(stage.selection(), Some(Area::new(500, 500, 101, 101)), "only right after the first");
    }

    #[test]
    fn a_drag_takes_its_own_part() {
        let mut stage = stage();
        stage.press(point(500., 500.), 1);
        stage.pull(point(502., 501.), false);
        assert_eq!(stage.selection(), None, "a shaky click is still a click");
        stage.pull(point(599., 549.), false);
        assert!(stage.is_sizing());
        assert_eq!(stage.release(), Some(Outcome::Chosen));
        assert_eq!(stage.selection(), Some(Area::new(500, 500, 100, 50)));
        assert_eq!(stage.taken(), None);
    }

    #[test]
    fn the_selection_moves_and_resizes() {
        let mut stage = stage();
        drag(&mut stage, (500., 500.), (999., 899.));
        drag(&mut stage, (700., 700.), (720., 690.));
        assert_eq!(stage.selection(), Some(Area::new(520, 490, 500, 400)));
        drag(&mut stage, (1020., 890.), (1040., 910.));
        assert_eq!(stage.selection(), Some(Area::new(520, 490, 520, 420)));
        stage.nudge(-1, 10);
        assert_eq!(stage.selection(), Some(Area::new(519, 500, 520, 420)));
        stage.stretch(-20, 1);
        assert_eq!(stage.selection(), Some(Area::new(519, 500, 500, 421)));
        stage.stretch(-9999, 9999);
        assert_eq!(stage.selection(), Some(Area::new(519, 500, 1, 940)));
    }

    #[test]
    fn a_press_outside_starts_over_until_something_is_drawn() {
        let mut stage = drawing_with(Tool::Arrow);
        drag(&mut stage, (1500., 1000.), (1599., 1099.));
        assert_eq!(stage.selection(), Some(Area::new(1500, 1000, 100, 100)));
        drag(&mut stage, (1510., 1010.), (1580., 1050.));
        drag(&mut stage, (10., 10.), (90., 90.));
        assert_eq!(stage.selection(), Some(Area::new(1500, 1000, 100, 100)));
    }

    #[test]
    fn windows_can_be_taken_with_the_keyboard() {
        let mut stage = stage();
        stage.next_window(1);
        assert_eq!(stage.bright(), Some(FRONT));
        stage.next_window(1);
        stage.next_window(1);
        assert_eq!(stage.bright(), Some(FRONT), "it goes around");
        stage.next_window(-1);
        assert!(stage.take_highlight());
        assert_eq!((stage.selection(), stage.taken()), (Some(BACK), Some(1)));
        assert!(!stage.take_highlight());
        stage.nudge(1, 0);
        assert_eq!(stage.taken(), None, "it is not the frame of the window any more");
    }

    #[test]
    fn escape_goes_back_one_step_at_a_time() {
        let mut stage = drawing_with(Tool::Arrow);
        drag(&mut stage, (600., 600.), (700., 700.));
        stage.pick_tool(None);
        click(&mut stage, 650., 650., 1);
        assert!(stage.chosen().is_some());
        stage.pick_tool(Some(Tool::Pen));
        stage.press(point(600., 800.), 1);
        assert!(stage.back(), "the stroke");
        assert_eq!(stage.marks().len(), 1);
        assert!(stage.back(), "the tool");
        assert_eq!(stage.style().tool, None);
        assert!(stage.back(), "the selection");
        assert_eq!(stage.selection(), None);
        assert!(!stage.back(), "nothing is left");
    }

    #[test]
    fn marks_can_be_chosen_moved_and_deleted() {
        let mut stage = drawing_with(Tool::Line);
        drag(&mut stage, (600., 600.), (700., 600.));
        drag(&mut stage, (600., 700.), (700., 700.));
        stage.pick_tool(None);
        drag(&mut stage, (650., 700.), (660., 730.));
        let places: Vec<Spot> = stage.marks().iter().map(|shown| shown.mark.start()).collect();
        assert_eq!(places, [point(600., 600.), point(610., 730.)]);
        stage.nudge(5, 0);
        assert_eq!(stage.chosen().unwrap().start(), point(615., 730.));
        stage.pick_ink(3);
        assert_eq!(stage.chosen().unwrap().ink, 3);
        stage.delete_chosen();
        assert_eq!(stage.marks().len(), 1);
        stage.undo();
        assert_eq!(stage.marks()[1].mark.ink, 3);
        stage.undo();
        stage.undo();
        stage.undo();
        assert_eq!(stage.marks()[1].mark.start(), point(600., 700.));
    }

    #[test]
    fn taking_everything_ends_a_stroke() {
        let mut stage = drawing_with(Tool::Arrow);
        stage.press(point(600., 600.), 1);
        stage.pull(point(700., 700.), false);
        stage.take_all();
        assert_eq!((stage.release(), stage.marks().len()), (None, 0));
        assert!(!stage.can_undo());
    }

    #[test]
    fn taking_everything_puts_a_moving_mark_back() {
        let mut stage = drawing_with(Tool::Line);
        drag(&mut stage, (600., 600.), (700., 600.));
        drag(&mut stage, (600., 700.), (700., 700.));
        stage.pick_tool(None);
        stage.press(point(650., 600.), 1);
        stage.pull(point(650., 660.), false);
        stage.take_all();
        stage.release();
        click(&mut stage, 650., 700., 1);
        let places: Vec<Spot> = stage.marks().iter().map(|shown| shown.mark.start()).collect();
        assert_eq!(places, [point(600., 600.), point(600., 700.)], "the click only chooses the other one");
    }

    #[test]
    fn undo_takes_back_only_the_stroke_that_is_on_its_way() {
        let mut stage = drawing_with(Tool::Arrow);
        drag(&mut stage, (600., 600.), (700., 700.));
        stage.press(point(600., 800.), 1);
        stage.pull(point(700., 800.), false);
        stage.undo();
        stage.release();
        assert_eq!(stage.marks().len(), 1);
        stage.undo();
        assert!(stage.marks().is_empty() && !stage.can_undo());
        stage.press(point(600., 800.), 1);
        stage.pull(point(700., 800.), false);
        stage.redo();
        assert_eq!((stage.release(), stage.marks().len()), (None, 1));
    }

    #[test]
    fn a_mark_can_be_deleted_while_it_moves() {
        let mut stage = drawing_with(Tool::Line);
        drag(&mut stage, (600., 600.), (700., 600.));
        drag(&mut stage, (600., 700.), (700., 700.));
        stage.pick_tool(None);
        stage.press(point(650., 600.), 1);
        stage.pull(point(650., 660.), false);
        stage.delete_chosen();
        stage.release();
        let places: Vec<Spot> = stage.marks().iter().map(|shown| shown.mark.start()).collect();
        assert_eq!(places, [point(600., 700.)], "the other one stays where it is");
    }

    #[test]
    fn a_stroke_stays_when_the_next_tool_is_taken_before_its_end() {
        let mut stage = drawing_with(Tool::Arrow);
        stage.press(point(600., 600.), 1);
        stage.pull(point(700., 700.), false);
        stage.pick_tool(Some(Tool::Pen));
        stage.pull(point(800., 700.), false);
        stage.release();
        assert_eq!((stage.marks().len(), stage.can_undo()), (1, true));
        assert_eq!(stage.marks()[0].mark.end(), point(700., 700.));
    }

    #[test]
    fn a_press_starts_anew_when_the_last_one_never_ended() {
        let mut stage = drawing_with(Tool::Arrow);
        stage.press(point(600., 600.), 1);
        stage.pull(point(700., 700.), false);
        // Outside of the selection nothing can start while there is a drawing.
        stage.press(point(10., 10.), 1);
        assert_eq!(stage.marks().len(), 0);
    }

    #[test]
    fn numbers_are_put_down_with_a_click() {
        let mut stage = drawing_with(Tool::Number);
        click(&mut stage, 600., 600., 1);
        click(&mut stage, 700., 700., 1);
        assert_eq!(stage.marks().iter().map(|shown| shown.number).collect::<Vec<_>>(), [1, 2]);
        drag(&mut stage, (700., 700.), (720., 700.));
        assert_eq!(stage.marks().len(), 2, "the dot moves, there is no third one");
        assert_eq!(stage.marks()[1].mark.start(), point(720., 700.));
    }

    #[test]
    fn text_is_written_changed_and_dropped_when_empty() {
        let mut stage = drawing_with(Tool::Text);
        assert_eq!(click(&mut stage, 600., 600., 1), Some(Outcome::Typing));
        stage.edit(|typing| typing.replace(None, "Hello"));
        stage.edit(|typing| typing.replace(None, "\nthere"));
        assert_eq!(stage.marks().len(), 1);
        click(&mut stage, 800., 800., 1);
        assert!(stage.typing().is_none(), "a click beside it ends the text");
        let mark = stage.marks()[0].mark.clone();
        assert_eq!((mark.text.as_str(), mark.start()), ("Hello\nthere", point(600., 590.)));
        assert_eq!(mark.end(), point(650., 630.));

        assert_eq!(click(&mut stage, 610., 600., 1), Some(Outcome::Typing), "a click on it opens it again");
        stage.edit(|typing| {
            while !typing.mark.text.is_empty() {
                typing.delete_back();
            }
        });
        assert!(stage.back());
        assert!(stage.marks().is_empty());
        stage.undo();
        assert_eq!(stage.marks()[0].mark.text, "Hello\nthere");
    }

    fn typing() -> Typing {
        let mark = Mark::new(Tool::Text, Spot::default(), Style::default());
        Typing { mark, index: None, caret: 0, composed: None }
    }

    #[test]
    fn only_the_start_of_a_long_text_is_pasted() {
        let mut typing = self::typing();
        typing.paste("one\r\ntwo\n");
        assert_eq!(typing.mark.text, "one\ntwo\n");
        typing.paste(&"ş\n".repeat(500));
        assert_eq!(typing.mark.text, format!("one\ntwo\n{}", ["ş"; 18].join("\n")));
        typing.paste("the end\nand more");
        assert_eq!(typing.caret_line(), (MOST_LINES - 1, "şthe end"), "there is room in the last line");
        typing.paste(&"ş".repeat(5_000));
        assert_eq!(typing.mark.text.chars().count(), MOST_LETTERS);
        assert_eq!(typing.caret, typing.mark.text.len());
        typing.paste("no room");
        assert_eq!(typing.mark.text.chars().count(), MOST_LETTERS);
    }

    #[test]
    fn the_caret_moves_by_letters() {
        let mut typing = typing();
        typing.replace(None, "Işık\nğ");
        typing.left();
        assert_eq!(typing.caret_line(), (1, ""));
        typing.left();
        typing.home();
        typing.right();
        typing.delete_forward();
        assert_eq!(typing.mark.text, "Iık\nğ");
        typing.end();
        typing.delete_back();
        assert_eq!(typing.mark.text, "Iı\nğ");
        typing.replace(Some(2..99), "x");
        assert_eq!(typing.mark.text, "Ix", "half a letter counts as the whole one");
    }

    #[test]
    fn shift_makes_things_straight() {
        let mut stage = drawing_with(Tool::Marker);
        stage.press(point(600., 600.), 1);
        stage.pull(point(650., 602.), false);
        stage.pull(point(700., 604.), true);
        stage.release();
        let mark = stage.marks()[0].mark.clone();
        assert_eq!(mark.spots.len(), 2);
        assert!((mark.end().y - 600.).abs() < 0.01);
        stage.pick_tool(Some(Tool::Rectangle));
        stage.press(point(600., 600.), 1);
        stage.pull(point(700., 650.), true);
        stage.release();
        assert_eq!(stage.marks()[1].mark.end(), point(700., 700.));
    }
}
