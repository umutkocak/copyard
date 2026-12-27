//! Menus and forms about groups, which the interface calls folders.

use std::rc::Rc;

use copyard_core::{ClipId, Group, GroupColor, GroupId, t};
use gpui::{App, Context, Entity, Pixels, Point, Render, SharedString, Window, px};

use crate::{
    clip::words::count,
    model::Model,
    theme::ActiveTheme,
    ui::{
        HasOverlay, Icon, Overlay,
        form::Form,
        menu::{Item, Menu},
    },
};

/// Clips on their way to a group, held with the mouse.
#[derive(Clone)]
pub struct DraggedClips(pub Vec<ClipId>);

/// How deep a group is nested.
pub fn level(group: &Group, groups: &[Group]) -> usize {
    let mut level = 0;
    let mut parent = group.parent;
    // The limit only matters if the database is broken.
    while let Some(id) = parent.filter(|_| level < 16) {
        level += 1;
        parent = groups.iter().find(|group| group.id == id).and_then(|group| group.parent);
    }
    level
}

/// The groups directly in `parent`, or at the top with `None`.
pub fn inside(parent: Option<GroupId>, groups: &[Group]) -> impl Iterator<Item = &Group> {
    groups.iter().filter(move |group| group.parent == parent)
}

/// Whether `group` is `other` or somewhere inside it.
pub fn is_within(group: GroupId, other: GroupId, groups: &[Group]) -> bool {
    let mut next = Some(group);
    // The limit only matters if the database is broken.
    for _ in 0..16 {
        let Some(id) = next else { return false };
        if id == other {
            return true;
        }
        next = groups.iter().find(|group| group.id == id).and_then(|group| group.parent);
    }
    false
}

/// Clips in a group and in all groups inside it.
pub fn count_all(group: GroupId, groups: &[Group]) -> u32 {
    groups.iter().filter(|other| is_within(other.id, group, groups)).map(|other| other.count).sum()
}

/// The colour for the next new group: the first one that is not used yet.
pub fn next_color(groups: &[Group]) -> GroupColor {
    GroupColor::next(&groups.iter().map(|group| group.color).collect::<Vec<_>>())
}

/// Opens the list of groups to put `clips` into one.
pub fn show_picker<V>(
    owner: &mut V,
    clips: Vec<ClipId>,
    at: Point<Pixels>,
    model: &Entity<Model>,
    window: &mut Window,
    cx: &mut Context<V>,
) where
    V: HasOverlay + Render + 'static,
{
    let theme = *cx.theme();
    let state = model.read(cx);
    let current = clips.first().and_then(|clip| state.detail(*clip)).and_then(|detail| detail.row.group);
    let clips: Rc<[ClipId]> = clips.into();
    let file = |group: Option<GroupId>| {
        let (model, clips) = (model.clone(), clips.clone());
        move |_: &mut Window, cx: &mut App| {
            model.update(cx, |model, cx| model.file(clips.to_vec(), group, cx));
        }
    };
    let groups = state.groups().iter().map(|group| {
        Item::new(group.name.to_string(), file(Some(group.id)))
            .dot(theme.group(group.color))
            .level(level(group, state.groups()))
            .checked(current == Some(group.id))
    });
    let owner_view = cx.entity();
    let mut menu = Menu::build().filter(t!("Move to folder")).width(px(250.)).items(groups);
    if !state.groups().is_empty() {
        menu = menu.line();
    }
    if current.is_some() {
        menu = menu.item(Item::new(t!("Take out of the folder"), file(None)).icon(Icon::Dismiss));
    }
    menu = menu.item(
        Item::new(t!("New folder"), {
            let (model, clips) = (model.clone(), clips.clone());
            move |window, cx| {
                owner_view.update(cx, |owner, cx| {
                    show_new_group(owner, clips.to_vec(), None, at, &model, window, cx);
                });
            }
        })
        .icon(Icon::Add),
    );
    let menu = menu.open(window, cx);
    Overlay::show(menu, at, owner, cx);
}

/// Opens the form for a new group and puts `clips` into it.
pub fn show_new_group<V>(
    owner: &mut V,
    clips: Vec<ClipId>,
    parent: Option<GroupId>,
    at: Point<Pixels>,
    model: &Entity<Model>,
    window: &mut Window,
    cx: &mut Context<V>,
) where
    V: HasOverlay + Render + 'static,
{
    let title: SharedString = match clips.len() {
        0 => t!("New folder").into(),
        number => t!("New folder for {clips}", clips = count(number as u32, "clip")).into(),
    };
    let color = next_color(model.read(cx).groups());
    let model = model.clone();
    let form = Form::build(title)
        .placeholder(t!("Name, such as Work or Recipes"))
        .color(color)
        .save(t!("Create"))
        .open(
            move |entry, cx| {
                model.update(cx, |model, cx| model.add_group_for(entry.text, entry.color, parent, clips, cx));
            },
            window,
            cx,
        );
    Overlay::show(form, at, owner, cx);
}

