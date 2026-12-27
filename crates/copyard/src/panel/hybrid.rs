//! The hybrid view: types above, folders on the left, cards in the middle and the details of
//! the chosen clip on the right.

use std::borrow::Cow;

use copyard_core::{
    Kind, KindSet,
    lang::text,
    mark,
    settings::{Density, OnClick},
    t,
};
use gpui::{
    AnyElement, ClickEvent, Context, CursorStyle, Div, FontWeight, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, ParentElement, SharedString, Stateful, StatefulInteractiveElement, Styled,
    Window, canvas, div, list, prelude::FluentBuilder, px,
};
use gpui_base::Scrollbar;

use super::{
    Grip, Panel,
    layout::{BAR, DETAILS, FOLDERS, GAP, Side},
    motion::drawer,
    spot::Spot,
};
use crate::{
    clip::{Card, Emphasis, Line, actions::Act, words::count},
    request::Form,
    theme::{ActiveTheme, Theme},
    ui::{Button, Icon, IconButton, KeyHint, Tooltip, column, is_second, motion::now, row, shortcut_label},
};

/// The corners of the panes.
pub(super) const RADIUS: f32 = 18.;

/// The tabs above the list and the kinds of clips each stands for.
const TYPES: [(&str, Option<Icon>, &[Kind]); 7] = [
    (mark!("All"), None, &[]),
    (mark!("Text"), Some(Icon::Text), &[Kind::Text, Kind::Email, Kind::Phone]),
    (mark!("Links"), Some(Icon::Link), &[Kind::Link]),
    (mark!("Images"), Some(Icon::Image), &[Kind::Image]),
    (mark!("Code"), Some(Icon::Code), &[Kind::Code]),
    (mark!("Files"), Some(Icon::Files), &[Kind::Files]),
    (mark!("Colors"), Some(Icon::Color), &[Kind::Color]),
];

/// The tabs need this much room to have words on them.
const TABS_WITH_WORDS: f32 = 550.;

/// The tab that is chosen while the list shows only `kinds`.
pub(super) fn active_type(kinds: KindSet) -> usize {
    let holds = |tab: &[Kind]| !tab.is_empty() && kinds.iter().all(|kind| tab.contains(&kind));
    match kinds.is_empty() {
        true => 0,
        false => TYPES.iter().position(|(_, _, tab)| holds(tab)).unwrap_or(0),
    }
}

