//! Several things in a row, pasted one after another in the same order: copies that are
//! collected on the way, clips from the history, or the parts of one clip.

use copyard_core::{ClipId, split::Split};
use gpui::SharedString;

/// One thing to paste.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Clip(ClipId),
    /// A part of a clip. An empty one stands for an empty cell of a table.
    Part(ClipId, SharedString),
    /// What the user copied while the stack was waiting. It is on the clipboard already, and
    /// nothing is known about it when it must not be recorded.
    Fresh(Option<ClipId>),
}

/// The key that is pressed after every paste, to get to the next field or line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Then {
    #[default]
    Nothing,
    Tab,
    Enter,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stack {
    entries: Vec<Entry>,
    /// The entry to paste next, or an empty one before it.
    at: usize,
    /// New copies are added at the end until the first one is pasted.
    collects: bool,
    /// Recording was paused until the stack began to wait for copies.
    ended_pause: bool,
    /// The paste keys are free, because nobody used the stack for a while.
    sleeps: bool,
    then: Then,
}

impl Stack {
    /// Waits for copies.
    pub fn collecting() -> Stack {
        Stack { collects: true, ..Stack::default() }
    }

    /// The same when recording had to begin again for it.
    pub fn after_pause() -> Stack {
        Stack { ended_pause: true, ..Stack::collecting() }
    }

    /// A finished collection, ready to paste.
    pub fn of(entries: Vec<Entry>) -> Stack {
        Stack { entries, ..Stack::default() }
    }

