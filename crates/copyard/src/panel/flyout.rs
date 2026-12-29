//! What opens beside the compact menu: the clips of a folder, the details of a clip, or the
//! ways to paste it.

use copyard_core::{ClipId, GroupId, lang::text, mark, t, transform::Transform};
use gpui::{
    App, ClickEvent, Context, Div, Entity, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, ScrollEvent, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, div, px,
};

use super::{
    Panel,
    compact::{At, ENTRY_RADIUS, Entry, RULE, Rest, rule, thumb, whole_rows},
    layout::{FLYOUT, FLYOUT_GAP, Side},
    motion::drawer,
    spot::Spot,
};
use crate::{
    clip::{Emphasis, LINE_HEIGHT, Line, actions::Act},
    feed::Feed,
    groups,
    model::Model,
    request::Form,
    theme::Theme,
    ui::{Icon, column, is_second, motion::now, row},
};

/// Rows of a flyout. More than these scroll.
const ROWS: usize = 12;

/// Inner folders listed above the clips. More than these get a row of their own.
const INNER: usize = 5;

/// Space above the first row, with the rim.
const TOP: f32 = 7.;

/// How far the details of a clip are below the top of the menu.
const PREVIEW_TOP: f32 = 38.;

/// Characters of a text that are changed to show what a way of pasting does.
const SAMPLED: usize = 4_000;

pub(super) struct Flyout {
    /// The entry of the menu it belongs to. The details of a clip belong to none.
    pub of: Option<Entry>,
    content: Content,
    cursor: usize,
    /// The first row on screen of those that scroll.
    top: usize,
    turned: f32,
    /// What was here before, to go back to.
    pub under: Option<Box<Flyout>>,
}

enum Content {
    /// The details of a clip, drawn by [`crate::clip::detail::Detail`].
    Preview,
    Place {
        spot: Spot,
        folders: Vec<GroupId>,
        clips: Box<Feed>,
    },
    Folders(Vec<GroupId>),
    Forms {
        clips: Vec<ClipId>,
        forms: Vec<Sample>,
    },
}

/// A way to paste a text, with the beginning of what comes out.
struct Sample {
    form: Form,
    label: &'static str,
    text: SharedString,
}

/// What a row of a flyout stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    Back,
    Folder(GroupId),
    AllFolders,
    /// The position in the list of clips.
    Clip(usize),
    /// The position in the list of ways to paste.
    Form(usize),
}

impl Flyout {
    fn new(of: Option<Entry>, content: Content, under: Option<Box<Flyout>>) -> Flyout {
        let mut flyout = Flyout { of, content, cursor: 0, top: 0, turned: 0., under };
        flyout.cursor = flyout.first();
        flyout
    }

    pub fn preview() -> Flyout {
        Flyout::new(None, Content::Preview, None)
    }

    pub fn is_preview(&self) -> bool {
        matches!(self.content, Content::Preview)
    }

    /// Rows that do not scroll: the way back, and the folders inside this one.
    fn head(&self) -> usize {
        let inner = match &self.content {
            Content::Place { folders, .. } => folders.len().min(INNER),
            _ => 0,
        };
        usize::from(self.under.is_some()) + inner
    }

    fn body(&self) -> usize {
        match &self.content {
            Content::Preview => 0,
            Content::Place { clips, .. } => clips.len(),
            Content::Folders(folders) => folders.len(),
            Content::Forms { forms, .. } => forms.len(),
        }
    }

    /// The scrolling rows that are on screen.
    fn shown(&self) -> usize {
        self.body().min(ROWS - self.head())
    }

    /// Where the keyboard starts: below the folders, on the first clip.
    fn first(&self) -> usize {
        if self.body() > 0 { self.head() } else { 0 }
    }

    fn pick(&self, index: usize) -> Option<Pick> {
        let head = self.head();
        if index >= head {
            let index = index - head;
            return match &self.content {
                _ if index >= self.body() => None,
                Content::Preview => None,
                Content::Place { .. } => Some(Pick::Clip(index)),
                Content::Folders(folders) => Some(Pick::Folder(folders[index])),
                Content::Forms { .. } => Some(Pick::Form(index)),
            };
        }
        let back = usize::from(self.under.is_some());
        let Some(index) = index.checked_sub(back) else { return Some(Pick::Back) };
        match &self.content {
            Content::Place { folders, .. } if folders.len() > INNER && index + 1 == INNER => {
                Some(Pick::AllFolders)
            }
            Content::Place { folders, .. } => folders.get(index).copied().map(Pick::Folder),
            _ => None,
        }
    }

