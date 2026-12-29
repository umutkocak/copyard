//! The compact view: a menu with one line for every clip. Folders open beside it, and the
//! digits paste.

use std::time::Duration;

use copyard_core::{ClipId, search, settings::PanelView, t};
use gpui::{
    AnyElement, App, AsyncApp, Bounds, ClickEvent, Context, Div, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, ParentElement, Pixels, Point, ScrollEvent, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Task, WeakEntity, Window, div, point, prelude::FluentBuilder, px,
    size,
};

use super::{
    Moved, Panel, Pointer,
    flyout::Flyout,
    layout::{BANNER, FLYOUT, FLYOUT_GAP, MARGIN, MENU, Side},
    spot::Spot,
};
use crate::{
    clip::{Emphasis, LINE_HEIGHT, Line, actions::Act, words::thousands},
    groups,
    request::Form,
    theme::Theme,
    ui::{Icon, IconButton, column, is_second, motion::now, row},
};

/// The search field, the thin lines with their margins, and the space at the bottom.
const SEARCH: f32 = 46.;
pub(super) const RULE: f32 = 13.;
const BOTTOM: f32 = 6.;

/// The corners of a row.
pub(super) const ENTRY_RADIUS: f32 = 9.;

/// Clips on screen. While the list is at its top, there is one for every digit.
const CLIPS: usize = 9;

/// Places below the clips, and folders below what a search found.
const PLACES: usize = 6;
const FOUND_FOLDERS: usize = 3;

/// Leaves room for what opens beside a short menu.
const MIN_HEIGHT: f32 = 480.;

/// The pointer has to rest this long on a folder until it opens. While something is open
/// already it takes longer, so the pointer can cross other rows on its way there.
const OPEN_AFTER: Duration = Duration::from_millis(130);
const CHANGE_AFTER: Duration = Duration::from_millis(220);

/// What can be chosen below the clips.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Entry {
    Place(Spot),
    MoreFolders,
    PasteAs,
}

/// Where the keyboard is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum At {
    /// On the clip under the cursor of the list.
    #[default]
    Clips,
    Entry(Entry),
    /// In what opened beside the menu.
    Flyout,
}

pub(super) struct Menu {
    pub at: At,
    /// The first clip on screen.
    top: usize,
    turned: f32,
    pub flyout: Option<Flyout>,
    /// Changes what is open once the pointer has rested.
    pub pending: Option<Task<()>>,
    /// Digits go into the search field instead of pasting.
    typing: bool,
    /// The most the menu has needed since it opened. The window keeps it, so nothing jumps
    /// while searching.
    height: f32,
}

impl Default for Menu {
    fn default() -> Self {
        Menu {
            at: At::Clips,
            top: 0,
            turned: 0.,
            flyout: None,
            pending: None,
            typing: false,
            height: MIN_HEIGHT,
        }
    }
}

impl Menu {
    pub fn height(&self) -> f32 {
        self.height
    }

    /// The first clip on screen.
    pub fn top(&self) -> usize {
        self.top
    }

    /// Whether the details of the chosen clip are open and follow the cursor of the list.
    pub fn previews_the_list(&self) -> bool {
        self.flyout.as_ref().is_some_and(|flyout| flyout.is_preview() && flyout.under.is_none())
    }

    pub fn shows_details(&self) -> bool {
        self.flyout.as_ref().is_some_and(Flyout::is_preview)
    }

    pub fn takes_digits(&self) -> bool {
        self.typing
    }
}

/// How a row looks that is not a clip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Rest {
    Quiet,
    /// Something of it is open beside the menu, and the keyboard is there.
    Open,
    Selected,
}

impl Rest {
    pub fn paint(self, line: Div, theme: &Theme) -> Div {
        line.w_full().h(px(LINE_HEIGHT)).pl(px(8.)).pr(px(9.)).gap(px(9.)).rounded(px(ENTRY_RADIUS)).map(
            |line| match self {
                Rest::Quiet => line,
                Rest::Open => line.bg(theme.chip).shadow_sm(),
                Rest::Selected => line.bg(theme.accent).text_color(theme.on_accent),
            },
        )
    }
}

