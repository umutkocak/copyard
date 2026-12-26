//! A button with a menu, for choices that need more room than a row has.

use std::rc::Rc;

use gpui::{
    Anchor, AnchoredPositionMode, App, Bounds, DismissEvent, ElementId, Entity, InteractiveElement,
    IntoElement, ParentElement, Point, RenderOnce, Role, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, anchored, deferred, div, point, prelude::FluentBuilder, px, size,
};

use super::{
    Icon, focus_ring,
    menu::{Builder, Item, Menu},
    row,
};
use crate::theme::ActiveTheme;

const HEIGHT: f32 = 30.;

type Build = Rc<dyn Fn(Builder, &mut Window, &mut App) -> Builder>;

/// A button that shows what is chosen and opens a menu with everything else.
#[derive(IntoElement)]
pub struct Select {
    id: ElementId,
    label: SharedString,
    shown: SharedString,
    icon: Option<Icon>,
    /// Nothing is chosen yet, so `shown` only says what to do.
    empty: bool,
    menu_width: f32,
    build: Build,
}

/// The menu while it is open.
#[derive(Default)]
struct OpenMenu(Option<(Entity<Menu>, Subscription)>);

impl Select {
    /// A choice between `options`. `label` is for screen readers.
    pub fn new<T: Copy + PartialEq + 'static>(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = (T, SharedString)>,
        value: T,
        on_change: impl Fn(T, &mut Window, &mut App) + 'static,
    ) -> Select {
        let options: Vec<(T, SharedString)> = options.into_iter().collect();
        let shown = options.iter().find(|(other, _)| *other == value).map(|(_, name)| name.clone());
        let on_change = Rc::new(on_change);
        Select::menu(id, label, shown.unwrap_or_default(), move |menu, _, _| {
            menu.items(options.iter().map(|(option, name)| {
                let (option, on_change) = (*option, on_change.clone());
                Item::new(name.clone(), move |window, cx| on_change(option, window, cx))
                    .checked(option == value)
            }))
        })
    }

    /// A button for a menu with lines of its own.
    pub fn menu(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        shown: impl Into<SharedString>,
        build: impl Fn(Builder, &mut Window, &mut App) -> Builder + 'static,
    ) -> Select {
        Select {
            id: id.into(),
            label: label.into(),
            shown: shown.into(),
            icon: None,
            empty: false,
            menu_width: 200.,
            build: Rc::new(build),
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn empty(mut self, empty: bool) -> Self {
        self.empty = empty;
        self
    }

    pub fn menu_width(mut self, width: f32) -> Self {
        self.menu_width = width;
        self
    }
}

impl RenderOnce for Select {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let state = window.use_keyed_state((self.id.clone(), "menu"), cx, |_, _| OpenMenu::default());
        let menu = state.read(cx).0.as_ref().map(|(menu, _)| menu.clone());
        let open = menu.is_some();
        let (build, menu_width) = (self.build, self.menu_width);
        let button = row()
            .id(self.id.clone())
            .role(Role::ComboBox)
            .aria_label(self.label)
            .aria_value(self.shown.clone())
            .aria_expanded(open);
        focus_ring(button, &self.id, window, cx)
            .relative()
            .flex_none()
            .m(px(-2.))
            .rounded(px(10.))
            .on_click(move |_, window, cx| {
                let menu = Menu::build().width(px(menu_width));
                let menu = build(menu, window, cx).start_at_checked().open(window, cx);
                state.update(cx, |state, cx| {
                    let closed = cx.subscribe(&menu, |state: &mut OpenMenu, _, _: &DismissEvent, cx| {
                        state.0 = None;
                        cx.notify();
                    });
                    state.0 = Some((menu, closed));
                    cx.notify();
                });
            })
            .child(
                row()
                    .justify_between()
                    .gap(px(6.))
                    .h(px(HEIGHT))
                    .pl(px(11.))
                    .pr(px(8.))
                    .rounded(px(8.))
                    .cursor_pointer()
                    .bg(if open { theme.line_strong } else { theme.field })
                    .hover(|style| style.bg(theme.line_strong))
                    .text_size(px(13.))
                    .text_color(if self.empty { theme.ink2 } else { theme.ink })
                    .when_some(self.icon, |button, icon| {
                        button.child(icon.size(px(16.)).text_color(theme.ink2))
                    })
                    .child(div().flex_1().min_w_0().truncate().child(self.shown))
                    .child(Icon::ChevronDown.size(px(14.)).text_color(theme.ink2)),
            )
            .when_some(menu, |button, menu| {
                // Below the button, or above it where the window ends.
                let edge = Bounds::new(Point::default(), size(px(0.), px(HEIGHT)));
                let menu = anchored()
                    .position_mode(AnchoredPositionMode::Local)
                    .attach(edge, Anchor::BottomRight)
                    .anchor(Anchor::TopRight)
                    .offset(point(px(0.), px(5.)))
                    .snap_to_window_with_margin(px(8.))
                    .child(menu);
                button.child(div().absolute().top_0().right_0().child(deferred(menu).with_priority(2)))
            })
    }
}
