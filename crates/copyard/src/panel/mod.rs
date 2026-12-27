//! The popup that opens with the shortcut. It has two views: the hybrid one with folders,
//! cards and the details of a clip side by side, and the compact one, a menu with one line
//! for every clip. Both share the search, the list and everything that can be done with a
//! clip. The focus always stays in the search field.

mod commands;
mod compact;
#[cfg(feature = "snapshots")]
mod demo;
mod drag;
mod flyout;
mod hints;
mod hybrid;
pub mod keys;
pub mod layout;
mod motion;
#[cfg(all(test, feature = "snapshots"))]
mod sessions;
pub mod spot;
#[cfg(all(test, feature = "snapshots"))]
mod tests;
mod tree;

use std::time::{Duration, Instant};

use copyard_core::{
    AppId, ClipId, GroupId, Kind, KindSet, Query,
    settings::{Panel as PanelSettings, PanelPosition, PanelView},
    t,
};
use copyard_platform::window::{Frame, Screen, pointer, pointer_screen};
use gpui::{
    AnyElement, App, AppContext, AsyncApp, ClickEvent, Context, DispatchPhase, Div, Entity, EventEmitter,
    FocusHandle, Focusable, InteractiveElement, IntoElement, ListScrollEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Subscription, Task, WeakEntity, Window, canvas, div,
    prelude::FluentBuilder, px,
};
use gpui_base::{
    TextSelectionLayer,
    input::{InputEvent, InputState},
};

use crate::{
    clip::{
        Item,
        detail::{Detail, DetailEvent, Look},
        parts,
    },
    feed::Feed,
    model::{Change, Model},
    request::{Request, SettingsPage},
    theme::{ActiveTheme, Theme},
    ui::{
        Button, FONT, HasOverlay, Icon, IconButton, Overlay, column, forget_pointer, motion::now,
        pane::Panes, row, shortcut_label,
    },
};
use hints::Finding;
use layout::{Hybrid, MARGIN, MENU, Place};
use motion::Motion;
use spot::Spot;

/// The window has to go to [`Panel::frame`].
pub struct Moved;

impl EventEmitter<Request> for Panel {}
impl EventEmitter<Moved> for Panel {}

/// How long a message stays.
const NOTICE_TIME: Duration = Duration::from_secs(6);

/// How many clips can be seen at once, about, and how long the first frame waits for their pictures.
/// They hardly ever need that long.
const FIRST_CLIPS: usize = 10;
const PATIENCE: Duration = Duration::from_millis(8);

/// The seam under a message has this many stitches. It comes undone while the message can
/// still be taken back.
const STITCHES: u32 = 24;

/// What a message lets the user do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Offer {
    Nothing,
    /// Take the change back.
    Undo,
    /// Go on editing where the editor was left.
    Continue,
}

/// A short message at the bottom.
struct Notice {
    text: SharedString,
    offer: Offer,
    since: Instant,
    _timeout: Task<()>,
}

impl Notice {
    /// How many stitches are left of its time. Without one it is over.
    fn stitches(&self) -> u32 {
        let gone = now().saturating_duration_since(self.since).as_millis() * u128::from(STITCHES);
        STITCHES.saturating_sub((gone / NOTICE_TIME.as_millis()) as u32)
    }
}

/// What the mouse is dragging at the panel itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grip {
    Move,
    Right,
    Bottom,
    Corner,
}

struct Drag {
    grip: Grip,
    pointer: (i32, i32),
    place: Place,
    size: (f32, f32),
}

/// How the panel is opened.
#[derive(Default)]
pub struct Opening<'a> {
    pub screen: Option<&'a Screen>,
    /// The view for this time, instead of the one in the settings.
    pub view: Option<PanelView>,
    /// The app the user comes from.
    pub front: Option<AppId>,
    /// What the search begins with.
    pub words: SharedString,
}

/// What the pointer has done since the panel opened. Windows says where it is when a window
/// opens below it, although nobody touched the mouse.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Pointer {
    Unseen,
    RestsAt(Point<Pixels>),
    Moved,
}