impl Panel {
    /// What is listed below the clips, "Paste as" last.
    fn entries(&self, cx: &App) -> Vec<Entry> {
        let model = self.model.read(cx);
        let mut entries = Vec::new();
        if self.is_searching(cx) {
            // With filters such as `type:link` alone there is no name to look for.
            let words = search::fold_without_marks(self.feed.searched());
            let found = model.groups().iter().filter(|group| {
                let name = search::fold_without_marks(&group.name);
                !words.trim().is_empty() && words.split_whitespace().all(|word| name.contains(word))
            });
            entries.extend(found.take(FOUND_FOLDERS).map(|group| Entry::Place(Spot::Folder(group.id))));
            entries.push(Entry::PasteAs);
            return entries;
        }
        if model.counts().pinned > 0 {
            entries.push(Entry::Place(Spot::Pinned));
        }
        entries.extend(self.for_front().map(Entry::Place));
        let room = PLACES - entries.len();
        let folders: Vec<_> = groups::inside(None, model.groups()).map(|group| group.id).collect();
        let more = folders.len() > room;
        let shown = if more { room - 1 } else { room };
        entries.extend(folders.into_iter().take(shown).map(|group| Entry::Place(Spot::Folder(group))));
        if more {
            entries.push(Entry::MoreFolders);
        }
        entries.push(Entry::PasteAs);
        entries
    }

    // Geometry

    /// The height of everything except the clips.
    fn fixed_height(&self, cx: &App) -> f32 {
        let places = self.entries(cx).len() - 1;
        let places = if places > 0 { RULE + places as f32 * LINE_HEIGHT } else { 0. };
        2. + self.clips_top(cx) - 1. + places + RULE + LINE_HEIGHT + BOTTOM
    }

    /// The height of the menu with what it shows now.
    fn needed_height(&self, cx: &App) -> f32 {
        self.fixed_height(cx) + self.shown_rows(cx) as f32 * LINE_HEIGHT
    }

    /// Where the first clip begins, measured from the top of the menu.
    fn clips_top(&self, cx: &App) -> f32 {
        let banner = if self.has_banner(cx) { BANNER + 6. } else { 0. };
        1. + SEARCH + banner + self.answers_height()
    }

    /// Clips that fit into the menu.
    fn clip_rows(&self, cx: &App) -> usize {
        let room = self.place.map_or(MENU.1, |place| place.room().1.min(MENU.1));
        ((room - self.fixed_height(cx)) / LINE_HEIGHT).floor().clamp(3., CLIPS as f32) as usize
    }

    /// The rows the clips take up. An empty list still has one, to say so.
    fn shown_rows(&self, cx: &App) -> usize {
        self.feed.len().clamp(1, self.clip_rows(cx))
    }

    /// Where an entry begins, measured from the top of the menu.
    pub(super) fn entry_top(&self, entry: Entry, cx: &App) -> f32 {
        let entries = self.entries(cx);
        let index = entries.iter().position(|other| *other == entry).unwrap_or(0);
        let rules = if entry == Entry::PasteAs && entries.len() > 1 { 2. } else { 1. };
        let rows = self.shown_rows(cx) + index;
        self.clips_top(cx) + rows as f32 * LINE_HEIGHT + rules * RULE
    }

    /// The left edges of the menu and of what is beside it, in the window.
    fn columns(&self) -> (f32, f32) {
        match self.flyout_side() {
            Side::Left => (MARGIN + FLYOUT + FLYOUT_GAP, MARGIN),
            Side::Right => (MARGIN, MARGIN + MENU.0 + FLYOUT_GAP),
        }
    }

    /// Where the row of a clip is in the window, if it is on screen.
    pub(super) fn line_bounds(&self, index: usize, cx: &App) -> Option<Bounds<Pixels>> {
        let row = index.checked_sub(self.menu.top).filter(|row| *row < self.shown_rows(cx))?;
        let top = MARGIN + self.clips_top(cx) + row as f32 * LINE_HEIGHT;
        Some(Bounds::new(point(px(self.columns().0), px(top)), size(px(MENU.0), px(LINE_HEIGHT))))
    }

    /// The place below the row the keyboard is on, for menus.
    pub(super) fn beside_line(&self, cx: &App) -> Point<Pixels> {
        let (menu, beside) = self.columns();
        let (x, top) = match (self.menu.at, &self.menu.flyout) {
            (At::Entry(entry), _) => (menu, self.entry_top(entry, cx)),
            (At::Flyout, Some(flyout)) => {
                let entry = flyout.of.map_or(0., |entry| self.entry_top(entry, cx));
                (beside, entry + Panel::flyout_row(flyout))
            }
            _ => {
                let row = self.feed.cursor().saturating_sub(self.menu.top);
                (menu, self.clips_top(cx) + row as f32 * LINE_HEIGHT)
            }
        };
        Point::new(px(x + 60.), px(MARGIN + top + LINE_HEIGHT + 2.))
    }

