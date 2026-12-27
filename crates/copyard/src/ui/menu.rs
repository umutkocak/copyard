//! A menu for context menus, action lists and pickers. With a filter field it doubles as
//! a small command palette.

use std::{f32::consts::PI, rc::Rc, sync::Arc};

use copyard_core::{search, t};
use gpui::{
    AnyElement, App, AppContext, Bounds, Context, Corners, DismissEvent, Entity, EventEmitter, FocusHandle,
    Focusable, Hsla, InteractiveElement, IntoElement, KeyBinding, ParentElement, Pixels, Render, RenderImage,
    ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Subscription, TransformationMatrix,
    Window, actions, canvas, div, fill, img, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder, px, radians, size,
};
use gpui_base::input::{InputEvent, InputState};

use super::{FONT, Icon, column, cut::reaches_out, is_second, key_caps, keys::key_cap, overlay, row};
use crate::theme::ActiveTheme;

/// How high all lines of a menu may be together. Enough for what can be done with a clip.
const MOST: Pixels = px(460.);

/// Height of the filter field with the line below it.
const FILTER: Pixels = px(39.);

const RADIUS: Pixels = px(12.);

/// How far the lines vanish at an edge behind which there are more of them. Less than a line, so
/// the one the keyboard is on can be read.
const FADE: Pixels = px(26.);

/// The arrow at such an edge, on ground without any lines.
const ARROW: Pixels = px(12.);

actions!(menu, [Next, Previous, Choose, Dismiss]);

pub fn bind_keys(cx: &mut App) {
    for context in ["Menu", "Menu > Input"] {
        cx.bind_keys([
            KeyBinding::new("down", Next, Some(context)),
            KeyBinding::new("tab", Next, Some(context)),
            KeyBinding::new("up", Previous, Some(context)),
            KeyBinding::new("shift-tab", Previous, Some(context)),
            KeyBinding::new("enter", Choose, Some(context)),
            KeyBinding::new("escape", Dismiss, Some(context)),
        ]);
    }
}

type Run = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone)]
enum Lead {
    Icon(Icon),
    Dot(Hsla),
    Picture(Arc<RenderImage>),
}

/// One line of a menu.
#[derive(Clone)]
pub struct Item {
    lead: Option<Lead>,
    label: SharedString,
    /// Words that find the line although it does not show them.
    also: &'static str,
    keys: SharedString,
    checked: bool,
    danger: bool,
    /// Nesting level, for folders inside folders.
    level: usize,
    run: Run,
}

impl Item {
    pub fn new(label: impl Into<SharedString>, run: impl Fn(&mut Window, &mut App) + 'static) -> Item {
        Item {
            lead: None,
            label: label.into(),
            also: "",
            keys: SharedString::default(),
            checked: false,
            danger: false,
            level: 0,
            run: Rc::new(run),
        }
    }

    pub fn icon(mut self, icon: Icon) -> Self {
        self.lead = Some(Lead::Icon(icon));
        self
    }

    pub fn dot(mut self, color: Hsla) -> Self {
        self.lead = Some(Lead::Dot(color));
        self
    }

    /// The icon of an app. Without one, a plain sign for apps.
    pub fn picture(mut self, picture: Option<Arc<RenderImage>>) -> Self {
        self.lead = Some(picture.map_or(Lead::Icon(Icon::Apps), Lead::Picture));
        self
    }

    pub fn also(mut self, words: &'static str) -> Self {
        self.also = words;
        self
    }

    pub fn keys(mut self, keys: impl Into<SharedString>) -> Self {
        self.keys = keys.into();
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    pub fn level(mut self, level: usize) -> Self {
        self.level = level;
        self
    }
}

#[derive(Clone)]
enum Entry {
    Section(SharedString),
    Line,
    Item(Item),
}

pub struct Menu {
    entries: Vec<Entry>,
    /// Indexes of the entries the filter lets through.
    visible: Vec<usize>,
    cursor: Option<usize>,
    filter: Option<Entity<InputState>>,
    width: Pixels,
    focus: FocusHandle,
    return_focus: Option<FocusHandle>,
    scroll: ScrollHandle,
    _filter_changes: Option<Subscription>,
}

impl EventEmitter<DismissEvent> for Menu {}

impl Focusable for Menu {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.filter {
            Some(filter) => filter.focus_handle(cx),
            None => self.focus.clone(),
        }
    }
}

/// Collects the lines of a [`Menu`].
#[derive(Default)]
pub struct Builder {
    entries: Vec<Entry>,
    filter: Option<SharedString>,
    width: Option<Pixels>,
    start_at_checked: bool,
}