pub struct Panel {
    model: Entity<Model>,
    view: PanelView,
    feed: Feed,
    search: Entity<InputState>,
    detail: Entity<Detail>,
    panes: Panes,
    overlay: Option<Overlay>,
    /// The part of the history that is listed, and the types.
    spot: Spot,
    kinds: KindSet,
    /// What the search understands beyond its text.
    finding: Finding,
    /// Clips on [`Spot::DAYS`].
    days: [u32; 3],
    front: Option<AppId>,
    /// Clips in [`Spot::For`] the app in front.
    front_count: u32,
    /// The details are open next to the cards.
    details: bool,
    menu: compact::Menu,
    /// Clips show the digit that pastes them.
    numbers: bool,
    /// Stay visible when another window gets the focus, and after pasting.
    keep_open: bool,
    notice: Option<Notice>,
    /// Shown above the list until it is solved, for example a shortcut that is taken.
    warning: Option<SharedString>,
    place: Option<Place>,
    /// Width of the list and height of the panes in the hybrid view.
    size: (f32, f32),
    drag: Option<Drag>,
    is_open: bool,
    /// The next frame is the first one after the panel was opened.
    is_new: bool,
    motion: Motion,
    last_delete: Option<Instant>,
    /// It chooses nothing until it moves.
    pointer: Pointer,
    /// How the button of the mouse went down on something that can be dragged.
    pressed: Option<MouseDownEvent>,
    /// The clip that got the first half of what may become a double click.
    clicked: Option<ClipId>,
    tree: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl HasOverlay for Panel {
    fn overlay(&mut self) -> &mut Option<Overlay> {
        &mut self.overlay
    }
}

impl Focusable for Panel {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}

impl Panel {
    pub fn new(model: Entity<Model>, window: &mut Window, cx: &mut Context<Self>) -> Panel {
        let search = cx.new(|cx| InputState::new(window, cx));
        let detail = cx.new(|_| Detail::new(model.clone()));
        let feed = Feed::default();
        // The list is busy while it reports, so more rows are read right after.
        feed.list().set_scroll_handler(cx.listener(|_, event: &ListScrollEvent, window, cx| {
            let seen = event.visible_range.clone();
            cx.defer_in(window, move |this, _, cx| {
                this.feed.reach(seen.end, &this.model, cx);
                this.reach_back(seen.start, cx);
            });
        }));
        let subscriptions = vec![
            cx.subscribe(&search, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.finding.typed();
                    this.search_again(cx);
                }
            }),
            cx.subscribe(&model, |this, _, change: &Change, cx| this.on_change(change, cx)),
            cx.observe(&model, |this, _, cx| {
                if this.is_open() {
                    cx.notify();
                }
            }),
            cx.subscribe_in(&detail, window, |this, _, event: &DetailEvent, window, cx| {
                this.on_detail(event, window, cx);
            }),
            cx.observe(&detail, |_, _, cx| cx.notify()),
            // The field that had the keyboard is gone, for example after a click on "Save".
            cx.on_focus_lost(window, |this, window, cx| this.focus_search(window, cx)),
        ];
        window.focus(&search.focus_handle(cx), cx);
        // Alt+F4 hides the window like Escape does, because it is needed again.
        let panel = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            let _ = panel.update(cx, |_, cx| cx.emit(Request::Close));
            false
        });
        let settings = &model.read(cx).settings().panel;
        Panel {
            view: settings.view,
            size: (settings.width, settings.height),
            details: settings.details,
            model,
            feed,
            search,
            detail,
            panes: Panes::default(),
            overlay: None,
            spot: Spot::Latest,
            kinds: KindSet::EMPTY,
            finding: Finding::default(),
            days: [0; 3],
            front: None,
            front_count: 0,
            menu: compact::Menu::default(),
            numbers: false,
            keep_open: false,
            notice: None,
            warning: None,
            place: None,
            drag: None,
            is_open: false,
            is_new: false,
            motion: Motion::default(),
            last_delete: None,
            pointer: Pointer::Unseen,
            pressed: None,
            clicked: None,
            tree: ScrollHandle::new(),
            _subscriptions: subscriptions,
        }
    }

    pub fn panes(&self) -> &Panes {
        &self.panes
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub fn keeps_open(&self) -> bool {
        self.keep_open
    }

    /// The frame the window should have, in physical pixels.
    pub fn frame(&self) -> Option<Frame> {
        let place = self.place?;
        Some(match self.view {
            PanelView::Hybrid => place.hybrid(&self.parts()),
            PanelView::Compact => place.compact(self.menu.height()).0,
        })
    }

    /// The parts of the hybrid view that fit on the screen.
    fn parts(&self) -> Hybrid {
        let room = self.place.map_or((f32::MAX, f32::MAX), |place| place.room());
        Hybrid::fit(self.size, self.details || self.motion.details.moves(now()), room)
    }

    /// Size of what is visible, and where the list begins in it.
    fn visible(&self) -> ((f32, f32), (f32, f32)) {
        match self.view {
            PanelView::Hybrid => (self.parts().size(), self.parts().list_corner()),
            PanelView::Compact => ((MENU.0, self.menu.height()), (0., 0.)),
        }
    }

    /// Gets everything ready to be shown: newest clips, first one chosen, a search without filters.
    pub fn open(&mut self, opening: Opening, window: &mut Window, cx: &mut Context<Self>) {
        let settings = self.model.read(cx).settings().panel.clone();
        self.view = opening.view.unwrap_or(settings.view);
        self.size = (settings.width, settings.height);
        self.details = settings.details;
        self.front = opening.front;
        self.overlay = None;
        self.spot = Spot::Latest;
        self.kinds = KindSet::EMPTY;
        self.finding.clear();
        self.numbers = false;
        self.notice = None;
        self.is_open = true;
        self.pointer = Pointer::Unseen;
        self.panes.ask_again();
        // Dragging that never ended, because the panel was closed.
        cx.stop_active_drag(window);
        let lively = if cx.reduce_motion() { 0. } else { self.motion.liveliness(now()) };
        self.motion.open(self.view, self.details, lively);
        self.tree.set_offset(Point::default());
        self.search.update(cx, |search, cx| search.set_value(opening.words, window, cx));
        // The screen first, because the compact menu shows as much as fits on it.
        self.place = opening.screen.map(|screen| self.first_place(screen, &settings));
        self.start_view(window, cx);
        self.place = opening.screen.map(|screen| self.first_place(screen, &settings));
        self.focus_search(window, cx);
        if self.detail.read(cx).unsaved(cx).is_some() {
            self.offer_last_change(cx);
        }
        self.is_new = true;
        self.ask_for_pictures(cx);
    }

    /// Pictures take longer than everything else in the first frame, so they begin right away.
    fn ask_for_pictures(&self, cx: &mut Context<Self>) {
        let first = (0..FIRST_CLIPS).filter_map(|index| self.feed.item(index));
        let pictures = first.filter(|item| item.row.kind == Kind::Image).map(|item| item.row.id);
        self.model.update(cx, |model, cx| {
            for clip in pictures {
                model.preview(clip, cx);
            }
        });
    }

    fn offer_last_change(&mut self, cx: &mut Context<Self>) {
        self.show_notice(t!("Your last change is not saved").into(), Offer::Continue, cx);
    }

    fn first_place(&self, screen: &Screen, settings: &PanelSettings) -> Place {
        let (size, list) = match self.view {
            PanelView::Hybrid => {
                let parts = Hybrid::fit(self.size, self.details, layout::room(screen));
                (parts.size(), parts.list_corner())
            }
            PanelView::Compact => self.visible(),
        };
        Place::new(size, list.0, screen, settings.position, settings.place)
    }

    /// Sets the parts up that both views use in their own way.
    fn start_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let look = match self.view {
            PanelView::Hybrid => Look::Pane,
            PanelView::Compact => Look::Flyout,
        };
        self.menu = compact::Menu::default();
        self.update_placeholder(window, cx);
        self.detail.update(cx, |detail, cx| {
            detail.release(cx);
            detail.set_look(look);
        });
        self.count_days(cx);
        self.search_again(cx);
    }

    /// Changes to the other view, which then also opens the next time. The folders and the
    /// details go back behind the list before it becomes a menu.
    fn switch_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.view == PanelView::Compact || cx.reduce_motion() {
            return self.change_view(window, cx);
        }
        self.motion.fold(now());
        self.motion.after = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(motion::CLOSING).await;
            let _ = this.update_in(cx, |this, window, cx| this.change_view(window, cx));
        }));
        cx.notify();
    }

    fn change_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let list_before = self.visible().1;
        self.view = self.view.other();
        self.overlay = None;
        self.spot = Spot::Latest;
        self.kinds = KindSet::EMPTY;
        self.finding.clear();
        self.start_view(window, cx);
        // The list stays where the user is looking.
        let list = self.visible().1;
        self.place = self.place.map(|place| place.shifted((list_before.0 - list.0, list_before.1 - list.1)));
        self.motion.open(self.view, self.details, if cx.reduce_motion() { 0. } else { 1. });
        let view = self.view;
        self.model.update(cx, |model, cx| {
            model.note_settings(|settings| settings.panel.view = view, cx);
        });
        self.focus_search(window, cx);
        cx.emit(Moved);
        cx.notify();
    }

    /// Called when the window is hidden.
    pub fn closed(&mut self, cx: &mut Context<Self>) {
        self.is_open = false;
        self.motion.close(now());
        self.overlay = None;
        self.drag = None;
        self.keep_open = false;
        self.menu = compact::Menu::default();
        self.detail.update(cx, |detail, cx| detail.release(cx));
        self.model.update(cx, |model, cx| {
            model.release_pictures(cx);
            model.forget_meanings();
        });
    }

    pub fn set_warning(&mut self, warning: Option<SharedString>, cx: &mut Context<Self>) {
        self.warning = warning;
        self.fit_menu(cx);
        cx.notify();
    }

    fn on_change(&mut self, change: &Change, cx: &mut Context<Self>) {
        if !self.is_open() {
            return;
        }
        match change {
            Change::Clips => {
                let before = self.seen(cx);
                if !self.spot.exists(self.model.read(cx)) {
                    self.spot = Spot::Latest;
                    self.search_again(cx);
                }
                self.count_days(cx);
                // While someone is choosing a clip, a new one must not take its place.
                let editing = self.detail.read(cx).is_editing();
                self.feed.refresh(self.keep_open && !editing, &self.model, cx);
                self.refresh_menu(cx);
                if !editing {
                    self.cursor_moved(cx);
                }
                self.show_changes(&before, cx);
            }
            // The line above the clips says it already.
            Change::Problem(text) if self.warning.as_deref() == Some(&**text) => {}
            Change::Problem(text) => self.tell(text.to_string(), false, cx),
            _ => self.fit_menu(cx),
        }
        cx.notify();
    }

    fn on_detail(&mut self, event: &DetailEvent, window: &mut Window, cx: &mut Context<Self>) {
        let clip = self.detail.read(cx).clip();
        match event {
            DetailEvent::Close => self.set_details(false, cx),
            DetailEvent::CopyText(text) => {
                cx.emit(Request::CopyText(text.clone()));
                self.tell(t!("Copied {text}", text), false, cx);
            }
            DetailEvent::Act(act, at) => self.act_on(*act, clip.into_iter().collect(), *at, window, cx),
            DetailEvent::More(at) => self.show_actions(clip.into_iter().collect(), *at, window, cx),
            // The panel says it when it opens the next time.
            DetailEvent::Unsaved | DetailEvent::Discarded if !self.is_open => {}
            DetailEvent::Unsaved => {
                self.show_notice(t!("Your change is not saved").into(), Offer::Continue, cx)
            }
            DetailEvent::Discarded => self.show_notice(t!("Change discarded").into(), Offer::Continue, cx),
        }
    }

    // What is listed

    fn query(&self, cx: &App) -> Query {
        let base = self.base_query();
        self.model.read(cx).parse(&self.search.read(cx).value(), &base)
    }

    fn search_again(&mut self, cx: &mut Context<Self>) {
        self.finding.leave_around();
        let query = self.query(cx);
        self.feed.show(query, &self.model, cx);
        self.look_further(cx);
        self.restart_menu(cx);
        self.cursor_moved(cx);
    }

    fn count_days(&mut self, cx: &mut Context<Self>) {
        self.count_for_front(cx);
        if self.view == PanelView::Hybrid {
            self.days = Spot::DAYS.map(|spot| {
                self.model.update(cx, |model, cx| model.page(&spot.query(), 0, 0, cx).total as u32)
            });
        }
    }

    /// Lets the details follow the chosen clip.
    fn cursor_moved(&mut self, cx: &mut Context<Self>) {
        let follows = match self.view {
            PanelView::Hybrid => self.details,
            PanelView::Compact => self.menu.previews_the_list(),
        };
        if follows {
            let clip = self.feed.current().map(|item| item.row.id);
            self.detail.update(cx, |detail, cx| detail.show(clip, cx));
        }
        cx.notify();
    }

    fn is_search_empty(&self, cx: &App) -> bool {
        self.search.read(cx).value().is_empty()
    }

    /// Whether the text or filters in front of it limit the list.
    fn is_searching(&self, cx: &App) -> bool {
        !self.is_search_empty(cx) || self.finding.is_filtered()
    }

    fn set_spot(&mut self, spot: Spot, cx: &mut Context<Self>) {
        self.spot = spot;
        self.finding.drop_for_spot(spot);
        self.search_again(cx);
    }

    fn set_kinds(&mut self, kinds: KindSet, cx: &mut Context<Self>) {
        self.kinds = kinds;
        self.finding.drop_for_kinds();
        self.search_again(cx);
    }

    // Moving around

    fn step(&mut self, by: isize, extend: bool, cx: &mut Context<Self>) {
        self.reach_back(self.feed.cursor(), cx);
        match self.view {
            PanelView::Hybrid => self.feed.step(by, extend, &self.model, cx),
            PanelView::Compact => self.step_menu(by, extend, cx),
        }
        self.cursor_moved(cx);
    }

    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        self.feed.select(index);
        self.cursor_moved(cx);
    }

    /// Shows or hides the details of the hybrid view.
    fn set_details(&mut self, visible: bool, cx: &mut Context<Self>) {
        if self.details == visible {
            return;
        }
        self.details = visible;
        self.model.update(cx, |model, cx| {
            model.note_settings(|settings| settings.panel.details = visible, cx);
        });
        self.motion.after = None;
        if visible {
            self.cursor_moved(cx);
        }
        if cx.reduce_motion() {
            self.motion.details.jump(if visible { 1. } else { 0. });
            self.details_settled(cx);
            return;
        }
        self.motion.details.send(if visible { 1. } else { 0. }, now());
        if visible {
            // The window has to be large enough before something slides out in it.
            cx.emit(Moved);
        } else {
            self.motion.after = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                cx.background_executor().timer(motion::CLOSING).await;
                let _ = this.update(cx, |this, cx| this.details_settled(cx));
            }));
        }
        cx.notify();
    }

    /// The window gets the size of what is visible, and closed details let go of their clip.
    fn details_settled(&mut self, cx: &mut Context<Self>) {
        if !self.details {
            self.motion.details.jump(0.);
            self.detail.update(cx, |detail, cx| detail.release(cx));
        }
        cx.emit(Moved);
        cx.notify();
    }

    /// Escape takes back one thing after the other and closes the panel last.
    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if cx.stop_active_drag(window) {
            return;
        }
        let was_editing = self.detail.update(cx, |detail, cx| detail.cancel_edit(cx));
        if was_editing {
            self.focus_search(window, cx);
        } else if self.view == PanelView::Compact && self.leave_flyout(cx) {
            cx.notify();
        } else if self.feed.has_marks() {
            self.feed.clear_marks();
            cx.notify();
        } else if self.step_back(window, cx) {
            cx.notify();
        } else if self.is_searching(cx) {
            self.clear_search(window, cx);
        } else {
            cx.emit(Request::Close);
        }
    }

    fn clear_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |search, cx| search.set_value("", window, cx));
        self.finding.clear();
        self.update_placeholder(window, cx);
        self.search_again(cx);
        self.focus_search(window, cx);
    }

    fn focus_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.search.focus_handle(cx), cx);
    }

    /// Shows a short message, with a button to take the change back.
    fn tell(&mut self, text: impl Into<SharedString>, undo: bool, cx: &mut Context<Self>) {
        self.show_notice(text.into(), if undo { Offer::Undo } else { Offer::Nothing }, cx);
    }

    fn show_notice(&mut self, text: SharedString, offer: Offer, cx: &mut Context<Self>) {
        let timeout = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            let mut is_over = false;
            while !is_over {
                cx.background_executor().timer(NOTICE_TIME / STITCHES).await;
                let updated = this.update(cx, |this, cx| {
                    is_over = this.notice.as_ref().is_none_or(|notice| notice.stitches() == 0);
                    if is_over {
                        this.notice = None;
                        this.fit_menu(cx);
                    }
                    if is_over || offer != Offer::Nothing {
                        cx.notify();
                    }
                });
                is_over |= updated.is_err();
            }
        });
        self.notice = Some(Notice { text, offer, since: now(), _timeout: timeout });
        self.fit_menu(cx);
        cx.notify();
    }

    /// The stitches that are left of the time to accept the offer. Goes over the line above the
    /// message.
    fn seam(&self, theme: &Theme) -> Option<Div> {
        let left = self.notice.as_ref().filter(|notice| notice.offer != Offer::Nothing)?.stitches();
        let stitch = |index| {
            let stitch = div().h(px(1.5)).flex_1().rounded_full();
            stitch.when(index < left, |stitch| stitch.bg(theme.pin))
        };
        Some(row().absolute().left(px(14.)).right(px(14.)).gap(px(4.)).children((0..STITCHES).map(stitch)))
    }

    // The mouse

    /// Hears of the mouse before everybody else and wherever it is. A listener on the panel
    /// itself only learns what happens in the gaps, because the panes cover it.
    fn watch_mouse(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let panel = cx.entity();
        let paint = move |_, (), window: &mut Window, _: &mut App| {
            let moved = panel.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    moved.update(cx, |panel, cx| panel.pointer_moved(event, cx));
                }
            });
            let released = panel.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    released.update(cx, |panel, cx| panel.end_drag(cx));
                }
            });
            let pressed = panel.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture && event.click_count == 1 {
                    pressed.update(cx, |panel, _| panel.clicked = None);
                }
            });
        };
        canvas(|_, _, _| (), paint).absolute()
    }

    fn pointer_moved(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        self.pointer = match self.pointer {
            Pointer::Unseen => Pointer::RestsAt(event.position),
            Pointer::RestsAt(place) if place == event.position => Pointer::RestsAt(place),
            _ => Pointer::Moved,
        };
        if event.dragging() {
            self.drag_to_pointer(cx);
        } else {
            // The button may have been let go of where no window of Copyard could notice.
            self.end_drag(cx);
        }
    }

    fn start_drag(&mut self, grip: Grip) {
        if let (Some(place), Some(pointer)) = (self.place, pointer()) {
            let (place, parts) = (place.held(self.visible().0), self.parts());
            self.place = Some(place);
            self.drag = Some(Drag { grip, pointer, place, size: (parts.list, parts.height) });
        }
    }

    fn drag_to_pointer(&mut self, cx: &mut Context<Self>) {
        let (Some(drag), Some(pointer)) = (&self.drag, pointer()) else { return };
        let by = (pointer.0 - drag.pointer.0, pointer.1 - drag.pointer.1);
        let before = (self.place, self.size);
        let resized = |by| layout::resized(drag.size, by, drag.place.scale);
        match drag.grip {
            Grip::Move => self.place = Some(drag.place.moved(self.visible().0, by)),
            Grip::Right => self.size = resized((by.0, 0)),
            Grip::Bottom => self.size = resized((0, by.1)),
            Grip::Corner => self.size = resized(by),
        }
        if (self.place, self.size) != before {
            cx.emit(Moved);
            cx.notify();
        }
    }

    fn end_drag(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else { return };
        if let (Grip::Move, Some(screen)) = (drag.grip, pointer_screen()) {
            self.place = self.place.map(|place| place.dropped(&screen));
            cx.emit(Moved);
        }
        let (size, corner) = (self.size, self.place.map(|place| place.corner()));
        self.model.update(cx, |model, cx| {
            model.note_settings(
                |settings| {
                    let panel = &mut settings.panel;
                    (panel.width, panel.height) = size;
                    if panel.position == PanelPosition::Remembered {
                        panel.place = corner;
                    }
                },
                cx,
            );
        });
    }

    // Drawing, as far as both views do it the same way

    /// A floating pane with glass behind it.
    fn surface(&self, radius: f32, theme: &Theme) -> Div {
        column()
            .occlude()
            .relative()
            .rounded(px(radius))
            .overflow_hidden()
            .bg(theme.surface)
            .border_1()
            .border_color(theme.rim)
            .child(self.panes.behind(px(radius)))
    }

    /// The search icon and the field. The icon doubles as a handle to move the panel with.
    fn search_field(
        &self,
        text_size: f32,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        row()
            .flex_1()
            .min_w_0()
            .gap(px(11.))
            .child(
                div()
                    .id("handle")
                    .debug_selector(|| "handle".to_owned())
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, _| this.start_drag(Grip::Move)),
                    )
                    .child(Icon::Search.size(px(18.)).text_color(theme.ink3)),
            )
            .children(self.only_chip(theme, window, cx))
            .child(
                div()
                    .flex_1()
                    .min_w(px(self.text_room(text_size, window, cx)))
                    .text_size(px(text_size))
                    .line_height(px(22.))
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| this.type_digits(cx)))
                    .child(gpui_base::Input::new(&self.search)),
            )
            .children(self.offer_pill(theme, window, cx))
    }

    /// Empties the search field, once there is something in it.
    fn clear_button(&self, cx: &mut Context<Self>) -> Option<IconButton> {
        self.is_searching(cx).then(|| {
            IconButton::new("clear", Icon::DismissSmall, t!("Clear", in "the search field"))
                .size(24.)
                .round()
                .on_click(cx.listener(|this, _, window, cx| this.clear_search(window, cx)))
        })
    }

    /// One line above the list for a state the user should know about, or for the guide.
    fn banner(&self, theme: &Theme, cx: &mut Context<Self>) -> Option<Div> {
        let (icon, text, button, close) = match self.state(cx) {
            Some((icon, text, button)) => (icon.size(px(17.)).text_color(theme.ink2), text, button, None),
            None if self.offers_guide(cx) => {
                let button = Button::new("guide", t!("Open guide")).on_click(cx.listener(|_, _, _, cx| {
                    cx.emit(Request::Settings(SettingsPage::Guide));
                }));
                let close = IconButton::new("no-guide", Icon::DismissSmall, t!("Close")).size(24.);
                let close = close.on_click(cx.listener(|this, _, _, cx| {
                    this.model.update(cx, |model, cx| {
                        model.note_settings(|settings| settings.general.guided = true, cx);
                    });
                    this.fit_menu(cx);
                    cx.notify();
                }));
                let icon = Icon::Lightbulb.size(px(17.)).text_color(theme.pin);
                (icon, t!("See what Copyard can do").into(), button, Some(close))
            }
            None => return None,
        };
        let line = row()
            .flex_none()
            .h(px(layout::BANNER))
            .pl(px(11.))
            .pr(px(7.))
            .gap(px(9.))
            .rounded(px(11.))
            .bg(theme.field)
            .text_size(px(12.))
            .line_height(px(16.))
            .child(icon)
            .child(div().flex_1().min_w_0().line_clamp(2).text_ellipsis().child(text))
            .child(row().gap(px(4.)).child(button).children(close));
        Some(line)
    }

    /// Until the guide was open once. Nobody has to look for it in the menus before that.
    fn offers_guide(&self, cx: &App) -> bool {
        let general = &self.model.read(cx).settings().general;
        general.welcomed && !general.guided
    }

    /// What [`Panel::banner`] says, and the button that changes it.
    fn state(&self, cx: &mut Context<Self>) -> Option<(Icon, SharedString, Button)> {
        let model = self.model.read(cx);
        // First, because it explains an empty list. One click takes it away.
        if model.has_damaged() {
            let button = Button::new("damaged", t!("Show folder")).on_click(cx.listener(|this, _, _, cx| {
                this.model.update(cx, |model, cx| model.show_damaged(cx));
                this.fit_menu(cx);
                cx.notify();
            }));
            let text = t!("Your history was damaged. Copyard kept it and began a new one");
            return Some((Icon::Warning, text.into(), button));
        }
        if let Some(warning) = &self.warning {
            let button = Button::new("shortcuts", t!("Change")).on_click(cx.listener(|_, _, _, cx| {
                cx.emit(Request::Settings(SettingsPage::Shortcuts));
            }));
            return Some((Icon::Warning, warning.clone(), button));
        }
        if let Some(stack) = model.stack() {
            let paste = shortcut_label("secondary-v");
            let left = stack.left();
            let text = match stack {
                stack if stack.is_sleeping() => t!("The stack waits, {number} left to paste", number = left),
                stack if stack.is_empty() => t!("Stack: copy things one after another").into(),
                stack if stack.is_collecting() => {
                    t!(
                        "Stack: {number} copied. {keys} pastes them in this order",
                        number = left,
                        keys = paste,
                    )
                }
                _ => t!("Stack: {number} left. {keys} pastes the next one", number = left, keys = paste),
            };
            let button = match stack.is_sleeping() {
                true => Button::new("wake-stack", t!("Go on")).on_click(cx.listener(|this, _, _, cx| {
                    this.model
                        .update(cx, |model, cx| model.with_stack(|stack| stack.set_sleeping(false), cx));
                })),
                false => Button::new("end-stack", t!("End")).on_click(cx.listener(|this, _, _, cx| {
                    this.model.update(cx, |model, cx| model.set_stack(None, cx));
                })),
            };
            return Some((Icon::Stack, text.into(), button));
        }
        if model.settings().capture.paused {
            let button = Button::new("resume", t!("Record again")).on_click(cx.listener(|this, _, _, cx| {
                this.toggle_pause(cx);
            }));
            return Some((Icon::Pause, t!("New copies are not recorded").into(), button));
        }
        None
    }

    fn has_banner(&self, cx: &App) -> bool {
        let model = self.model.read(cx);
        self.warning.is_some()
            || model.has_damaged()
            || model.stack().is_some()
            || model.settings().capture.paused
            || self.offers_guide(cx)
    }

    /// The button of the message that is shown.
    fn offer_button(&self, theme: &Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (icon, label) = match self.notice.as_ref()?.offer {
            Offer::Nothing => return None,
            Offer::Undo => (Icon::Undo, t!("Undo")),
            Offer::Continue => (Icon::Edit, t!("Continue")),
        };
        let wash = theme.accent_wash;
        let button = row()
            .id("offer")
            .debug_selector(|| "offer".into())
            .role(gpui::Role::Button)
            .aria_label(label)
            .flex_none()
            .h(px(24.))
            .px(px(8.))
            .gap(px(5.))
            .rounded(px(7.))
            .cursor_pointer()
            .text_color(theme.accent_ink)
            .font_weight(gpui::FontWeight::MEDIUM)
            .hover(move |style| style.bg(wash))
            .child(icon.size(px(14.)))
            .child(label)
            .on_click(cx.listener(|this, _, window, cx| this.accept_offer(window, cx)));
        Some(button.into_any_element())
    }

    fn accept_offer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.notice.as_ref().map(|notice| notice.offer) {
            Some(Offer::Undo) => self.undo(cx),
            Some(Offer::Continue) => self.go_on_editing(window, cx),
            _ => {}
        }
    }

    /// The folder Copyard would choose for a clip. One click puts it there.
    fn suggestion(&self, item: &Item, selected: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let model = self.model.read(cx);
        let clip = item.row.id;
        let suggested = model.suggestion(clip).filter(|_| item.row.group.is_none())?;
        let group = model.group(suggested.group)?;
        let (id, name) = (group.id, SharedString::from(group.name.clone()));
        let pill = parts::suggestion(name, selected, cx.theme())
            .id(("suggestion", clip.0 as usize))
            .role(gpui::Role::Button)
            .aria_label(t!("Move to {folder}", folder = group.name))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.file(vec![clip], Some(id), cx);
            }));
        Some(pill.into_any_element())
    }

    /// Puts clips into a folder and says so.
    fn file(&mut self, clips: Vec<ClipId>, group: Option<GroupId>, cx: &mut Context<Self>) {
        let number = crate::clip::words::count(clips.len() as u32, "clip");
        let name = group.and_then(|group| self.model.read(cx).group(group)).map(|group| group.name.clone());
        self.model.update(cx, |model, cx| model.file(clips, group, cx));
        let text = match name {
            Some(name) => t!("Moved {clips} to {folder}", clips = number, folder = name),
            None => t!("Took {clips} out of the folder", clips = number),
        };
        self.tell(text, true, cx);
    }
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.is_new) {
            self.model.update(cx, |model, cx| model.wait_for_previews(PATIENCE, cx));
        }
        let (theme, now) = (*cx.theme(), now());
        let shown = self.motion.begin(now);
        self.panes.begin(window);
        // Where nothing shines through, it would come out of the black.
        let shown = if self.panes.are_cut_out() { 1. } else { shown };
        self.panes.set_opacity(shown);
        let view = match self.view {
            PanelView::Hybrid => self.hybrid(&theme, window, cx),
            PanelView::Compact => self.compact(&theme, window, cx),
        };
        if self.motion.moves(now) || !cx.reduce_motion() && self.finding.moves(now) {
            window.request_animation_frame();
        }
        let panel = self.with_actions(div().id("panel"), cx);
        self.lets_clips_out(panel, cx)
            .key_context(self.key_context(cx))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .p(px(MARGIN))
            .opacity(shown)
            .font_family(FONT)
            .text_size(px(13.))
            .text_color(theme.ink)
            // The transparent part around the panes belongs to the app below.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if !this.keep_open {
                        cx.emit(Request::Close);
                    }
                }),
            )
            .on_key_up(cx.listener(|this, event: &gpui::KeyUpEvent, _, _| {
                if event.keystroke.key == "delete" {
                    this.last_delete = None;
                }
            }))
            .on_modifiers_changed(cx.listener(|this, event: &gpui::ModifiersChangedEvent, _, cx| {
                let modifiers = event.modifiers;
                this.detail.update(cx, |detail, cx| detail.modifiers_changed(modifiers, cx));
                let numbers = modifiers.secondary(cx) && !modifiers.shift && !modifiers.alt;
                if this.numbers != numbers {
                    this.numbers = numbers;
                    cx.notify();
                }
            }))
            .child(self.watch_mouse(cx))
            .child(forget_pointer())
            .child(self.panes.shadows())
            .child(TextSelectionLayer)
            .child(view)
            .children(self.flying(now, &theme))
            .children(self.overlay.as_ref().map(|overlay| overlay.element()))
            .child(self.panes.commit())
    }
}
