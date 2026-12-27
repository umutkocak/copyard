//! The left pane of the hybrid view: days, pins, folders and apps.

use copyard_core::{AppId, Group, GroupId, lang::text, t, time, topics::Topic};
use gpui::{
    AnyElement, App, ClickEvent, Context, Div, FontWeight, Hsla, InteractiveElement, IntoElement,
    MouseButton, MouseDownEvent, ParentElement, Pixels, Point, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px,
};

use super::{Panel, drag::DraggedFolder, spot::Spot};
use crate::{
    clip::{
        parts::{app_icon, pocket_icon, topic_look},
        when::{self, Local},
        words::{count, thousands},
    },
    groups,
    request::{Purpose, Request, SettingsPage},
    theme::Theme,
    ui::{
        Icon, IconButton, Overlay, Tooltip, column,
        menu::{Item, Menu},
        news_dot, row,
    },
};

/// App icons in the row at the bottom.
const APPS: usize = 6;

/// One row of the tree.
struct Branch {
    spot: Spot,
    level: usize,
    /// Whether the rows inside are shown. `None` when there are none.
    open: Option<bool>,
    count: u32,
}

impl Panel {
    fn branches(&self, cx: &App) -> Vec<Branch> {
        let model = self.model.read(cx);
        let settings = &model.settings().panel;
        let branch = |spot, level, count| Branch { spot, level, open: None, count };
        let latest = branch(Spot::Latest, 0, model.counts().all);
        let mut branches = vec![Branch { open: Some(settings.days), ..latest }];
        if settings.days {
            branches.extend(Spot::DAYS.iter().zip(self.days).map(|(spot, count)| branch(*spot, 1, count)));
        }
        branches.push(branch(Spot::Pinned, 0, model.counts().pinned));
        if let Some(spot) = self.for_front() {
            branches.push(branch(spot, 0, self.front_count));
        }
        add_folders(None, 0, model.groups(), &settings.folded, &mut branches);
        if settings.topics {
            let topics = shown_topics(model.topics());
            branches.extend(topics.map(|(topic, count)| branch(Spot::Topic(topic), 0, count)));
        }
        branches
    }

    /// The place for the app the user came from, if there is anything for it.
    pub(super) fn for_front(&self) -> Option<Spot> {
        self.front.filter(|_| self.front_count > 0).map(Spot::For)
    }

    pub(super) fn count_for_front(&mut self, cx: &mut Context<Self>) {
        self.front_count = self.front.map_or(0, |app| {
            self.model.update(cx, |model, cx| model.page(&Spot::For(app).query(), 0, 0, cx).total as u32)
        });
    }

    /// Goes to the next or previous place in the tree, around the ends.
    pub(super) fn step_spot(&mut self, by: isize, cx: &mut Context<Self>) {
        let spots: Vec<Spot> = self.branches(cx).iter().map(|branch| branch.spot).collect();
        let next = match spots.iter().position(|spot| *spot == self.spot) {
            Some(here) => (here as isize + by).rem_euclid(spots.len() as isize) as usize,
            None => 0,
        };
        // The titles of the folders and the groups are children of the scrolling part too.
        let titles = match spots[next] {
            Spot::Topic(_) => 2,
            Spot::Folder(_) => 1,
            _ => 0,
        };
        self.tree.scroll_to_item(1 + next + titles);
        self.set_spot(spots[next], cx);
    }