impl Builder {
    pub fn section(mut self, title: impl Into<SharedString>) -> Self {
        self.entries.push(Entry::Section(title.into()));
        self
    }

    pub fn line(mut self) -> Self {
        self.entries.push(Entry::Line);
        self
    }

    pub fn item(mut self, item: Item) -> Self {
        self.entries.push(Entry::Item(item));
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = Item>) -> Self {
        self.entries.extend(items.into_iter().map(Entry::Item));
        self
    }

    /// Adds a field at the top that filters the lines while typing.
    pub fn filter(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.filter = Some(placeholder.into());
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Starts on the line that is checked, for menus that show a choice.
    pub fn start_at_checked(mut self) -> Self {
        self.start_at_checked = true;
        self
    }

    /// Creates the menu and gives it the focus. The focus goes back when it closes.
    pub fn open(self, window: &mut Window, cx: &mut App) -> Entity<Menu> {
        let return_focus = window.focused(cx);
        let menu = cx.new(|cx| {
            let filter = self
                .filter
                .map(|placeholder| cx.new(|cx| InputState::new(window, cx).placeholder(placeholder)));
            let filter_changes = filter.as_ref().map(|filter| {
                cx.subscribe(filter, |menu: &mut Menu, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        menu.apply_filter(cx);
                    }
                })
            });
            let mut menu = Menu {
                visible: (0..self.entries.len()).collect(),
                entries: self.entries,
                cursor: None,
                width: self.width.unwrap_or(px(250.)),
                focus: cx.focus_handle(),
                return_focus,
                scroll: ScrollHandle::new(),
                _filter_changes: filter_changes,
                filter,
            };
            if menu.filter.is_some() {
                menu.cursor = menu.next_item(None, 1);
            }
            if self.start_at_checked {
                let checked = |entry: &Entry| matches!(entry, Entry::Item(item) if item.checked);
                let start = menu.entries.iter().position(checked).or(menu.cursor);
                menu.go_to(start);
            }
            menu
        });
        window.focus(&menu.focus_handle(cx), cx);
        menu
    }
}

impl Menu {
    pub fn build() -> Builder {
        Builder::default()
    }

    fn apply_filter(&mut self, cx: &mut Context<Self>) {
        let words = self.filter.as_ref().map(|filter| search::fold_without_marks(&filter.read(cx).value()));
        let words = words.unwrap_or_default();
        let matches = |entry: &Entry| match entry {
            Entry::Item(item) => {
                let label = search::fold_without_marks(&item.label);
                let also = search::fold_without_marks(item.also);
                words.split_whitespace().all(|word| label.contains(word) || also.contains(word))
            }
            // Titles and lines only help while the list is whole.
            _ => words.trim().is_empty(),
        };
        self.visible = (0..self.entries.len()).filter(|index| matches(&self.entries[*index])).collect();
        self.go_to(self.next_item(None, 1));
        cx.notify();
    }

    fn is_item(&self, position: usize) -> bool {
        self.visible.get(position).is_some_and(|index| matches!(self.entries[*index], Entry::Item(_)))
    }

    /// The next position with an item, going around at the ends.
    fn next_item(&self, from: Option<usize>, step: isize) -> Option<usize> {
        let count = self.visible.len() as isize;
        let start = from.map_or(if step > 0 { -1 } else { count }, |position| position as isize);
        (1..=count)
            .map(|distance| (start + step * distance).rem_euclid(count) as usize)
            .find(|position| self.is_item(*position))
    }

    fn step(&mut self, step: isize, cx: &mut Context<Self>) {
        self.go_to(self.next_item(self.cursor, step));
        cx.notify();
    }

    /// Moves the keyboard to a line, and scrolls a little farther than there because the lines
    /// vanish at the edges.
    fn go_to(&mut self, position: Option<usize>) {
        let before = std::mem::replace(&mut self.cursor, position);
        let Some(position) = position else { return };
        let last = self.visible.len().saturating_sub(1);
        let beyond =
            if Some(position) > before { (position + 2).min(last) } else { position.saturating_sub(2) };
        self.scroll.scroll_to_item(beyond);
    }