    /// The parts of one clip.
    pub fn of_parts(clip: ClipId, split: Split) -> Stack {
        Stack::of(split.parts.into_iter().map(|part| Entry::Part(clip, part.into())).collect())
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn is_collecting(&self) -> bool {
        self.collects
    }

    /// There are no more copies to come.
    pub fn stop_collecting(&mut self) {
        self.collects = false;
    }

    pub fn has_ended_pause(&self) -> bool {
        self.ended_pause
    }

    /// Whether something was pasted from it, or left out.
    pub fn has_begun(&self) -> bool {
        self.at > 0
    }

    pub fn is_sleeping(&self) -> bool {
        self.sleeps
    }

    pub fn set_sleeping(&mut self, sleeps: bool) {
        self.sleeps = sleeps;
    }

    pub fn then(&self) -> Then {
        self.then
    }

    pub fn set_then(&mut self, then: Then) {
        self.then = then;
    }

    /// Whether there is something to paste. Whoever goes on with the Tab key also has to pass
    /// the fields of empty cells.
    fn counts(&self, entry: &Entry) -> bool {
        self.then == Then::Tab || !matches!(entry, Entry::Part(_, text) if text.is_empty())
    }

    /// What is left to paste, with its place in the stack.
    pub fn waiting(&self) -> impl Iterator<Item = (usize, &Entry)> {
        self.entries.iter().enumerate().skip(self.at).filter(|(_, entry)| self.counts(entry))
    }

    pub fn left(&self) -> usize {
        self.waiting().count()
    }

    pub fn is_done(&self) -> bool {
        !self.is_empty() && self.left() == 0
    }

    pub fn next(&self) -> Option<&Entry> {
        self.waiting().next().map(|(_, entry)| entry)
    }

    pub fn advance(&mut self) -> Option<Entry> {
        let (index, entry) = self.waiting().next()?;
        let entry = entry.clone();
        self.collects = false;
        self.at = index + 1;
        // It leaves the clipboard with the next paste. Then only its clip is there to go back to.
        if let Entry::Fresh(clip) = entry {
            match clip {
                Some(clip) => self.entries[index] = Entry::Clip(clip),
                None => {
                    self.entries.remove(index);
                    self.at = index;
                }
            }
        }
        Some(entry)
    }

    fn before(&self) -> Option<usize> {
        (0..self.at).rev().find(|index| self.counts(&self.entries[*index]))
    }

    pub fn can_go_back(&self) -> bool {
        self.before().is_some()
    }

    /// The one before is pasted once more.
    pub fn go_back(&mut self) {
        if let Some(index) = self.before() {
            self.go_to(index);
        }
    }

    /// Goes on from here. What lies between is left out.
    pub fn go_to(&mut self, index: usize) {
        self.at = index.min(self.entries.len());
        (self.collects, self.sleeps) = (false, false);
    }

    /// Takes a new copy. While the stack collects, it is the last one; the same thing twice in
    /// a row is there once. Later it is the next one to paste, because whoever copies something
    /// in between wants to paste that. `None` when it must not be recorded.
    pub fn take(&mut self, clip: Option<ClipId>) {
        if self.sleeps {
            return;
        }
        if self.collects {
            let last = self.entries.last();
            if let Some(clip) = clip.map(Entry::Clip).filter(|clip| last != Some(clip)) {
                self.entries.push(clip);
            }
            return;
        }
        // The clipboard holds only one thing.
        match self.entries.get_mut(self.at) {
            Some(fresh @ Entry::Fresh(_)) => *fresh = Entry::Fresh(clip),
            _ => self.entries.insert(self.at, Entry::Fresh(clip)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clips(ids: &[i64]) -> Vec<Entry> {
        ids.iter().map(|id| Entry::Clip(ClipId(*id))).collect()
    }

    fn parts(texts: &[&'static str]) -> Stack {
        Stack::of(texts.iter().map(|text| Entry::Part(ClipId(1), (*text).into())).collect())
    }

    fn part(text: &'static str) -> Option<Entry> {
        Some(Entry::Part(ClipId(1), text.into()))
    }

    #[test]
    fn pastes_in_the_order_of_copying() {
        let mut stack = Stack::collecting();
        for id in [3, 1, 1, 2] {
            stack.take(Some(ClipId(id)));
        }
        assert_eq!(stack.left(), 3);
        assert!(stack.is_collecting());
        assert_eq!(stack.advance(), Some(Entry::Clip(ClipId(3))));
        assert!(!stack.is_collecting());
        assert_eq!((stack.advance(), stack.left()), (Some(Entry::Clip(ClipId(1))), 1));
        assert!(!stack.is_done());
        assert_eq!(stack.advance(), Some(Entry::Clip(ClipId(2))));
        assert!(stack.is_done());
        assert_eq!(stack.advance(), None);
    }

    #[test]
    fn an_empty_stack_is_not_done() {
        assert!(!Stack::collecting().is_done());
    }

    #[test]
    fn a_finished_collection_takes_a_new_copy_only_as_the_next_one() {
        let mut stack = Stack::of(clips(&[1, 2]));
        assert!(!stack.is_collecting());
        stack.take(Some(ClipId(8)));
        // Only the last copy is on the clipboard.
        stack.take(Some(ClipId(9)));
        assert_eq!((stack.left(), stack.advance()), (3, Some(Entry::Fresh(Some(ClipId(9))))));
        assert_eq!(stack.advance(), Some(Entry::Clip(ClipId(1))));
        stack.go_back();
        stack.go_back();
        assert_eq!(stack.advance(), Some(Entry::Clip(ClipId(9))), "it is a clip like the others now");
    }

    #[test]
    fn a_password_is_pasted_and_forgotten() {
        let mut stack = Stack::of(clips(&[1, 2]));
        assert_eq!(stack.advance(), Some(Entry::Clip(ClipId(1))));
        stack.take(None);
        assert_eq!(stack.advance(), Some(Entry::Fresh(None)));
        stack.go_back();
        assert_eq!(stack.advance(), Some(Entry::Clip(ClipId(1))));
        assert_eq!((stack.advance(), stack.is_done()), (Some(Entry::Clip(ClipId(2))), true));
        let mut collecting = Stack::collecting();
        collecting.take(None);
        assert!(collecting.is_empty());
    }

    #[test]
    fn the_tab_key_also_passes_empty_cells() {
        let mut stack = parts(&["Ada", "", "London"]);
        assert_eq!((stack.left(), stack.advance()), (2, part("Ada")));
        assert_eq!(stack.next().cloned(), part("London"));
        stack.set_then(Then::Tab);
        assert_eq!((stack.left(), stack.advance(), stack.advance()), (2, part(""), part("London")));
        assert!(stack.is_done());
    }

    #[test]
    fn it_goes_back_and_ahead() {
        let mut stack = parts(&["a", "", "b", "c"]);
        assert!(!stack.can_go_back());
        stack.advance();
        stack.advance();
        stack.go_back();
        assert_eq!(stack.next().cloned(), part("b"));
        stack.go_back();
        assert_eq!(stack.next().cloned(), part("a"), "the empty cell is no step of its own");
        assert!(!stack.can_go_back());
        stack.go_to(3);
        assert_eq!((stack.advance(), stack.is_done()), (part("c"), true));
    }

    #[test]
    fn a_sleeping_stack_takes_nothing_until_it_goes_on() {
        let mut stack = parts(&["a", "b"]);
        stack.set_sleeping(true);
        stack.take(Some(ClipId(5)));
        assert_eq!(stack.left(), 2);
        stack.go_to(1);
        assert!(!stack.is_sleeping());
        assert_eq!(stack.next().cloned(), part("b"));
    }
}