impl Panel {
    pub(super) fn hybrid(
        &mut self,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (parts, now) = (self.parts(), now());
        // The room beside the list is always as wide as the open drawer, so the list stays
        // where it is.
        let beside = |width: f32| div().flex().flex_none().w(px(width + GAP)).h_full();
        let folders = parts.folders.then(|| {
            let open = self.motion.folders.value(now);
            let pane = drawer(
                self.surface(RADIUS, theme).h_full(),
                self.tree_pane(theme, window, cx),
                FOLDERS,
                open,
                Side::Left,
            );
            beside(FOLDERS).justify_end().pr(px(GAP * open)).child(pane)
        });
        let details = parts.details.then(|| {
            let open = self.motion.details.value(now);
            let pane = self.surface(RADIUS, theme).key_context("Preview").h_full();
            let pane = drawer(pane, self.detail.clone(), DETAILS, open, Side::Right);
            beside(DETAILS).pl(px(GAP * open)).child(pane)
        });
        column()
            .flex_none()
            .w(px(parts.size().0))
            .gap(px(GAP))
            .child(row().flex_none().h(px(BAR)).justify_center().child(self.types(parts.size().0, theme, cx)))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .h(px(parts.height))
                    .children(folders)
                    .child(self.list_pane(parts.list, parts.folders, theme, window, cx))
                    .children(details),
            )
            .into_any_element()
    }

    // The tabs

    /// Goes to the next or previous tab, around the ends.
    pub(super) fn step_type(&mut self, by: isize, cx: &mut Context<Self>) {
        let next = (active_type(self.kinds) as isize + by).rem_euclid(TYPES.len() as isize) as usize;
        self.set_kinds(KindSet::of(TYPES[next].2), cx);
    }

    fn types(&self, room: f32, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let (active, words) = (active_type(self.kinds), room >= TABS_WITH_WORDS);
        let tabs = TYPES.into_iter().enumerate().map(|(index, (name, icon, kinds))| {
            let with_word = words || icon.is_none() || index == active;
            let tab = row()
                .id(name)
                .role(gpui::Role::Tab)
                .aria_label(text(name))
                .aria_selected(index == active)
                .flex_none()
                .h_full()
                .px(px(13.))
                .gap(px(6.))
                .rounded(px(17.))
                .cursor_pointer()
                .map(|tab| match index == active {
                    true => tab.child(self.motion.types.here(index)).font_weight(FontWeight::MEDIUM),
                    false => {
                        tab.text_color(theme.ink2).hover(|style| style.bg(theme.field).text_color(theme.ink))
                    }
                })
                .children(icon.map(|icon| icon.size(px(16.))))
                .on_click(cx.listener(move |this, _, _, cx| this.set_kinds(KindSet::of(kinds), cx)));
            match with_word {
                true => tab.child(text(name)),
                false => tab.tooltip(Tooltip::build(text(name), "")),
            }
        });
        let tabs: Vec<_> = tabs.collect();
        let width = self.motion.bar_width.clone();
        let open = self.motion.bar.value(now());
        let most = width.get() * open;
        let tabs = row()
            .relative()
            .flex_none()
            .h_full()
            .gap(px(2.))
            .child(
                canvas(move |bounds, _, _| width.set(bounds.size.width.into()), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
            .child(self.motion.types.highlight(17., theme.chip, 3.))
            .children(tabs);
        // It spreads from the middle to both sides.
        self.surface(BAR / 2., theme)
            .flex_row()
            .justify_center()
            .h(px(BAR))
            .p(px(3.))
            .when(open < 1., |bar| bar.max_w(px(most + 8.)))
            .child(tabs)
    }

    // The list

    fn list_pane(
        &mut self,
        width: f32,
        has_folders: bool,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let banner = self.banner(theme, cx).map(|banner| banner.mx(px(10.)).mb(px(8.)));
        self.surface(RADIUS, theme)
            .flex_none()
            .w(px(width))
            .h_full()
            .child(self.header(has_folders, theme, window, cx))
            .children(banner)
            .children(self.filter_chips(theme, window, cx).map(|chips| chips.mx(px(14.))))
            .children(
                self.answer(theme, cx).map(|answer| div().flex_none().mx(px(10.)).mb(px(8.)).child(answer)),
            )
            .children(self.narrowed(has_folders, theme, window, cx))
            .child(self.clips(theme, cx))
            .child(self.footer(theme, cx))
            .children(self.grips(cx))
    }

    fn header(&self, has_folders: bool, theme: &Theme, window: &mut Window, cx: &mut Context<Self>) -> Div {
        row()
            .flex_none()
            .h(px(54.))
            .pl(px(18.))
            .pr(px(11.))
            .gap(px(2.))
            .child(self.search_field(15., theme, window, cx))
            .children(self.clear_button(cx))
            // Without the folders, their button for the other view is missing too.
            .when(!has_folders, |header| {
                header.child(
                    IconButton::new("view", Icon::Sidebar, t!("Compact view"))
                        .about(t!("A short menu at the pointer."))
                        .keys("secondary-b")
                        .on_click(cx.listener(|this, _, window, cx| this.switch_view(window, cx))),
                )
            })
            .child(IconButton::new("filter", Icon::Filter, t!("Filter and size")).on_click(cx.listener(
                |this, event: &ClickEvent, window, cx| this.show_filters(event.position(), window, cx),
            )))
            .child(
                IconButton::new("keep-open", Icon::Pin, t!("Keep this window open"))
                    .about(t!("It stays when you paste or click somewhere else."))
                    .active(self.keep_open)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_keep_open(cx))),
            )
            .child(IconButton::new("more", Icon::More, t!("More")).on_click(cx.listener(
                |this, event: &ClickEvent, window, cx| this.show_more(event.position(), window, cx),
            )))
    }

    /// Small tags for what limits the list and is not visible anywhere else. A click takes
    /// the limit away.
    fn narrowed(
        &self,
        has_folders: bool,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let in_tree = match self.spot {
            Spot::Latest => true,
            Spot::Unfiled => false,
            Spot::App(_) => false,
            Spot::For(_) => has_folders && self.for_front() == Some(self.spot),
            _ => has_folders,
        };
        let place = (!in_tree).then(|| {
            let icon = self.place_icon(self.spot, 15., None, theme, window, cx);
            let tag = tag("place", self.place_name(self.spot, cx), icon, theme);
            tag.on_click(cx.listener(|this, _, _, cx| this.set_spot(Spot::Latest, cx)))
        });
        let kind = [Kind::Email, Kind::Phone].into_iter().find(|kind| self.kinds == KindSet::of(&[*kind]));
        let kind = kind.map(|kind| {
            let icon = crate::clip::kind_icon(kind).size(px(15.)).into_any_element();
            let tag = tag("kind", crate::clip::kind_plural(kind).into(), Some(icon), theme);
            tag.on_click(cx.listener(|this, _, _, cx| this.set_kinds(KindSet::EMPTY, cx)))
        });
        (place.is_some() || kind.is_some())
            .then(|| row().flex_none().gap(px(6.)).px(px(12.)).pb(px(9.)).children(place).children(kind))
    }

    fn clips(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let area = div().relative().flex_1().min_h_0();
        if self.feed.is_empty() {
            return area.child(self.nothing(theme, cx));
        }
        // The list cannot be asked while it draws its rows.
        let first = self.feed.first_visible();
        let clips = list(
            self.feed.list().clone(),
            cx.processor(move |this, index: usize, _, cx| this.clip(index, first, cx)),
        );
        area.child(clips.size_full()).child(Scrollbar::vertical(self.feed.list()))
    }

    /// One clip, with the name of the day above the first one of it. `first` is the clip at
    /// the top of the list.
    fn clip(&mut self, index: usize, first: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(item) = self.feed.item(index).cloned() else { return div().into_any_element() };
        let theme = *cx.theme();
        let settings = &self.model.read(cx).settings().panel;
        let (density, on_click) = (settings.density, settings.on_click);
        let id = item.row.id;
        let (selected, marked) = (index == self.feed.cursor(), self.feed.is_marked(id));
        let number = (index + 1).saturating_sub(first);
        let number = (self.numbers && (1..=9).contains(&number)).then_some(number);
        let suggestion = self.suggestion(&item, selected, cx);
        let clip = match density {
            Density::OneLine => {
                let emphasis = match (selected, marked) {
                    (true, _) => Emphasis::Selected,
                    (false, true) => Emphasis::Marked,
                    _ => Emphasis::None,
                };
                Line::new(item.clone(), self.model.clone())
                    .emphasis(emphasis)
                    .number(number)
                    .pinned_for(self.motion.pinned_for(id, now()))
                    .suggestion(suggestion)
                    .into_any_element()
            }
            _ => Card::new(item.clone(), self.model.clone())
                .density(density)
                .dated(!self.feed.is_by_day())
                .selected(selected)
                .marked(marked)
                .number(number)
                .pinned_for(self.motion.pinned_for(id, now()))
                .suggestion(suggestion)
                .actions(self.quick_actions(index, item.row.pinned, cx))
                .into_any_element(),
        };
        let clip = div().id(("clip", id.0 as usize)).child(clip).on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                if !this.feed.is_marked(id) {
                    this.choose(index, cx);
                }
                let clips = this.feed.targets();
                this.show_actions(clips, event.position, window, cx);
            }),
        );
        let click =
            move |this: &mut Panel, event: &ClickEvent, window: &mut Window, cx: &mut Context<Panel>| {
                let modifiers = event.modifiers();
                if modifiers.secondary(cx) {
                    this.feed.toggle_mark(index);
                    this.cursor_moved(cx);
                } else if modifiers.shift {
                    this.feed.extend_to(index);
                    this.cursor_moved(cx);
                } else if !is_second(event) {
                    this.choose(index, cx);
                    this.clicked = Some(id);
                    if on_click == OnClick::Paste {
                        this.act(Act::Paste(Form::Original), window, cx);
                    }
                } else if on_click == OnClick::Select && this.clicked.take() == Some(id) {
                    this.act(Act::Paste(Form::Original), window, cx);
                }
            };
        let clip = self.on_clip_click(clip, id, click, cx);
        let clip = self.draggable(clip, &item, if marked { self.feed.targets() } else { Vec::new() });
        let one_line = density == Density::OneLine;
        let (now, arrival) = (now(), self.motion.arrival(id, now()));
        div()
            .relative()
            .top(px(self.motion.gap_above(index, now) - 14. * (1. - arrival)))
            .opacity(arrival)
            .px(px(if one_line { 7. } else { 9. }))
            .pb(px(if one_line { 1. } else { 6. }))
            .when_some(self.heading(index, cx), |place, heading| {
                place.child(
                    div()
                        .h(px(24.))
                        .when(index > 0, |day| day.h(px(30.)).pt(px(6.)))
                        .px(px(8.))
                        .text_size(px(11.5))
                        .line_height(px(18.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(theme.ink3)
                        .child(heading),
                )
            })
            .child(div().relative().child(clip).children(self.mark_of(
                id,
                if one_line { 9. } else { 13. },
                cx,
            )))
            .into_any_element()
    }

    /// The buttons that appear on a card below the pointer.
    fn quick_actions(&self, index: usize, pinned: bool, cx: &mut Context<Self>) -> Div {
        let pin = match pinned {
            true => IconButton::new("pin", Icon::PinFilled, t!("Unpin")).pinned(),
            false => IconButton::new("pin", Icon::Pin, t!("Pin")),
        };
        row()
            .child(pin.size(26.).on_click(cx.listener(move |this, _, window, cx| {
                if let Some(clip) = this.feed.id(index) {
                    this.act_on(Act::Pin(!pinned), vec![clip], gpui::Point::default(), window, cx);
                }
            })))
            .child(IconButton::new("more", Icon::More, t!("More actions")).size(26.).on_click(cx.listener(
                move |this, event: &ClickEvent, window, cx| {
                    this.choose(index, cx);
                    let clips = this.feed.targets();
                    this.show_actions(clips, event.position(), window, cx);
                },
            )))
    }

    /// What stands in an empty list.
    fn nothing(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let search = self.search.read(cx).value();
        let is_filtered = self.finding.is_filtered();
        let narrowed = self.spot != Spot::Latest || !self.kinds.is_empty() || is_filtered;
        let (search, missed) = (search.trim(), self.missed(cx));
        let (icon, title, hint): (Icon, String, Cow<str>) = if !search.is_empty() {
            let hint = match &missed {
                Some(missed) => missed.as_str(),
                None if narrowed => t!("Only a part of your clips was searched."),
                None => t!("Try fewer letters."),
            };
            (Icon::Search, t!("Nothing found for “{search}”", search), hint.into())
        } else if is_filtered {
            (
                Icon::Filter,
                t!("Nothing here fits all of that").into(),
                t!("Remove a filter in front of the text.").into(),
            )
        } else if !self.kinds.is_empty() {
            (Icon::Filter, t!("No clips of this type").into(), t!("Choose another type above.").into())
        } else {
            match self.spot {
                Spot::Folder(_) => {
                    let title = t!("Nothing in {folder} yet", folder = self.place_name(self.spot, cx));
                    let keys = shortcut_label("secondary-g");
                    let hint = t!("Drag a clip onto the folder, or press {keys} on one.", keys);
                    (Icon::Folder, title, hint.into())
                }
                Spot::Pinned => (
                    Icon::Pin,
                    t!("Nothing pinned yet").into(),
                    t!("Pinned clips stay here for good.").into(),
                ),
                Spot::Latest => (
                    Icon::Clipboard,
                    t!("Your clipboard starts here").into(),
                    t!("Copy something and it shows up in this list.").into(),
                ),
                _ => (
                    Icon::Clock,
                    t!("Nothing copied here").into(),
                    t!("Choose another place on the left.").into(),
                ),
            }
        };
        let everywhere = (narrowed && !search.is_empty()).then(|| {
            Button::new("everywhere", t!("Search all clips")).on_click(cx.listener(|this, _, _, cx| {
                this.kinds = KindSet::EMPTY;
                this.finding.clear();
                this.set_spot(Spot::Latest, cx);
            }))
        });
        column()
            .size_full()
            .items_center()
            .justify_center()
            .px(px(40.))
            .pb(px(40.))
            .gap(px(4.))
            .text_center()
            .child(icon.size(px(30.)).text_color(theme.ink3))
            .child(div().mt(px(10.)).text_size(px(14.)).font_weight(FontWeight::MEDIUM).child(title))
            .child(div().line_height(px(19.)).text_color(theme.ink2).child(hint.into_owned()))
            .children(everywhere.map(|button| div().mt(px(10.)).child(button)))
    }

    fn footer(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let footer = row()
            .flex_none()
            .justify_between()
            .h(px(38.))
            .pl(px(18.))
            .pr(px(14.))
            .border_t_1()
            .border_color(theme.line)
            .text_size(px(11.5))
            .text_color(theme.ink3);
        if let Some(notice) = &self.notice {
            return footer
                .relative()
                .text_color(theme.ink)
                .children(self.seam(theme).map(|seam| seam.top(px(-1.))))
                .child(div().min_w_0().truncate().child(notice.text.clone()))
                .children(self.offer_button(theme, cx));
        }
        let pastes = self.model.read(cx).settings().panel.paste_directly;
        let (left, paste) = match self.feed.has_marks() {
            true => (
                t!("{number} chosen", number = self.feed.targets().len()),
                if pastes { t!("Paste all") } else { t!("Copy all") },
            ),
            false => (count(self.feed.total() as u32, "clip"), if pastes { t!("Paste") } else { t!("Copy") }),
        };
        let wide = self.parts().list >= 400.;
        footer.child(SharedString::from(left)).child(
            row()
                .gap(px(14.))
                .child(KeyHint::new("enter", paste))
                .when(wide, |hints| hints.child(KeyHint::new("shift-enter", t!("Plain"))))
                .child(KeyHint::new("space", if self.details { t!("Close") } else { t!("Preview") })),
        )
    }

    /// Thin areas at the edges to resize the list with.
    fn grips(&self, cx: &mut Context<Self>) -> [Stateful<Div>; 3] {
        let grip = |id: &'static str, grip: Grip, cursor: CursorStyle| {
            div().id(id).absolute().cursor(cursor).on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.start_drag(grip);
                }),
            )
        };
        let (thin, corner) = (px(6.), px(18.));
        [
            grip("right", Grip::Right, CursorStyle::ResizeLeftRight)
                .top(corner)
                .bottom(corner)
                .right_0()
                .w(thin),
            grip("bottom", Grip::Bottom, CursorStyle::ResizeUpDown)
                .left(corner)
                .right(corner)
                .bottom_0()
                .h(thin),
            grip("corner", Grip::Corner, CursorStyle::ResizeUpLeftDownRight)
                .right_0()
                .bottom_0()
                .size(corner),
        ]
    }
}