    pub(super) fn flyout_side(&self) -> Side {
        self.place.map_or(Side::Right, |place| place.compact(self.menu.height).1)
    }

    /// Makes room when the menu needs more than before, and keeps the cursor on screen.
    pub(super) fn fit_menu(&mut self, cx: &mut Context<Self>) {
        if self.view != PanelView::Compact {
            return;
        }
        self.reveal_cursor(cx);
        let needed = self.needed_height(cx);
        if needed > self.menu.height {
            self.menu.height = needed;
            cx.emit(Moved);
        }
    }

    fn reveal_cursor(&mut self, cx: &App) {
        let (rows, cursor) = (self.clip_rows(cx), self.feed.cursor());
        let top = self.menu.top.min(cursor).max((cursor + 1).saturating_sub(rows));
        self.menu.top = top.min(self.feed.len().saturating_sub(rows));
    }

    /// Puts the cursor into the middle of the clips on screen.
    pub(super) fn menu_to_middle(&mut self, cx: &App) {
        self.menu.top = self.feed.cursor().saturating_sub(self.clip_rows(cx) / 2);
    }

    /// Whether the keyboard is in the list, not below or beside it.
    pub(super) fn is_on_clips(&self) -> bool {
        self.view == PanelView::Hybrid || self.menu.at == At::Clips
    }

    /// Reads clips above the first loaded one when `index` comes close to it.
    pub(super) fn reach_back(&mut self, index: usize, cx: &mut Context<Self>) {
        self.menu.top += self.feed.reach_back(index, &self.model, cx);
    }

    pub(super) fn mark_all(&mut self, cx: &mut Context<Self>) {
        self.menu.top += self.feed.mark_all(&self.model, cx);
        cx.notify();
    }

    // Following changes

    /// After another search: back to the first clip.
    pub(super) fn restart_menu(&mut self, cx: &mut Context<Self>) {
        self.menu.at = At::Clips;
        self.menu.top = 0;
        self.menu.pending = None;
        if !self.menu.previews_the_list() {
            self.menu.flyout = None;
        }
        self.fit_menu(cx);
    }

    /// After clips or folders changed.
    pub(super) fn refresh_menu(&mut self, cx: &mut Context<Self>) {
        if self.view != PanelView::Compact {
            return;
        }
        let gone = self.menu.flyout.as_mut().is_some_and(|flyout| !flyout.refresh(&self.model, cx));
        if gone {
            self.menu.flyout = None;
        }
        // The details of a clip in a folder follow the list they came from.
        if self.menu.shows_details() && !self.menu.previews_the_list() {
            match self.menu.flyout.as_ref().and_then(Flyout::clip) {
                Some(clip) => self.detail.update(cx, |detail, cx| detail.show(Some(clip), cx)),
                None => {
                    self.leave_flyout(cx);
                }
            }
        }
        let entries = self.entries(cx);
        let lost = match self.menu.at {
            At::Clips => false,
            At::Entry(entry) => !entries.contains(&entry),
            At::Flyout => gone,
        };
        if lost {
            self.menu.at = At::Clips;
        }
        self.fit_menu(cx);
    }

    // The keyboard

    /// Lets digits be typed instead of pasting. The user clicked into the search field.
    pub(super) fn type_digits(&mut self, cx: &mut Context<Self>) {
        self.menu.typing = true;
        cx.notify();
    }

    /// Whether the numbers next to the clips do something right now.
    pub(super) fn shows_digits(&self, cx: &App) -> bool {
        self.numbers || (!self.menu.typing && self.is_search_empty(cx))
    }

    fn go_to(&mut self, at: At, cx: &mut Context<Self>) {
        self.menu.at = at;
        self.menu.pending = None;
        let of = self.menu.flyout.as_ref().and_then(|flyout| flyout.of);
        if of.is_some_and(|entry| at != At::Entry(entry)) {
            self.menu.flyout = None;
        }
        cx.notify();
    }