    fn toggle_branch(&mut self, spot: Spot, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| {
            model.note_settings(
                |settings| match spot {
                    Spot::Latest => settings.panel.days = !settings.panel.days,
                    Spot::Folder(group) => {
                        let folded = &mut settings.panel.folded;
                        match folded.iter().position(|other| *other == group) {
                            Some(index) => drop(folded.remove(index)),
                            None => folded.push(group),
                        }
                    }
                    _ => {}
                },
                cx,
            );
        });
    }

    // Drawing

    pub(super) fn tree_pane(&self, theme: &Theme, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let branches = self.branches(cx);
        let first = |is_one: fn(&Spot) -> bool| branches.iter().position(|branch| is_one(&branch.spot));
        let topics_at = first(|spot| matches!(spot, Spot::Topic(_))).unwrap_or(branches.len());
        let folders_at = first(|spot| matches!(spot, Spot::Folder(_))).unwrap_or(topics_at);
        let mut rows: Vec<AnyElement> = branches
            .into_iter()
            .enumerate()
            .map(|(index, branch)| self.branch(index, branch, theme, window, cx).into_any_element())
            .collect();
        if shown_topics(self.model.read(cx).topics()).next().is_some() {
            rows.insert(topics_at, self.topics_title(theme, cx).into_any_element());
        }
        rows.insert(folders_at, self.folders_title(theme, cx).into_any_element());
        column()
            .size_full()
            .child(
                column()
                    .id("tree")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(&self.tree)
                    .pt(px(14.))
                    .px(px(8.))
                    .child(self.motion.places.highlight(9., theme.chip, 8.))
                    .children(rows)
                    .children(self.apps(theme, window, cx)),
            )
            .child(self.toolbar(theme, cx))
    }

    fn branch(
        &self,
        index: usize,
        branch: Branch,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let Branch { spot, level, open, count } = branch;
        let active = self.spot == spot;
        let pocket = self.pocket(spot);
        let name = self.place_name(spot, cx);
        let line = row()
            .id(("branch", index))
            .role(gpui::Role::TreeItem)
            .aria_label(name.clone())
            .aria_selected(active)
            .group("branch")
            .flex_none()
            .h(px(30.))
            .pl(px(8. + 16. * level as f32))
            .pr(px(9.))
            .gap(px(8.))
            .rounded(px(9.))
            .cursor_pointer()
            .map(|line| match active {
                true => line.child(self.motion.places.here(spot)).font_weight(FontWeight::MEDIUM),
                false => {
                    line.text_color(theme.ink2).hover(|style| style.bg(theme.field).text_color(theme.ink))
                }
            })
            .children(pocket.seam(9., theme))
            .child(self.chevron(spot, open, theme, cx))
            .children(self.place_icon(spot, 18., None, theme, window, cx))
            .child(div().flex_1().min_w_0().truncate().child(name.clone()))
            .child(
                div()
                    .flex_none()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(theme.ink3)
                    .child(SharedString::from(thousands(count.saturating_sub(pocket.coming)))),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.set_spot(spot, cx)));
        let line = self.takes_drops(line, spot, cx);
        if let Spot::Topic(topic) = spot {
            return line.on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    this.show_topic_menu(topic, event.position, window, cx);
                }),
            );
        }
        let Spot::Folder(group) = spot else { return line };
        self.draggable_folder(line, group, name, cx).on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                this.show_folder_menu(group, event.position, window, cx);
            }),
        )
    }

    /// Opens and closes what is inside a row. The space for it is always there, so icons stay
    /// below each other.
    fn chevron(
        &self,
        spot: Spot,
        open: Option<bool>,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let slot = row().id("chevron").flex_none().justify_center().size(px(16.)).ml(px(-4.)).mr(px(-2.));
        let Some(open) = open else { return slot };
        let icon = if open { Icon::ChevronDown } else { Icon::ChevronRight };
        slot.role(gpui::Role::Button)
            .aria_label(if open { t!("Hide what is inside") } else { t!("Show what is inside") })
            .rounded(px(5.))
            .text_color(theme.ink3)
            .hover(|style| style.bg(theme.field).text_color(theme.ink))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.toggle_branch(spot, cx);
            }))
            .child(icon.size(px(12.)))
    }

    /// "For Browser" or "From Browser" for apps, the name for everything else.
    pub(super) fn place_name(&self, spot: Spot, cx: &App) -> SharedString {
        let name = spot.name(self.model.read(cx));
        match spot {
            Spot::App(_) => t!("From {app}", app = name).into(),
            Spot::For(_) => t!("For {app}", app = name).into(),
            _ => name,
        }
    }

    /// What stands above a clip in the list: the name of the day for its first clip. The list
    /// for an app has two parts instead, and guesses have nothing.
    pub(super) fn heading(&self, index: usize, cx: &App) -> Option<SharedString> {
        match self.feed.usual() {
            0 => (self.feed.is_by_day() && self.feed.starts_day(index)).then(|| {
                let day = self.feed.item(index).map_or(0, |item| item.day);
                when::day_name(day, Local::new(time::now()).day).into()
            }),
            _ if index == 0 => Some(t!("Usually pasted here").into()),
            usual if index == usual => {
                Some(t!("Copied from {app}", app = self.spot.name(self.model.read(cx))).into())
            }
            _ => None,
        }
    }

    /// The icon of a place in its own colour, or in `tint` on a coloured row.
    pub(super) fn place_icon(
        &self,
        spot: Spot,
        size: f32,
        tint: Option<Hsla>,
        theme: &Theme,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let icon = match spot {
            Spot::Latest => Icon::History.size(px(size)).into_any_element(),
            Spot::Pinned => {
                Icon::PinFilled.size(px(size)).text_color(tint.unwrap_or(theme.pin)).into_any_element()
            }
            Spot::Unfiled => Icon::Archive.size(px(size)).into_any_element(),
            Spot::App(app) | Spot::For(app) => {
                app_icon(Some(app), Icon::Apps, size, false, &self.model, window, cx).into_any_element()
            }
            Spot::Folder(group) => {
                let color = self.model.read(cx).group(group).map(|group| group.color).unwrap_or_default();
                pocket_icon(tint.unwrap_or(theme.group(color)), size, self.pocket(spot).open)
                    .child(self.folder_is_here(group))
                    .into_any_element()
            }
            Spot::Topic(topic) => {
                let (icon, color) = topic_look(topic);
                icon.size(px(size)).text_color(tint.unwrap_or(theme.group(color))).into_any_element()
            }
            Spot::Today | Spot::Yesterday | Spot::Week => return None,
        };
        Some(icon)
    }

    fn folders_title(&self, theme: &Theme, cx: &mut Context<Self>) -> Stateful<Div> {
        let wash = theme.accent_wash;
        title(t!("Folders"), theme)
            .id("folders")
            .rounded(px(9.))
            // Dropped on the title, a folder leaves the one it is in.
            .drag_over::<DraggedFolder>(move |style, _, _, _| style.bg(wash))
            .on_drop(
                cx.listener(|this, dragged: &DraggedFolder, _, cx| this.move_folder(dragged.0, None, cx)),
            )
            .child(IconButton::new("new-folder", Icon::AddSmall, t!("New folder")).size(24.).on_click(
                cx.listener(|this, event: &ClickEvent, window, cx| {
                    this.show_new_folder(event.position(), window, cx);
                }),
            ))
    }

    /// Above the groups that make themselves. A click hides them or shows them again.
    fn topics_title(&self, theme: &Theme, cx: &mut Context<Self>) -> Stateful<Div> {
        let open = self.model.read(cx).settings().panel.topics;
        let (icon, about) = match open {
            true => (Icon::ChevronDown, t!("Hide what is inside")),
            false => (Icon::ChevronRight, t!("Show what is inside")),
        };
        let button = IconButton::new("fold-groups", icon, about)
            .about(t!("Copyard puts clips into groups by itself, by what they are about. This happens on your computer."))
            .size(24.);
        title(t!("Groups"), theme).id("groups").child(button.on_click(cx.listener(|this, _, _, cx| {
            this.model.update(cx, |model, cx| {
                model.note_settings(|settings| settings.panel.topics = !settings.panel.topics, cx);
            });
        })))
    }

    fn show_topic_menu(
        &mut self,
        topic: Topic,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let panel = cx.entity();
        let make = Item::new(t!("Make a folder of it"), move |_, cx| {
            panel.update(cx, |panel, cx| {
                let clips = panel.model.update(cx, |model, cx| model.add_group_from(topic, cx));
                let (clips, folder) = (count(clips as u32, "clip"), text(topic.label()));
                panel.tell(t!("Moved {clips} to {folder}", clips, folder), true, cx);
            });
        });
        let menu = Menu::build().item(make.icon(Icon::FolderAdd)).open(window, cx);
        Overlay::show(menu, at, self, cx);
    }

    /// The apps most clips come from.
    fn apps(&self, theme: &Theme, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        let apps = self.model.read(cx).apps_by_count();
        let more = apps.len() > APPS;
        let shown: Vec<(AppId, SharedString)> = apps
            .iter()
            .take(if more { APPS - 1 } else { APPS })
            .map(|app| (app.id, t!("From {app}", app = app.name).into()))
            .collect();
        if shown.is_empty() {
            return None;
        }
        let icons = shown.into_iter().map(|(app, name)| {
            let active = self.spot == Spot::App(app);
            row()
                .id(("app", app.0 as usize))
                .role(gpui::Role::Button)
                .aria_label(name.clone())
                .flex_none()
                .size(px(28.))
                .justify_center()
                .rounded(px(9.))
                .cursor_pointer()
                .map(|button| match active {
                    true => button.bg(theme.chip).shadow_sm(),
                    false => button.hover(|style| style.bg(theme.field)),
                })
                .tooltip(Tooltip::build(name, ""))
                .child(app_icon(Some(app), Icon::Apps, 22., false, &self.model, window, cx))
                .on_click(cx.listener(move |this, _, _, cx| {
                    let spot = if active { Spot::Latest } else { Spot::App(app) };
                    this.set_spot(spot, cx);
                }))
        });
        let icons: Vec<_> = icons.collect();
        let more = more.then(|| {
            IconButton::new("more-apps", Icon::More, t!("More apps")).size(28.).on_click(cx.listener(
                |this, event: &ClickEvent, window, cx| this.show_apps(event.position(), window, cx),
            ))
        });
        Some(
            column()
                .flex_none()
                .pb(px(8.))
                .child(title(t!("Apps"), theme))
                .child(row().px(px(6.)).gap(px(1.6)).children(icons).children(more)),
        )
    }

    fn show_apps(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let apps: Vec<(AppId, SharedString)> = self
            .model
            .read(cx)
            .apps_by_count()
            .iter()
            .map(|app| (app.id, app.name.to_string().into()))
            .collect();
        let side = (18. * window.scale_factor()).round() as u32;
        let panel = cx.entity();
        let items: Vec<Item> = apps
            .into_iter()
            .map(|(app, name)| {
                let panel = panel.clone();
                let picture = self.model.update(cx, |model, cx| model.icon(app, side, cx));
                let item = Item::new(name, move |_, cx| {
                    panel.update(cx, |panel, cx| panel.set_spot(Spot::App(app), cx));
                });
                item.picture(picture).checked(self.spot == Spot::App(app))
            })
            .collect();
        let menu = Menu::build().filter(t!("Show clips from")).width(px(230.)).items(items).open(window, cx);
        Overlay::show(menu, at, self, cx);
    }

    fn toolbar(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let model = self.model.read(cx);
        let (paused, stacking) = (model.settings().capture.paused, model.stack_in_use().is_some());
        let shortcuts = &model.settings().shortcuts;
        let (shot_keys, stack_keys) = (shortcuts.screenshot.clone(), shortcuts.toggle_stack.clone());
        let has_news = model.updates().newer.is_some();
        let (settings, page) = match has_news {
            true => (t!("Settings: a new version is out"), SettingsPage::About),
            false => (t!("Settings"), SettingsPage::General),
        };
        let pause = match paused {
            true => IconButton::new("pause", Icon::Play, t!("Record again")).active(true),
            false => IconButton::new("pause", Icon::Pause, t!("Pause recording"))
                .about(t!("What you copy after that is not kept.")),
        };
        let stack = match stacking {
            true => IconButton::new("stack", Icon::Stack, t!("End the stack")).active(true),
            false => IconButton::new("stack", Icon::Stack, t!("Collect a stack"))
                .about(t!("Copy several things, then paste them one after another.")),
        };
        row()
            .flex_none()
            .h(px(43.))
            .px(px(8.))
            .border_t_1()
            .border_color(theme.line)
            .child(
                div()
                    .relative()
                    .child(
                        IconButton::new("settings", Icon::Settings, settings)
                            .keys("secondary-,")
                            .on_click(cx.listener(move |_, _, _, cx| cx.emit(Request::Settings(page)))),
                    )
                    .when(has_news, |button| {
                        button.child(news_dot(theme).absolute().top(px(5.)).right(px(4.)))
                    }),
            )
            .child(stack.keys(stack_keys).on_click(cx.listener(|this, _, _, cx| this.toggle_stack(cx))))
            .when(Purpose::Picture.is_available(), |bar| {
                bar.child(
                    IconButton::new("screenshot", Icon::Screenshot, t!("Take a screenshot"))
                        .keys(shot_keys)
                        .on_click(cx.listener(|_, _, _, cx| cx.emit(Request::Screenshot(Purpose::Picture)))),
                )
            })
            .child(pause.on_click(cx.listener(|this, _, _, cx| this.toggle_pause(cx))))
            .child(div().flex_1())
            .child(
                IconButton::new("view", Icon::Sidebar, t!("Compact view"))
                    .about(t!("A short menu at the pointer."))
                    .keys("secondary-b")
                    .on_click(cx.listener(|this, _, window, cx| this.switch_view(window, cx))),
            )
    }
}