/// Opens the menu of one group. The owner has a way to take the group back after `delete`.
pub fn show_menu<V>(
    owner: &mut V,
    group: GroupId,
    at: Point<Pixels>,
    delete: impl Fn(&mut Window, &mut App) + 'static,
    model: &Entity<Model>,
    window: &mut Window,
    cx: &mut Context<V>,
) where
    V: HasOverlay + Render + 'static,
{
    let Some(group) = model.read(cx).group(group).cloned() else { return };
    let id = group.id;
    let owner_view = cx.entity();
    let edit = {
        let (model, owner, group) = (model.clone(), owner_view.clone(), group.clone());
        move |window: &mut Window, cx: &mut App| {
            owner.update(cx, |owner, cx| show_editor(owner, &group, at, &model, window, cx));
        }
    };
    let add = {
        let (model, owner) = (model.clone(), owner_view);
        move |window: &mut Window, cx: &mut App| {
            owner.update(cx, |owner, cx| {
                show_new_group(owner, Vec::new(), Some(id), at, &model, window, cx);
            });
        }
    };
    let toggle_auto = {
        let (model, auto) = (model.clone(), group.auto);
        move |_: &mut Window, cx: &mut App| {
            model.update(cx, |model, cx| model.set_group_auto(id, !auto, cx));
        }
    };
    let menu = Menu::build()
        .width(px(270.))
        .item(Item::new(t!("Name and color"), edit).icon(Icon::Rename))
        .item(Item::new(t!("New folder inside"), add).icon(Icon::FolderAdd))
        .item(
            Item::new(t!("File similar clips by itself"), toggle_auto)
                .icon(Icon::Sparkle)
                .checked(group.auto),
        )
        .line()
        .item(Item::new(t!("Delete folder, keep its clips"), delete).icon(Icon::Delete).danger())
        .open(window, cx);
    Overlay::show(menu, at, owner, cx);
}

fn show_editor<V>(
    owner: &mut V,
    group: &Group,
    at: Point<Pixels>,
    model: &Entity<Model>,
    window: &mut Window,
    cx: &mut Context<V>,
) where
    V: HasOverlay + Render + 'static,
{
    let (id, model) = (group.id, model.clone());
    let form = Form::build(t!("Name and color")).text(group.name.to_string()).color(group.color);
    let form = form.keep_changes().open(
        move |entry, cx| {
            model.update(cx, |model, cx| model.update_group(id, entry.text, entry.color, cx));
        },
        window,
        cx,
    );
    Overlay::show(form, at, owner, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn group(id: i64, parent: Option<i64>, color: GroupColor) -> Group {
        Group {
            id: GroupId(id),
            name: "Work".into(),
            color,
            parent: parent.map(GroupId),
            position: 0,
            count: 0,
            auto: false,
        }
    }

    #[test]
    fn nesting_is_counted() {
        let groups = [
            group(1, None, GroupColor::Blue),
            group(2, Some(1), GroupColor::Blue),
            group(3, Some(2), GroupColor::Blue),
        ];
        assert_eq!(groups.each_ref().map(|group| level(group, &groups)), [0, 1, 2]);
        // A circle in a broken database must not hang the app.
        let circle = [group(1, Some(2), GroupColor::Blue), group(2, Some(1), GroupColor::Blue)];
        assert_eq!(level(&circle[0], &circle), 16);
        assert!(!is_within(GroupId(1), GroupId(3), &circle));
    }

    #[test]
    fn counts_include_what_is_inside() {
        let mut groups = [
            group(1, None, GroupColor::Blue),
            group(2, Some(1), GroupColor::Blue),
            group(3, Some(2), GroupColor::Blue),
            group(4, None, GroupColor::Blue),
        ];
        groups.iter_mut().zip([1, 10, 100, 1_000]).for_each(|(group, count)| group.count = count);
        assert_eq!([1, 2, 3, 4].map(|id| count_all(GroupId(id), &groups)), [111, 110, 100, 1_000]);
        assert!(is_within(GroupId(3), GroupId(1), &groups));
        assert!(!is_within(GroupId(1), GroupId(3), &groups));
        assert_eq!(inside(None, &groups).map(|group| group.id.0).collect::<Vec<_>>(), [1, 4]);
    }

    #[test]
    fn new_groups_get_unused_colors() {
        assert_eq!(next_color(&[]), GroupColor::Blue);
        assert_eq!(next_color(&[group(1, None, GroupColor::Blue)]), GroupColor::Orange);
        let all = GroupColor::ALL.map(|color| group(color as i64, None, color));
        assert_eq!(next_color(&all), GroupColor::Orange);
    }
}