/// A small label with a cross that says what the list is limited to.
fn tag(id: &'static str, text: SharedString, icon: Option<AnyElement>, theme: &Theme) -> Stateful<Div> {
    let hover = theme.line_strong;
    row()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(t!("Stop showing only: {filter}", filter = text))
        .min_w_0()
        .h(px(26.))
        .pl(px(8.))
        .pr(px(7.))
        .gap(px(6.))
        .rounded_full()
        .bg(theme.field)
        .text_size(px(12.))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .children(icon)
        .child(div().min_w_0().truncate().child(text))
        .child(Icon::DismissSmall.size(px(13.)).text_color(theme.ink3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_its_tab() {
        assert_eq!(active_type(KindSet::EMPTY), 0);
        let tabs = Kind::ALL.map(|kind| TYPES[active_type(KindSet::of(&[kind]))].0);
        assert_eq!(tabs, ["Text", "Links", "Text", "Text", "Colors", "Code", "Images", "Files"]);
    }

    #[test]
    fn a_tab_is_chosen_by_what_it_shows() {
        for (index, (_, _, kinds)) in TYPES.into_iter().enumerate() {
            assert_eq!(active_type(KindSet::of(kinds)), index);
        }
        assert_eq!(active_type(KindSet::of(&[Kind::Link, Kind::Code])), 0);
    }
}