    /// The clip under the cursor.
    pub fn clip(&self) -> Option<ClipId> {
        match (&self.content, self.pick(self.cursor)) {
            (Content::Place { clips, .. }, Some(Pick::Clip(index))) => clips.id(index),
            (Content::Preview, _) => self.under.as_ref()?.clip(),
            _ => None,
        }
    }

    /// The clip with this digit, counted from 0, if it is in sight.
    pub fn numbered(&self, index: usize) -> Option<ClipId> {
        match &self.content {
            Content::Place { clips, .. } => {
                let index = index.checked_sub(clips.before())?;
                let in_sight = self.top..self.top + self.shown();
                in_sight.contains(&index).then(|| clips.id(index))?
            }
            _ => None,
        }
    }

    fn step(&mut self, by: isize, model: &Entity<Model>, cx: &mut App) {
        let last = (self.head() + self.body()).saturating_sub(1);
        // Around the ends only while everything is on screen. In a long list that would be a
        // big jump.
        let around = self.body() <= self.shown();
        self.cursor = match by {
            1 if around && self.cursor == last => 0,
            -1 if around && self.cursor == 0 => last,
            _ => self.cursor.saturating_add_signed(by).min(last),
        };
        self.reach(model, cx);
        if let Some(index) = self.cursor.checked_sub(self.head()) {
            self.top = self.top.min(index).max((index + 1).saturating_sub(self.shown().max(1)));
        }
    }

    /// Loads more clips when the cursor comes close to the last one.
    fn reach(&mut self, model: &Entity<Model>, cx: &mut App) {
        if let Content::Place { clips, .. } = &mut self.content {
            clips.reach(self.cursor, model, cx);
        }
    }

    fn turn(&mut self, event: &ScrollEvent, model: &Entity<Model>, cx: &mut App) {
        let rows = whole_rows(&mut self.turned, event);
        let before = self.top;
        if let Content::Place { clips, .. } = &mut self.content {
            clips.reach(before.saturating_add_signed(rows) + ROWS, model, cx);
        }
        self.top = before.saturating_add_signed(rows).min(self.body() - self.shown());
        // The cursor stays below the pointer.
        if self.cursor >= self.head() {
            self.cursor = self.cursor + self.top - before;
        }
    }

    /// Reads everything again after clips or folders changed. Returns whether there is still
    /// something to show.
    pub fn refresh(&mut self, model: &Entity<Model>, cx: &mut App) -> bool {
        if let Some(under) = &mut self.under
            && !under.refresh(model, cx)
        {
            return false;
        }
        match &mut self.content {
            Content::Preview => {}
            Content::Place { spot, folders, clips } => {
                if !spot.exists(model.read(cx)) {
                    return false;
                }
                *folders = inner_folders(*spot, model.read(cx));
                clips.refresh(false, model, cx);
            }
            Content::Folders(folders) => {
                let model = model.read(cx);
                folders.retain(|folder| model.group(*folder).is_some());
            }
            Content::Forms { clips, .. } => {
                return clips.iter().all(|clip| model.read(cx).detail(*clip).is_some());
            }
        }
        self.cursor = self.cursor.min((self.head() + self.body()).saturating_sub(1));
        self.top = self.top.min(self.body() - self.shown());
        true
    }
}

/// The folders directly inside a place.
fn inner_folders(spot: Spot, model: &Model) -> Vec<GroupId> {
    match spot {
        Spot::Folder(group) => groups::inside(Some(group), model.groups()).map(|group| group.id).collect(),
        _ => Vec::new(),
    }
}

/// Every way to paste this text, with the beginning of what comes out.
fn samples(text: &str) -> Vec<Sample> {
    let cut = text.char_indices().nth(SAMPLED).map_or(text, |(end, _)| &text[..end]);
    let line = |text: &str| {
        let line = text.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
        line.chars().take(60).collect::<String>().into()
    };
    let plain = Sample { form: Form::Plain, label: mark!("Plain text"), text: line(cut) };
    let changed = Transform::ALL.iter().filter(|transform| transform.suits(text)).map(|transform| Sample {
        form: Form::Changed(*transform),
        label: transform.label(),
        // A cut text can be broken for some, and then only the name is shown.
        text: transform.apply(cut).map(|text| line(&text)).unwrap_or_default(),
    });
    [plain].into_iter().chain(changed).collect()
}