    pub(super) fn step_menu(&mut self, by: isize, extend: bool, cx: &mut Context<Self>) {
        self.menu.pending = None;
        match self.menu.at {
            At::Flyout => self.step_flyout(by, cx),
            At::Clips => self.step_clips(by, extend, cx),
            At::Entry(entry) => self.step_entries(entry, by, cx),
        }
        cx.notify();
    }

    fn step_clips(&mut self, by: isize, extend: bool, cx: &mut Context<Self>) {
        let cursor = self.feed.cursor();
        let at_end = match by {
            1 => self.feed.before() + cursor + 1 >= self.feed.total(),
            -1 => cursor == 0,
            _ => false,
        };
        if at_end && !extend {
            let entries = self.entries(cx);
            let entry = if by > 0 { entries.first() } else { entries.last() };
            if let Some(entry) = entry {
                self.go_to(At::Entry(*entry), cx);
            }
            return;
        }
        self.feed.step(by, extend, &self.model, cx);
        self.reveal_cursor(cx);
        self.go_to(At::Clips, cx);
    }

    fn step_entries(&mut self, entry: Entry, by: isize, cx: &mut Context<Self>) {
        let entries = self.entries(cx);
        let here = entries.iter().position(|other| *other == entry).unwrap_or(0) as isize;
        let next = here.saturating_add(by);
        let first_clip = by == isize::MIN || (by == 1 && next == entries.len() as isize);
        if first_clip {
            self.feed.step(isize::MIN, false, &self.model, cx);
            self.reveal_cursor(cx);
            self.go_to(At::Clips, cx);
        } else if next < 0 {
            self.go_to(At::Clips, cx);
        } else {
            let next = (next as usize).min(entries.len() - 1);
            self.go_to(At::Entry(entries[next]), cx);
        }
    }

    /// Tab: from the clips to what is below them and back.
    pub(super) fn jump(&mut self, by: isize, cx: &mut Context<Self>) {
        let entries = self.entries(cx);
        let at = match (self.menu.at, by > 0) {
            (At::Clips, true) => At::Entry(entries[0]),
            (At::Clips, false) => At::Entry(entries[entries.len() - 1]),
            _ => At::Clips,
        };
        self.go_to(at, cx);
    }

