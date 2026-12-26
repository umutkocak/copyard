//! A list of clips for one query, with a cursor and marks.

use std::collections::HashSet;

use copyard_core::{ClipId, Query};
use gpui::{App, Entity, ListAlignment, ListOffset, ListState, px};

use crate::{clip::Item, model::Model};

/// Rows read at a time.
const PAGE: usize = 80;

/// More rows are read when the end of the list is this close.
const AHEAD: usize = 25;

pub struct Feed {
    query: Query,
    items: Vec<Item>,
    /// Newer clips that match and are not loaded. Only when the list began in the middle.
    before: usize,
    /// Clips that match, loaded or not.
    total: usize,
    /// Clips at the start that are usually pasted into the app the list is for.
    usual: usize,
    cursor: usize,
    /// The other end of a range chosen with Shift.
    anchor: usize,
    marked: HashSet<ClipId>,
    list: ListState,
}

impl Default for Feed {
    fn default() -> Self {
        Feed {
            query: Query::default(),
            items: Vec::new(),
            before: 0,
            total: 0,
            usual: 0,
            cursor: 0,
            anchor: 0,
            marked: HashSet::new(),
            list: ListState::new(0, ListAlignment::Top, px(300.)),
        }
    }
}

impl Feed {
    /// The text that is searched for, without filters such as `type:link`.
    pub fn searched(&self) -> &str {
        &self.query.text
    }

    pub fn list(&self) -> &ListState {
        &self.list
    }

    pub fn total(&self) -> usize {
        self.total
    }

    /// How many clips come first because they are usually pasted into the app the list is for.
    /// The others are newest first.
    pub fn usual(&self) -> usize {
        self.usual
    }

    /// Matching clips above the first loaded one.
    pub fn before(&self) -> usize {
        self.before
    }