impl Panel {
    /// Opens what belongs to an entry of the menu, if it is not open already.
    pub(super) fn open_flyout(&mut self, entry: Entry, cx: &mut Context<Self>) {
        self.menu.pending = None;
        if self.menu.flyout.as_ref().is_some_and(|flyout| flyout.of == Some(entry)) {
            return;
        }
        let content = match entry {
            Entry::Place(spot) => self.place_content(spot, cx),
            Entry::MoreFolders => {
                let groups = self.model.read(cx).groups();
                Content::Folders(groups::inside(None, groups).map(|group| group.id).collect())
            }
            Entry::PasteAs => self.forms_content(cx),
        };
        self.menu.flyout = Some(Flyout::new(Some(entry), content, None));
        // The clip whose details were there is not seen any more, and neither is its editor.
        self.detail.update(cx, |detail, cx| detail.release(cx));
        cx.notify();
    }

    fn place_content(&self, spot: Spot, cx: &mut App) -> Content {
        let folders = inner_folders(spot, self.model.read(cx));
        let mut clips = Box::<Feed>::default();
        clips.show(spot.query(), &self.model, cx);
        Content::Place { spot, folders, clips }
    }

    fn forms_content(&self, cx: &App) -> Content {
        let clips = self.feed.targets();
        let model = self.model.read(cx);
        let text = clips.first().and_then(|clip| model.text(*clip).ok()).unwrap_or_default();
        let forms = if text.trim().is_empty() { Vec::new() } else { samples(&text) };
        Content::Forms { clips, forms }
    }

    /// Replaces what is beside the menu, with a way back to it.
    fn open_inside(&mut self, content: Content, cx: &mut Context<Self>) {
        let Some(before) = self.menu.flyout.take() else { return };
        self.menu.at = At::Flyout;
        self.menu.pending = None;
        self.menu.flyout = Some(Flyout::new(before.of, content, Some(Box::new(before))));
        cx.notify();
    }

    /// Shows the details of the clip under the flyout's cursor in place of its list.
    pub(super) fn preview_inside(&mut self, cx: &mut Context<Self>) {
        let clip = self.menu.flyout.as_ref().and_then(Flyout::clip);
        if clip.is_some() {
            self.detail.update(cx, |detail, cx| detail.show(clip, cx));
            self.open_inside(Content::Preview, cx);
        }
    }

    pub(super) fn step_flyout(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(flyout) = &mut self.menu.flyout else { return };
        if !flyout.is_preview() {
            return flyout.step(by, &self.model, cx);
        }
        // The details follow through the list they came from.
        if let Some(list) = &mut flyout.under {
            list.step(by, &self.model, cx);
            let clip = list.clip();
            if clip.is_some() {
                self.detail.update(cx, |detail, cx| detail.show(clip, cx));
            }
        }
    }