    /// The right arrow key: opens what is beside a row and goes there.
    pub(super) fn go_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.menu.at {
            At::Clips => {
                if !self.menu.previews_the_list() {
                    self.toggle_preview(cx);
                }
            }
            At::Entry(entry) => {
                self.open_flyout(entry, cx);
                self.menu.at = At::Flyout;
                cx.notify();
            }
            At::Flyout => {
                let on_clip = self.menu.flyout.as_ref().is_none_or(|flyout| flyout.clip().is_some());
                if !on_clip {
                    self.choose_pick(window, cx);
                }
            }
        }
    }

    /// The left arrow key and Escape: closes what is beside the menu, one after the other.
    /// Returns whether there was something.
    pub(super) fn leave_flyout(&mut self, cx: &mut Context<Self>) -> bool {
        self.menu.pending = None;
        let Some(flyout) = self.menu.flyout.take() else { return false };
        if flyout.is_preview() {
            self.detail.update(cx, |detail, cx| detail.release(cx));
        }
        if let Some(under) = flyout.under {
            self.menu.flyout = Some(*under);
        } else if self.menu.at == At::Flyout {
            self.menu.at = flyout.of.map_or(At::Clips, At::Entry);
        }
        cx.notify();
        true
    }

    /// The space bar: the details of the clip the keyboard is on.
    pub(super) fn toggle_preview(&mut self, cx: &mut Context<Self>) {
        self.menu.pending = None;
        let previews = self.menu.flyout.as_ref().is_some_and(Flyout::is_preview);
        match self.menu.at {
            _ if previews => {
                self.leave_flyout(cx);
            }
            At::Flyout => self.preview_inside(cx),
            At::Entry(entry) => {
                self.open_flyout(entry, cx);
                self.menu.at = At::Flyout;
            }
            At::Clips => {
                self.menu.flyout = Some(Flyout::preview());
                self.cursor_moved(cx);
            }
        }
        cx.notify();
    }

    /// Opens the details of a clip, to edit it there.
    pub(super) fn show_preview(&mut self, clip: ClipId, cx: &mut Context<Self>) {
        if self.menu.shows_details() {
            return;
        }
        if self.menu.at == At::Flyout && self.menu_targets() == [clip] {
            return self.preview_inside(cx);
        }
        self.go_to(At::Clips, cx);
        self.menu.flyout = Some(Flyout::preview());
    }

    /// The clips an action is for.
    pub(super) fn menu_targets(&self) -> Vec<ClipId> {
        match self.menu.at {
            At::Clips | At::Entry(Entry::PasteAs) => self.feed.targets(),
            At::Entry(_) => Vec::new(),
            At::Flyout => self.menu.flyout.as_ref().and_then(Flyout::clip).into_iter().collect(),
        }
    }

    /// Opens what the keyboard is on. Returns `false` on a clip, which is there to be pasted.
    pub(super) fn enter_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match self.menu.at {
            At::Clips => false,
            At::Entry(_) => {
                self.go_in(window, cx);
                true
            }
            At::Flyout => self.choose_pick(window, cx),
        }
    }

    /// The clip next to this digit. The digits stay with the first clips of the list, and one
    /// that is out of sight pastes nothing.
    pub(super) fn numbered_clip(&self, number: usize, cx: &App) -> Option<ClipId> {
        let index = number.checked_sub(1)?;
        match (self.menu.at, &self.menu.flyout) {
            (At::Flyout, Some(flyout)) => flyout.numbered(index),
            _ => {
                let index = index.checked_sub(self.feed.before())?;
                let in_sight = self.menu.top..self.menu.top + self.clip_rows(cx);
                in_sight.contains(&index).then(|| self.feed.id(index))?
            }
        }
    }

    // The mouse

    /// An open menu or editor keeps the row it belongs to. And a pointer that only lies where
    /// the menu opened chooses nothing.
    pub(super) fn ignores_pointer(&self, cx: &App) -> bool {
        self.pointer != Pointer::Moved
            || self.overlay.is_some()
            || self.detail.read(cx).is_editing()
            || cx.has_active_drag()
    }

    fn later(
        &mut self,
        after: Duration,
        then: impl FnOnce(&mut Panel, &mut Context<Panel>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.menu.pending = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(after).await;
            let _ = this.update(cx, |this, cx| {
                this.menu.pending = None;
                then(this, cx);
                cx.notify();
            });
        }));
    }

    fn hover_clip(&mut self, index: usize, cx: &mut Context<Self>) {
        if self.ignores_pointer(cx) || (self.menu.at == At::Clips && self.feed.cursor() == index) {
            return;
        }
        self.menu.at = At::Clips;
        self.feed.point(index);
        if self.menu.flyout.is_some() {
            self.later(
                CHANGE_AFTER,
                |this, cx| {
                    this.go_to(At::Clips, cx);
                    this.cursor_moved(cx);
                },
                cx,
            );
        }
        cx.notify();
    }

    fn hover_entry(&mut self, entry: Entry, cx: &mut Context<Self>) {
        if self.ignores_pointer(cx) || self.menu.at == At::Entry(entry) {
            return;
        }
        self.menu.at = At::Entry(entry);
        let after = if self.menu.flyout.is_some() { CHANGE_AFTER } else { OPEN_AFTER };
        self.later(after, move |this, cx| this.open_flyout(entry, cx), cx);
        cx.notify();
    }

    /// The pointer arrived beside the menu. What it crossed on the way does not count.
    pub(super) fn reach_flyout(&mut self, cx: &mut Context<Self>) {
        self.menu.pending = None;
        if self.menu.previews_the_list()
            && let Some(clip) = self.detail.read(cx).clip()
            && let Some(index) = (0..self.feed.len()).find(|index| self.feed.id(*index) == Some(clip))
        {
            self.menu.at = At::Clips;
            self.feed.point(index);
        }
        cx.notify();
    }

    fn turn_clips(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let rows = whole_rows(&mut self.menu.turned, event);
        if rows == 0 || self.ignores_pointer(cx) {
            return;
        }
        self.reach_back(self.menu.top, cx);
        let (before, visible) = (self.menu.top, self.clip_rows(cx));
        let wanted = before.saturating_add_signed(rows);
        self.feed.reach(wanted + visible, &self.model, cx);
        self.menu.top = wanted.min(self.feed.len().saturating_sub(visible));
        // The cursor stays below the pointer.
        let cursor = self.feed.cursor() + self.menu.top - before.min(self.feed.cursor() + self.menu.top);
        self.feed.point(cursor);
        self.cursor_moved(cx);
    }

    // Drawing

    pub(super) fn compact(
        &mut self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let top = self.menu.flyout.as_ref().map(|flyout| self.flyout_top(flyout, cx));
        self.motion.follow_flyout(top, !cx.reduce_motion(), now());
        let menu = self.menu_pane(theme, window, cx);
        // On the left the room is always there, so the menu stays where it is.
        let flyout = self.flyout_column(theme, window, cx);
        let (first, second) = match self.flyout_side() {
            Side::Left => (flyout, menu),
            Side::Right => (menu, flyout),
        };
        div()
            .flex()
            .flex_none()
            .items_start()
            .gap(px(FLYOUT_GAP))
            .child(first)
            .child(second)
            .into_any_element()
    }

    fn menu_pane(&self, theme: &Theme, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let mut entries = self.entries(cx);
        let paste_as = entries.pop().unwrap_or(Entry::PasteAs);
        let entries: Vec<_> = entries.into_iter().map(|entry| self.entry(entry, theme, window, cx)).collect();
        let banner = self.banner(theme, cx).map(|banner| banner.mx(px(6.)).mb(px(6.)));
        let chips = self.filter_chips(theme, window, cx).map(|chips| chips.mx(px(10.)));
        let answer = self.answer(theme, cx);
        let answer = answer.map(|answer| div().flex_none().mx(px(6.)).mb(px(6.)).child(answer));
        let last = match self.notice_line(theme, cx) {
            Some(notice) => notice.into_any_element(),
            None => self.entry(paste_as, theme, window, cx).into_any_element(),
        };
        let content = column()
            .flex_none()
            .pb(px(BOTTOM))
            .child(self.menu_header(theme, window, cx))
            .children(banner)
            .children(chips)
            .children(answer)
            .child(self.clip_lines(theme, cx))
            .when(!entries.is_empty(), |menu| {
                menu.child(rule(theme)).child(div().px(px(6.)).children(entries))
            })
            .child(rule(theme))
            .child(div().px(px(6.)).child(last));
        // It unrolls from the search field down.
        let open = self.motion.roll.value(now());
        let height = self.needed_height(cx) * open;
        self.surface(16., theme)
            .flex_none()
            .w(px(MENU.0))
            .when(open < 1., |menu| menu.max_h(px(height)))
            .child(content)
    }

    fn menu_header(&self, theme: &Theme, window: &mut Window, cx: &mut Context<Self>) -> Div {
        row()
            .flex_none()
            .h(px(SEARCH))
            .pl(px(15.))
            .pr(px(8.))
            .gap(px(1.))
            .child(self.search_field(14., theme, window, cx))
            .children(self.clear_button(cx))
            .child(
                IconButton::new("view", Icon::Sidebar, t!("Folders and details"))
                    .about(t!("The large panel, with a preview of every clip."))
                    .keys("secondary-b")
                    .on_click(cx.listener(|this, _, window, cx| this.switch_view(window, cx))),
            )
            .child(IconButton::new("more", Icon::More, t!("More")).on_click(cx.listener(
                |this, event: &ClickEvent, window, cx| this.show_more(event.position(), window, cx),
            )))
    }

    fn clip_lines(&self, theme: &Theme, cx: &mut Context<Self>) -> Stateful<Div> {
        let (top, rows) = (self.menu.top, self.shown_rows(cx));
        let area = div().id("clips").relative().flex_none().overflow_hidden().px(px(6.));
        if self.feed.is_empty() {
            let text = match self.missed(cx) {
                Some(missed) => t!("Nothing found. {more}", more = missed).into(),
                None if self.is_searching(cx) => SharedString::from(t!("Nothing found")),
                None => t!("Copy something and it shows up here").into(),
            };
            let line = row().h(px(LINE_HEIGHT)).px(px(9.)).text_color(theme.ink3);
            return area.child(line.child(div().min_w_0().truncate().child(text)));
        }
        let lines: Vec<_> = (top..top + rows).filter_map(|index| self.clip_line(index, cx)).collect();
        area.children(lines)
            .children(thumb(self.feed.before() + top, rows, self.feed.total(), theme))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| this.turn_clips(event, cx)))
    }

    fn clip_line(&self, index: usize, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let item = self.feed.item(index)?;
        let id = item.row.id;
        let (current, marked) = (index == self.feed.cursor(), self.feed.is_marked(id));
        let for_paste_as = self.menu.at == At::Entry(Entry::PasteAs)
            || self.menu.flyout.as_ref().is_some_and(|flyout| flyout.of == Some(Entry::PasteAs));
        let emphasis = match (current, self.menu.at == At::Clips) {
            (true, true) => Emphasis::Selected,
            _ if marked => Emphasis::Marked,
            (true, false) if for_paste_as => Emphasis::Held,
            _ => Emphasis::None,
        };
        let number = self.feed.before() + index + 1;
        let line = Line::new(item.clone(), self.model.clone())
            .emphasis(emphasis)
            .number(self.shows_digits(cx).then_some(number))
            .quiet_number(self.menu.at == At::Flyout || self.pieces_have_digits(cx))
            .pinned_for(self.motion.pinned_for(id, now()))
            .suggestion(self.suggestion(item, emphasis == Emphasis::Selected, cx));
        let (gap, arrival) = (self.motion.gap_above(index, now()), self.motion.arrival(id, now()));
        let line = div()
            .id(("clip", id.0 as usize))
            .role(gpui::Role::MenuItem)
            .relative()
            .top(px(gap - 14. * (1. - arrival)))
            .opacity(arrival)
            .child(line)
            .children(self.mark_of(id, ENTRY_RADIUS, cx))
            .on_mouse_move(cx.listener(move |this, _, _, cx| this.hover_clip(index, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.go_to(At::Clips, cx);
                    if !this.feed.is_marked(id) {
                        this.choose(index, cx);
                    }
                    let clips = this.feed.targets();
                    this.show_actions(clips, event.position, window, cx);
                }),
            );
        let click =
            move |this: &mut Panel, event: &ClickEvent, window: &mut Window, cx: &mut Context<Panel>| {
                this.go_to(At::Clips, cx);
                if event.modifiers().secondary(cx) {
                    this.feed.toggle_mark(index);
                    return this.cursor_moved(cx);
                }
                if is_second(event) {
                    return;
                }
                if !this.feed.is_marked(id) {
                    this.choose(index, cx);
                }
                let form = if event.modifiers().shift { Form::Plain } else { Form::Original };
                this.act(Act::Paste(form), window, cx);
            };
        let line = self.on_clip_click(line, id, click, cx);
        Some(self.draggable(line, item, if marked { self.feed.targets() } else { Vec::new() }))
    }

    fn entry(
        &self,
        entry: Entry,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let open = self.menu.flyout.as_ref().is_some_and(|flyout| flyout.of == Some(entry));
        let rest = match self.menu.at {
            At::Entry(at) if at == entry => Rest::Selected,
            At::Flyout if open => Rest::Open,
            _ => Rest::Quiet,
        };
        let line = match entry {
            Entry::Place(spot) => {
                let id = match spot {
                    Spot::Folder(group) => ("folder", group.0 as usize),
                    Spot::For(app) => ("app", app.0 as usize),
                    _ => ("place", 0),
                };
                let line = self.takes_drops(self.place_line(spot, rest, theme, window, cx).id(id), spot, cx);
                line.when_some(folder_of(spot), |line, group| {
                    line.on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                            this.show_folder_menu(group, event.position, window, cx);
                        }),
                    )
                })
            }
            Entry::MoreFolders => {
                let icon = Icon::Folder.size(px(19.)).into_any_element();
                self.opener(icon, t!("More folders").into(), None, rest, theme).id("more-folders")
            }
            Entry::PasteAs => {
                let icon = Icon::Wand.size(px(19.)).into_any_element();
                let line = self.opener(icon, t!("Paste as").into(), None, rest, theme);
                line.when(self.feed.is_empty(), |line| line.opacity(0.4)).id("paste-as")
            }
        };
        line.role(gpui::Role::MenuItem)
            .aria_expanded(open)
            .on_mouse_move(cx.listener(move |this, _, _, cx| this.hover_entry(entry, cx)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.menu.at = At::Entry(entry);
                this.go_in(window, cx);
            }))
    }

    /// The row for a folder or another place, with the number of its clips.
    pub(super) fn place_line(
        &self,
        spot: Spot,
        rest: Rest,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let tint = (rest == Rest::Selected).then_some(theme.on_accent);
        let icon = self.place_icon(spot, 20., tint, theme, window, cx);
        let icon = icon.unwrap_or_else(|| Icon::Clock.size(px(19.)).into_any_element());
        let model = self.model.read(cx);
        let count = match spot {
            Spot::Pinned => model.counts().pinned,
            Spot::For(_) => self.front_count,
            Spot::Folder(group) => groups::count_all(group, model.groups()),
            _ => 0,
        };
        let pocket = self.pocket(spot);
        let count = count.saturating_sub(pocket.coming);
        self.opener(icon, self.place_name(spot, cx), Some(count), rest, theme)
            .children(pocket.seam(ENTRY_RADIUS, theme))
    }

    /// A row that opens something beside it.
    pub(super) fn opener(
        &self,
        icon: AnyElement,
        name: SharedString,
        count: Option<u32>,
        rest: Rest,
        theme: &Theme,
    ) -> Div {
        let dim = if rest == Rest::Selected { theme.on_accent.opacity(0.86) } else { theme.ink3 };
        rest.paint(row(), theme)
            .cursor_pointer()
            .child(row().flex_none().w(px(20.)).justify_center().child(icon))
            .child(div().flex_1().min_w_0().truncate().child(name))
            .child(
                row()
                    .flex_none()
                    .gap(px(6.))
                    .mr(px(-2.))
                    .text_size(px(11.5))
                    .text_color(dim)
                    .children(count.map(|count| SharedString::from(thousands(count))))
                    .child(Icon::ChevronRight.size(px(13.))),
            )
    }

    /// A message takes the place of the last row for a moment.
    fn notice_line(&self, theme: &Theme, cx: &mut Context<Self>) -> Option<Div> {
        let notice = self.notice.as_ref()?;
        let line = row()
            .relative()
            .h(px(LINE_HEIGHT))
            .pl(px(9.))
            .pr(px(3.))
            .gap(px(8.))
            .text_size(px(12.))
            .children(
                self.seam(theme).map(|seam| seam.left(px(8.)).right(px(8.)).top(px(-(RULE + 0.5) / 2.))),
            )
            .child(div().flex_1().min_w_0().truncate().child(notice.text.clone()))
            .children(self.offer_button(theme, cx));
        Some(line)
    }
}