    /// Clips that are loaded.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn item(&self, index: usize) -> Option<&Item> {
        self.items.get(index)
    }

    pub fn position(&self, id: ClipId) -> Option<usize> {
        self.items.iter().position(|item| item.row.id == id)
    }

    pub fn find(&self, id: ClipId) -> Option<&Item> {
        self.items.iter().find(|item| item.row.id == id)
    }

    pub fn id(&self, index: usize) -> Option<ClipId> {
        self.item(index).map(|item| item.row.id)
    }

    /// Whether the clips are newest first from the start to the end.
    pub fn is_by_day(&self) -> bool {
        self.usual == 0 && self.query.only.is_empty()
    }

    /// Whether this clip is the first one of its day in the list.
    pub fn starts_day(&self, index: usize) -> bool {
        let day = |index: usize| self.item(index).map(|item| item.day);
        index == 0 || day(index) != day(index - 1)
    }

    /// Shows the clips of another query, from the top.
    pub fn show(&mut self, query: Query, model: &Entity<Model>, cx: &mut App) {
        self.query = query;
        self.before = 0;
        self.marked.clear();
        self.read(PAGE, model, cx);
        self.set_cursor(0);
        self.list.reset(self.items.len());
    }

    /// Shows the whole history with the cursor on one clip. What is far above and below it is
    /// read when someone goes there.
    pub fn show_at(&mut self, clip: ClipId, model: &Entity<Model>, cx: &mut App) {
        let place = model.update(cx, |model, cx| model.place(clip, cx)).unwrap_or(0);
        self.query = Query::default();
        self.before = place.saturating_sub(PAGE / 2);
        self.marked.clear();
        self.read(PAGE, model, cx);
        self.set_cursor(self.position(clip).unwrap_or(0));
        self.list.reset(self.items.len());
    }

    /// Scrolls the cursor to the middle, with about this many clips above it.
    pub fn show_in_the_middle(&self, above: usize) {
        let top = ListOffset { item_ix: self.cursor.saturating_sub(above), offset_in_item: px(0.) };
        self.list.scroll_to(top);
    }

    /// Reads the same query again after clips changed. Cursor, marks and scroll position
    /// stay with their clips. With `follow`, a cursor on the newest clip goes on to the next
    /// newest one.
    pub fn refresh(&mut self, follow: bool, model: &Entity<Model>, cx: &mut App) {
        let loaded = self.items.len();
        // New clips push the others down, and the last ones must not fall out of the list.
        let ends_here = self.before + loaded >= self.total;
        let limit = loaded.max(PAGE) + if ends_here { AHEAD } else { 0 };
        self.read_again(self.before, limit, follow, model, cx);
    }

    /// Reads the rows from `before` on. That is not further down than the first loaded one.
    fn read_again(&mut self, before: usize, limit: usize, follow: bool, model: &Entity<Model>, cx: &mut App) {
        let current = self.current().map(|item| item.row.id);
        let top = self.list.logical_scroll_top();
        let first = self.id(top.item_ix);
        // A list that was not scrolled shows what is new.
        let scrolled = self.before > 0 || top.item_ix > 0 || top.offset_in_item > px(0.);
        let above = self.before - before;
        self.before = before;
        self.read(limit, model, cx);

        let place = |id| self.items.iter().position(|item| item.row.id == id);
        let cursor = match current.and_then(place) {
            _ if follow && self.cursor == 0 => 0,
            Some(position) => position,
            // The next clip moves up to the place of one that is gone.
            None => self.cursor + above,
        };
        let first = first.filter(|_| scrolled).and_then(place).unwrap_or(top.item_ix + above);
        self.set_cursor(cursor);
        let ids: HashSet<_> = self.items.iter().map(|item| item.row.id).collect();
        self.marked.retain(|id| ids.contains(id));
        self.list.reset(self.items.len());
        self.list.scroll_to(ListOffset { item_ix: first.min(self.items.len()), ..top });
    }

    fn read(&mut self, limit: usize, model: &Entity<Model>, cx: &mut App) {
        let page = model.update(cx, |model, cx| model.page(&self.query, self.before, limit, cx));
        (self.total, self.usual) = (page.total, page.usual);
        self.items = page.rows.into_iter().map(|row| Item::new(row, &self.query.text)).collect();
    }

    /// Reads more rows when `index` is close to the end of what is loaded.
    pub fn reach(&mut self, index: usize, model: &Entity<Model>, cx: &mut App) {
        let loaded = self.items.len();
        if self.before + loaded >= self.total || index + AHEAD < loaded {
            return;
        }
        let page = model.update(cx, |model, cx| model.page(&self.query, self.before + loaded, PAGE, cx));
        (self.total, self.usual) = (page.total, page.usual);
        let text = &self.query.text;
        self.items.extend(page.rows.into_iter().map(|row| Item::new(row, text)));
        self.list.splice(loaded..loaded, self.items.len() - loaded);
    }

    /// Reads clips above the loaded ones when `index` is close to the first of them. Returns
    /// how many, because every place in the list moves down by that.
    pub fn reach_back(&mut self, index: usize, model: &Entity<Model>, cx: &mut App) -> usize {
        if self.before == 0 || index >= AHEAD {
            return 0;
        }
        let from = self.before.saturating_sub(PAGE);
        let page = model.update(cx, |model, cx| model.page(&self.query, from, self.before - from, cx));
        let read = page.rows.len();
        self.items.splice(0..0, page.rows.into_iter().map(|row| Item::new(row, &self.query.text)));
        (self.before, self.cursor, self.anchor) = (from, self.cursor + read, self.anchor + read);
        self.list.splice(0..0, read);
        read
    }

    /// Reads the last rows. What is between them and the ones that were loaded can be nearly the
    /// whole history, so it is read when someone goes there.
    fn show_end(&mut self, model: &Entity<Model>, cx: &mut App) {
        if self.before + self.items.len() >= self.total {
            return;
        }
        // The two parts of the list for an app are counted from its start.
        self.before = if self.usual > 0 { 0 } else { self.total.saturating_sub(PAGE) };
        self.read(self.total - self.before, model, cx);
        self.list.reset(self.items.len());
    }

    // Cursor and marks

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn current(&self) -> Option<&Item> {
        self.items.get(self.cursor)
    }

    fn set_cursor(&mut self, index: usize) {
        self.cursor = index.min(self.items.len().saturating_sub(1));
        self.anchor = self.cursor;
    }

    /// Puts the cursor on one clip. Marks stay.
    pub fn point(&mut self, index: usize) {
        self.set_cursor(index);
    }

    /// Puts the cursor on one clip and drops all marks.
    pub fn select(&mut self, index: usize) {
        self.marked.clear();
        self.set_cursor(index);
    }

    /// Moves the cursor. With `extend`, everything between here and where Shift was first
    /// pressed gets marked.
    pub fn step(&mut self, by: isize, extend: bool, model: &Entity<Model>, cx: &mut App) {
        match by {
            // The first and the last clip of all, not of those that are loaded.
            isize::MIN if self.before > 0 => self.show(self.query.clone(), model, cx),
            isize::MAX => self.show_end(model, cx),
            _ => {}
        }
        let last = self.items.len().saturating_sub(1);
        let target = self.cursor.saturating_add_signed(by).min(last);
        if extend {
            self.extend_to(target);
        } else {
            self.select(target);
        }
        self.reach(target, model, cx);
        self.list.scroll_to_reveal_item(self.cursor);
    }

    pub fn extend_to(&mut self, index: usize) {
        self.cursor = index.min(self.items.len().saturating_sub(1));
        let (from, to) = (self.anchor.min(self.cursor), self.anchor.max(self.cursor));
        self.marked = self.items.iter().take(to + 1).skip(from).map(|item| item.row.id).collect();
    }

    /// Adds a clip to the marked ones or removes it.
    pub fn toggle_mark(&mut self, index: usize) {
        if self.marked.is_empty()
            && let Some(current) = self.current()
        {
            self.marked.insert(current.row.id);
        }
        let Some(id) = self.id(index) else { return };
        if !self.marked.remove(&id) {
            self.marked.insert(id);
        }
        self.set_cursor(index);
    }

    /// Marks every clip of the list, also those that are not loaded yet. Returns how many of
    /// these are above the others, like [`reach_back`](Self::reach_back).
    pub fn mark_all(&mut self, model: &Entity<Model>, cx: &mut App) -> usize {
        let above = self.before;
        if self.items.len() < self.total {
            self.read_again(0, self.total, false, model, cx);
        }
        self.marked = self.items.iter().map(|item| item.row.id).collect();
        above
    }

    pub fn clear_marks(&mut self) {
        self.marked.clear();
        self.anchor = self.cursor;
    }

    pub fn is_marked(&self, id: ClipId) -> bool {
        self.marked.len() > 1 && self.marked.contains(&id)
    }

    pub fn has_marks(&self) -> bool {
        self.marked.len() > 1
    }

    /// The clips an action is for: the marked ones in list order, or the one under the
    /// cursor.
    pub fn targets(&self) -> Vec<ClipId> {
        if self.has_marks() {
            let ids = self.items.iter().map(|item| item.row.id);
            return ids.filter(|id| self.marked.contains(id)).collect();
        }
        self.current().map(|item| item.row.id).into_iter().collect()
    }

    /// The first row that is fully or partly visible, for numbering rows on screen.
    pub fn first_visible(&self) -> usize {
        self.list.logical_scroll_top().item_ix
    }
}