    fn choose(&mut self, position: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Entry::Item(item)) = self.visible.get(position).map(|index| &self.entries[*index]) else {
            return;
        };
        let run = item.run.clone();
        self.dismiss(window, cx);
        // After this update, so the action can use the view that owns the menu.
        window.defer(cx, move |window, cx| run(window, cx));
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = self.return_focus.take() {
            window.focus(&focus, cx);
        }
        cx.emit(DismissEvent);
    }

    fn render_item(&self, position: usize, item: &Item, cx: &mut Context<Self>) -> AnyElement {
        let theme = *cx.theme();
        let active = self.cursor == Some(position);
        let text = if item.danger { theme.danger } else { theme.ink };
        row()
            .id(position)
            .debug_selector(|| format!("menu: {}", item.label))
            .role(gpui::Role::MenuItem)
            .aria_label(item.label.clone())
            .flex_none()
            .gap(px(9.))
            .h(px(30.))
            .pl(px(9. + 14. * item.level as f32))
            .pr(px(8.))
            .rounded(px(7.))
            .text_size(px(13.))
            .text_color(text)
            .when(active, |line| line.bg(if item.danger { theme.danger.opacity(0.12) } else { theme.field }))
            .on_hover(cx.listener(move |menu, hovered: &bool, _, cx| {
                if *hovered && menu.cursor != Some(position) {
                    menu.cursor = Some(position);
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |menu, click, window, cx| {
                if !is_second(click) {
                    menu.choose(position, window, cx);
                }
            }))
            .when_some(item.lead.clone(), |line, lead| match lead {
                Lead::Icon(icon) => line.child(icon.size(px(17.)).text_color(if item.danger {
                    theme.danger
                } else {
                    theme.ink2
                })),
                Lead::Dot(color) => line.child(
                    row().size(px(17.)).justify_center().child(div().size(px(9.)).rounded_full().bg(color)),
                ),
                Lead::Picture(picture) => line.child(img(picture).flex_none().size(px(18.))),
            })
            .child(div().flex_1().min_w_0().truncate().child(item.label.clone()))
            .when(item.checked, |line| line.child(Icon::Check.size(px(16.)).text_color(theme.accent_ink)))
            .when(!item.keys.is_empty(), |line| {
                let caps = key_caps(&item.keys).into_iter().map(|key| key_cap(key, cx));
                line.child(row().flex_none().gap(px(2.)).children(caps))
            })
            .into_any_element()
    }
}

/// Lets the lines vanish into the `ground` where they go on behind an edge, below an arrow in the
/// color `ink`. `corners` are those of the place the lines have.
fn vanishing(
    lines: &ScrollHandle,
    ground: Hsla,
    ink: Hsla,
    corners: Corners<Pixels>,
) -> impl IntoElement + use<> {
    let lines = lines.clone();
    let paint = move |place: Bounds<Pixels>, _, window: &mut Window, cx: &mut App| {
        let above = -lines.offset().y;
        let below = lines.max_offset().y - above;
        let shade = |angle| {
            let solid = linear_color_stop(ground, ARROW / FADE);
            linear_gradient(angle, solid, linear_color_stop(ground.opacity(0.), 1.))
        };
        let arrow = |top: Pixels, turn: f32, shown: Pixels, window: &mut Window| {
            let bounds = Bounds::new(point(place.center().x - ARROW / 2., top), size(ARROW, ARROW));
            let center = bounds.center().scale(window.scale_factor());
            let turned = TransformationMatrix::unit()
                .translate(center)
                .rotate(radians(turn))
                .translate(point(-center.x, -center.y));
            let ink = ink.opacity(shown / FADE);
            // Without its arrow the menu is as good as with it.
            let _ = window.paint_svg(bounds, Icon::ChevronDown.path().into(), None, turned, ink, cx);
        };
        let (high, low) = (above.clamp(px(0.), FADE), below.clamp(px(0.), FADE));
        let width = place.size.width;
        if high > px(0.) {
            let corners = Corners { bottom_left: px(0.), bottom_right: px(0.), ..corners };
            let edge = Bounds::new(place.origin, size(width, high));
            window.paint_quad(fill(edge, shade(180.)).corner_radii(corners));
            arrow(place.top() + px(1.), PI, high, window);
        }
        if low > px(0.) {
            let corners = Corners { top_left: px(0.), top_right: px(0.), ..corners };
            let edge = Bounds::new(point(place.left(), place.bottom() - low), size(width, low));
            window.paint_quad(fill(edge, shade(0.)).corner_radii(corners));
            arrow(place.bottom() - ARROW - px(1.), 0., low, window);
        }
    };
    canvas(|_, _, _| (), paint).absolute().inset_0()
}

impl Render for Menu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let has_filter = self.filter.is_some();
        let room =
            window.viewport_size().height - 2. * overlay::MARGIN - if has_filter { FILTER } else { px(0.) };
        // Inside the border.
        let inner = RADIUS - px(1.);
        let corners = Corners {
            top_left: if has_filter { px(0.) } else { inner },
            top_right: if has_filter { px(0.) } else { inner },
            bottom_right: inner,
            bottom_left: inner,
        };
        let lines: Vec<AnyElement> = self
            .visible
            .iter()
            .enumerate()
            .map(|(position, index)| match &self.entries[*index] {
                Entry::Section(title) => div()
                    .flex_none()
                    .px(px(9.))
                    .pt(px(if position == 0 { 5. } else { 9. }))
                    .pb(px(3.))
                    .text_size(px(11.5))
                    .text_color(theme.ink3)
                    .child(title.clone())
                    .into_any_element(),
                Entry::Line => {
                    div().flex_none().mx(px(9.)).my(px(4.)).h(px(1.)).bg(theme.line).into_any_element()
                }
                Entry::Item(item) => self.render_item(position, item, cx),
            })
            .collect();
        let empty = lines.is_empty();
        column()
            .id("menu")
            .key_context("Menu")
            .track_focus(&self.focus)
            .role(gpui::Role::Menu)
            .occlude()
            .on_action(cx.listener(|menu, _: &Next, _, cx| menu.step(1, cx)))
            .on_action(cx.listener(|menu, _: &Previous, _, cx| menu.step(-1, cx)))
            .on_action(cx.listener(|menu, _: &Dismiss, window, cx| menu.dismiss(window, cx)))
            .on_action(cx.listener(|menu, _: &Choose, window, cx| {
                if let Some(position) = menu.cursor {
                    menu.choose(position, window, cx);
                }
            }))
            .on_mouse_down_out(cx.listener(|menu, _, window, cx| {
                cx.stop_propagation();
                menu.dismiss(window, cx);
            }))
            .w(self.width)
            .rounded(RADIUS)
            .bg(theme.popover)
            .border_1()
            .border_color(theme.line)
            .shadow_lg()
            .font_family(FONT)
            .child(reaches_out(RADIUS))
            .when_some(self.filter.clone(), |menu, filter| {
                menu.child(
                    row()
                        .gap(px(8.))
                        .h(FILTER)
                        .px(px(13.))
                        .border_b_1()
                        .border_color(theme.line)
                        .text_size(px(13.))
                        .text_color(theme.ink)
                        .child(Icon::Search.size(px(16.)).text_color(theme.ink3))
                        .child(div().flex_1().child(gpui_base::Input::new(&filter))),
                )
            })
            .child(
                div()
                    .relative()
                    .child(
                        column()
                            .id("lines")
                            .p(px(5.))
                            .max_h(room.min(MOST))
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .children(lines)
                            .when(empty, |list| {
                                list.child(
                                    row()
                                        .h(px(34.))
                                        .px(px(9.))
                                        .text_size(px(13.))
                                        .text_color(theme.ink3)
                                        .child(t!("Nothing found")),
                                )
                            }),
                    )
                    .child(vanishing(&self.scroll, theme.popover, theme.ink3, corners)),
            )
    }
}