fn folder_of(spot: Spot) -> Option<copyard_core::GroupId> {
    match spot {
        Spot::Folder(group) => Some(group),
        _ => None,
    }
}

/// The thin line between the parts of a menu.
pub(super) fn rule(theme: &Theme) -> Div {
    div().flex_none().h(px(1.)).mx(px(14.)).my(px((RULE - 1.) / 2.)).bg(theme.line)
}

/// How many rows the wheel turned. Parts of a row are kept for the next time.
pub(super) fn whole_rows(turned: &mut f32, event: &ScrollEvent) -> isize {
    *turned -= f32::from(event.delta.pixel_delta(px(LINE_HEIGHT)).y) / LINE_HEIGHT;
    let rows = turned.trunc();
    *turned -= rows;
    rows as isize
}

/// Shows how far a list is scrolled that has more rows than are on screen.
pub(super) fn thumb(top: usize, visible: usize, total: usize, theme: &Theme) -> Option<Div> {
    let hidden = total.checked_sub(visible).filter(|hidden| *hidden > 0)?;
    let track = visible as f32 * LINE_HEIGHT - 8.;
    let height = (track * visible as f32 / total as f32).max(26.);
    let place = 4. + (track - height) * (top.min(hidden) as f32 / hidden as f32);
    let thumb = div().absolute().top(px(place)).right(px(2.)).w(px(3.)).h(px(height)).rounded(px(2.));
    Some(thumb.bg(theme.ink3.opacity(0.35)))
}

#[cfg(test)]
mod tests {
    use gpui::{Point, ScrollDelta};

    use super::*;

    fn wheel(lines: f32) -> ScrollEvent {
        ScrollEvent { delta: ScrollDelta::Lines(Point::new(0., lines)), ..Default::default() }
    }

    #[test]
    fn the_wheel_moves_whole_rows() {
        let mut turned = 0.;
        assert_eq!(whole_rows(&mut turned, &wheel(-3.)), 3);
        assert_eq!(whole_rows(&mut turned, &wheel(1.)), -1);
        // A touchpad sends small steps, which add up.
        let steps = [0; 6].map(|_| whole_rows(&mut turned, &wheel(-0.25)));
        assert_eq!(steps, [0, 0, 0, 1, 0, 0]);
    }
}