/// The groups that are worth a row: one clip is no group, and too many are no overview.
fn shown_topics(topics: impl Iterator<Item = (Topic, u32)>) -> impl Iterator<Item = (Topic, u32)> {
    const ROWS: usize = 8;
    topics.filter(|(_, clips)| *clips > 1).take(ROWS)
}

fn title(text: &'static str, theme: &Theme) -> Div {
    row()
        .flex_none()
        .justify_between()
        .h(px(36.))
        .pt(px(8.))
        .pl(px(9.))
        .pr(px(5.))
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.ink3)
        .child(text)
}

fn add_folders(
    parent: Option<GroupId>,
    level: usize,
    groups: &[Group],
    folded: &[GroupId],
    branches: &mut Vec<Branch>,
) {
    for group in groups::inside(parent, groups) {
        let has_inner = groups::inside(Some(group.id), groups).next().is_some();
        let open = has_inner.then(|| !folded.contains(&group.id));
        let count = groups::count_all(group.id, groups);
        branches.push(Branch { spot: Spot::Folder(group.id), level, open, count });
        if open == Some(true) {
            add_folders(Some(group.id), level + 1, groups, folded, branches);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(id: i64, parent: Option<i64>, count: u32) -> Group {
        Group {
            id: GroupId(id),
            name: "Work".into(),
            color: Default::default(),
            parent: parent.map(GroupId),
            position: 0,
            count,
            auto: false,
        }
    }

    fn folders(folded: &[GroupId]) -> Vec<(i64, usize, Option<bool>, u32)> {
        let groups = [group(1, None, 5), group(2, Some(1), 3), group(3, Some(2), 2), group(4, None, 1)];
        let mut branches = Vec::new();
        add_folders(None, 0, &groups, folded, &mut branches);
        let shown = branches.into_iter().filter_map(|branch| match branch.spot {
            Spot::Folder(group) => Some((group.0, branch.level, branch.open, branch.count)),
            _ => None,
        });
        shown.collect()
    }

    #[test]
    fn folders_are_listed_with_what_is_inside() {
        let all = [(1, 0, Some(true), 10), (2, 1, Some(true), 5), (3, 2, None, 2), (4, 0, None, 1)];
        assert_eq!(folders(&[]), all);
    }

    #[test]
    fn folded_folders_hide_what_is_inside_but_still_count_it() {
        assert_eq!(folders(&[GroupId(1)]), [(1, 0, Some(false), 10), (4, 0, None, 1)]);
        assert_eq!(folders(&[GroupId(2)])[1], (2, 1, Some(false), 5));
    }
}