#[cfg(all(test, feature = "snapshots"))]
mod tests {
    use copyard_core::settings::Settings;
    use gpui::TestAppContext;

    use super::*;
    use crate::testing;

    struct Stage(Entity<Menu>);

    impl Render for Stage {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(self.0.clone())
        }
    }

    #[gpui::test]
    fn the_line_the_keyboard_is_on_never_vanishes(cx: &mut TestAppContext) {
        const LINES: usize = 40;
        testing::model(Settings::default(), |_| {}, cx);
        let (stage, cx) = cx.add_window_view(|window, cx| {
            let lines = (0..LINES).map(|line| Item::new(format!("Line {line}"), |_, _| {}));
            Stage(Menu::build().filter("Find").items(lines).open(window, cx))
        });
        let menu = stage.read_with(cx, |stage, _| stage.0.clone());
        // More steps than lines, because it goes around at the ends.
        for key in ["down"; LINES + 3].into_iter().chain(["up"; LINES + 3]) {
            cx.simulate_keystrokes(key);
            menu.read_with(cx, |menu, _| {
                let (at, place) = (menu.cursor.unwrap(), menu.scroll.bounds());
                let line = menu.scroll.bounds_for_item(at).unwrap() + menu.scroll.offset();
                let shade = |is_end| if is_end { px(0.) } else { FADE };
                assert!(line.top() >= place.top() + shade(at == 0), "{key} to line {at}");
                assert!(line.bottom() <= place.bottom() - shade(at == LINES - 1), "{key} to line {at}");
            });
        }
    }
}