    /// Does what the row under the flyout's cursor stands for. Clips are left to the caller,
    /// which gets `false`.
    pub(super) fn choose_pick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(flyout) = &self.menu.flyout else { return false };
        if flyout.is_preview() && flyout.clip().is_some() {
            return false;
        }
        match flyout.pick(flyout.cursor) {
            Some(Pick::Back) => {
                self.leave_flyout(cx);
            }
            Some(Pick::Folder(group)) => {
                let content = self.place_content(Spot::Folder(group), cx);
                self.open_inside(content, cx);
            }
            Some(Pick::AllFolders) => {
                if let Content::Place { folders, .. } = &flyout.content {
                    self.open_inside(Content::Folders(folders.clone()), cx);
                }
            }
            Some(Pick::Form(index)) => {
                if let Content::Forms { clips, forms } = &flyout.content {
                    let (clips, act) = (clips.clone(), Act::Paste(forms[index].form));
                    let at = self.beside_line(cx);
                    self.act_on(act, clips, at, window, cx);
                }
            }
            Some(Pick::Clip(_)) | None => return false,
        }
        true
    }

    // Drawing

    /// Where the row under the cursor is, measured from the top of the flyout.
    pub(super) fn flyout_row(flyout: &Flyout) -> f32 {
        let (head, cursor) = (flyout.head(), flyout.cursor);
        let gap = if cursor >= head && head > 0 { RULE } else { 0. };
        let row = if cursor >= head { cursor - flyout.top } else { cursor };
        TOP + gap + row as f32 * LINE_HEIGHT
    }

    /// Where a flyout begins, measured from the top of the menu, if there is enough room
    /// below.
    pub(super) fn flyout_top(&self, flyout: &Flyout, cx: &App) -> f32 {
        flyout.of.map_or(PREVIEW_TOP, |entry| self.entry_top(entry, cx) - TOP)
    }

    /// The flyout below a gap that puts it next to its entry. The gap gives way when there is
    /// not enough room below.
    pub(super) fn flyout_column(&self, theme: &Theme, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let beside = column().flex_none().w(px(FLYOUT)).h(px(self.menu.height()));
        let Some(flyout) = &self.menu.flyout else { return beside };
        let content = match flyout.is_preview() {
            true => div().key_context("Preview").child(self.detail.clone()),
            false => {
                let rows = self.flyout_rows(flyout, theme, window, cx);
                div().py(px(TOP - 1.)).children(rows.into_iter().flatten())
            }
        };
        let (open, top, side) =
            (self.motion.flyout.value(now()), self.motion.flyout_top.value(now()), self.flyout_side());
        let pane = drawer(self.surface(16., theme), content, FLYOUT, open, side);
        // It starts right at the edge of the menu.
        let closer = FLYOUT_GAP * (1. - open);
        let pane = match side {
            Side::Left => pane.self_end().left(px(closer)),
            Side::Right => pane.left(px(-closer)),
        };
        let pane = pane.id("flyout").on_hover(cx.listener(|this, hovered: &bool, _, cx| {
            if *hovered {
                this.reach_flyout(cx);
            }
        }));
        beside.child(div().h(px(top)).min_h_0()).child(pane)
    }

    fn flyout_rows(
        &self,
        flyout: &Flyout,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> [Option<Div>; 3] {
        let (head, shown) = (flyout.head(), flyout.shown());
        let fixed: Vec<_> = (0..head).map(|index| self.pick(flyout, index, theme, window, cx)).collect();
        let scrolling: Vec<_> = (flyout.top..flyout.top + shown)
            .map(|index| self.pick(flyout, head + index, theme, window, cx))
            .collect();
        let body = div().relative().px(px(6.));
        let body = if shown == 0 {
            let nothing = match flyout.content {
                Content::Forms { .. } => t!("This clip has no text"),
                _ => t!("Nothing in here yet"),
            };
            let line = row().h(px(LINE_HEIGHT)).px(px(8.)).text_color(theme.ink3).child(nothing);
            body.child(line)
        } else {
            body.on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| {
                if let Some(flyout) = &mut this.menu.flyout {
                    flyout.turn(event, &this.model, cx);
                    cx.notify();
                }
            }))
            .children(scrolling)
            .children(flyout.parting(self.menu.at == At::Flyout, theme))
            .children(thumb(flyout.top, shown, flyout.total(), theme))
        };
        let fixed = (head > 0).then(|| div().px(px(6.)).children(fixed));
        [fixed, (head > 0).then(|| rule(theme)), Some(body)]
    }

    fn pick(
        &self,
        flyout: &Flyout,
        index: usize,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let focused = self.menu.at == At::Flyout;
        let selected = focused && flyout.cursor == index;
        let rest = if selected { Rest::Selected } else { Rest::Quiet };
        let element = match (flyout.pick(index), &flyout.content) {
            (Some(Pick::Clip(at)), Content::Place { clips, .. }) => {
                let Some(item) = clips.item(at) else { return div().id(index) };
                let number = clips.before() + at + 1;
                let line = Line::new(item.clone(), self.model.clone())
                    .emphasis(if selected { Emphasis::Selected } else { Emphasis::None })
                    .number(self.shows_digits(cx).then_some(number))
                    .quiet_number(!focused);
                let clip = item.row.id;
                let line = div().id(index).child(line).on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        this.show_actions(vec![clip], event.position, window, cx);
                    }),
                );
                let click = move |this: &mut Panel,
                                  event: &ClickEvent,
                                  window: &mut Window,
                                  cx: &mut Context<Panel>| {
                    this.click_pick(index, event, window, cx);
                };
                let line = self.draggable(self.on_clip_click(line, clip, click, cx), item, Vec::new());
                return self.pick_row(line, index, cx);
            }
            (Some(Pick::Folder(group)), _) => {
                let line = self.place_line(Spot::Folder(group), rest, theme, window, cx).id(index);
                self.takes_drops(line, Spot::Folder(group), cx)
            }
            (Some(Pick::AllFolders), Content::Place { folders, .. }) => {
                let icon = Icon::Folder.size(px(19.)).into_any_element();
                let name = t!("All {number} folders", number = folders.len());
                self.opener(icon, name.into(), None, rest, theme).id(index)
            }
            (Some(Pick::Back), _) => {
                let under = flyout.under.as_ref().map(|under| &under.content);
                let name = match under {
                    Some(Content::Place { spot, .. }) => self.place_name(*spot, cx),
                    _ => t!("Folders").into(),
                };
                rest.paint(row(), theme)
                    .id(index)
                    .child(
                        row().flex_none().w(px(20.)).justify_center().child(Icon::ChevronLeft.size(px(14.))),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(name))
            }
            (Some(Pick::Form(at)), Content::Forms { forms, .. }) => {
                let dim = if selected { theme.on_accent.opacity(0.86) } else { theme.ink3 };
                let label = div().flex_none().child(text(forms[at].label));
                rest.paint(row(), theme).id(index).child(label).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_right()
                        .text_size(px(11.5))
                        .text_color(dim)
                        .child(forms[at].text.clone()),
                )
            }
            _ => return div().id(index),
        };
        let click = cx.listener(move |this, event, window, cx| this.click_pick(index, event, window, cx));
        self.pick_row(element.on_click(click), index, cx)
    }

    /// What all rows of a flyout have in common.
    fn pick_row(&self, row: Stateful<Div>, index: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        row.role(gpui::Role::MenuItem)
            .rounded(px(ENTRY_RADIUS))
            .on_mouse_move(cx.listener(move |this, _, _, cx| this.hover_pick(index, cx)))
    }

    fn click_pick(&mut self, index: usize, event: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        if is_second(event) {
            return;
        }
        self.menu.at = At::Flyout;
        if let Some(flyout) = &mut self.menu.flyout {
            flyout.cursor = index;
        }
        if !self.choose_pick(window, cx) {
            let form = if event.modifiers().shift { Form::Plain } else { Form::Original };
            self.act(Act::Paste(form), window, cx);
        }
    }

    fn hover_pick(&mut self, index: usize, cx: &mut Context<Self>) {
        let here = self.menu.flyout.as_ref().is_some_and(|flyout| flyout.cursor == index);
        if self.ignores_pointer(cx) || (self.menu.at == At::Flyout && here) {
            return;
        }
        self.menu.at = At::Flyout;
        if let Some(flyout) = &mut self.menu.flyout {
            flyout.cursor = index;
        }
        cx.notify();
    }
}

impl Flyout {
    /// A line between what is usually pasted into an app and what was copied from it. It takes
    /// no room, so the flyout keeps its height while it scrolls, and is not drawn at the edge of
    /// the chosen row.
    fn parting(&self, focused: bool, theme: &Theme) -> Option<Div> {
        let Content::Place { clips, .. } = &self.content else { return None };
        let row = clips.usual().checked_sub(self.top).filter(|row| (1..self.shown()).contains(row))?;
        let below = self.head() + clips.usual();
        if focused && (self.cursor == below || self.cursor + 1 == below) {
            return None;
        }
        let line = div().absolute().left(px(14.)).right(px(14.)).h(px(1.)).bg(theme.line);
        Some(line.top(px(row as f32 * LINE_HEIGHT)))
    }

    /// Rows that scroll, loaded or not.
    fn total(&self) -> usize {
        match &self.content {
            Content::Place { clips, .. } => clips.total(),
            _ => self.body(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders(number: i64) -> Vec<GroupId> {
        (1..=number).map(GroupId).collect()
    }

    fn place(inner: i64) -> Flyout {
        let content = Content::Place { spot: Spot::Pinned, folders: folders(inner), clips: Box::default() };
        Flyout::new(None, content, None)
    }

    #[test]
    fn inner_folders_come_first() {
        let flyout = place(2);
        let picks: Vec<_> = (0..3).map(|index| flyout.pick(index)).collect();
        assert_eq!(picks, [Some(Pick::Folder(GroupId(1))), Some(Pick::Folder(GroupId(2))), None]);
    }

    #[test]
    fn many_inner_folders_get_a_row_for_all() {
        let exact = place(5);
        assert_eq!((exact.head(), exact.pick(4)), (5, Some(Pick::Folder(GroupId(5)))));
        let many = place(9);
        assert_eq!((many.head(), many.pick(3)), (5, Some(Pick::Folder(GroupId(4)))));
        assert_eq!((many.pick(4), many.pick(5)), (Some(Pick::AllFolders), None));
    }

    #[test]
    fn a_nested_flyout_starts_with_the_way_back() {
        let inner = Flyout::new(None, Content::Folders(folders(20)), Some(Box::new(place(1))));
        assert_eq!((inner.head(), inner.shown(), inner.first()), (1, 11, 1));
        assert_eq!((inner.pick(0), inner.pick(1)), (Some(Pick::Back), Some(Pick::Folder(GroupId(1)))));
        assert_eq!((inner.pick(20), inner.pick(21)), (Some(Pick::Folder(GroupId(20))), None));
    }
}
