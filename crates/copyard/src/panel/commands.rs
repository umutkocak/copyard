//! What the keys, the buttons and the menus of the panel do.

use std::time::{Duration, Instant};

use copyard_core::{
    ClipId, GroupId, Kind, KindSet,
    settings::{Density, PanelView},
    t,
};
use copyard_platform::window::is_key_repeated;
use gpui::{App, Context, Div, Entity, InteractiveElement, Pixels, Point, Stateful, Window, px};

use super::{Panel, keys, spot::Spot};
use crate::{
    clip::{
        actions::{self, Act},
        words::count,
    },
    groups,
    request::{Form, Purpose, Request, SettingsPage},
    ui::{
        Icon, Overlay,
        form::Form as TextForm,
        menu::{Item, Menu},
    },
};

/// Cards on one page of the hybrid view.
const PAGE: isize = 6;

impl Panel {
    /// Names for the bindings in [`keys`].
    pub(super) fn key_context(&self, cx: &App) -> &'static str {
        match (self.is_search_empty(cx), self.view == PanelView::Compact && !self.menu.takes_digits()) {
            (true, true) => "Panel empty numbers",
            (true, false) => "Panel empty",
            (false, _) => "Panel",
        }
    }

    pub(super) fn with_actions(&self, panel: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        panel
            .on_action(cx.listener(|this, _: &keys::Next, _, cx| this.step(1, false, cx)))
            .on_action(cx.listener(|this, _: &keys::Previous, _, cx| this.step(-1, false, cx)))
            .on_action(cx.listener(|this, _: &keys::ExtendNext, _, cx| this.step(1, true, cx)))
            .on_action(cx.listener(|this, _: &keys::ExtendPrevious, _, cx| this.step(-1, true, cx)))
            .on_action(cx.listener(|this, _: &keys::PageNext, _, cx| this.step(PAGE, false, cx)))
            .on_action(cx.listener(|this, _: &keys::PagePrevious, _, cx| this.step(-PAGE, false, cx)))
            .on_action(cx.listener(|this, _: &keys::First, _, cx| this.step(isize::MIN, false, cx)))
            .on_action(cx.listener(|this, _: &keys::Last, _, cx| this.step(isize::MAX, false, cx)))
            .on_action(cx.listener(|this, _: &keys::GoRight, window, cx| match this.view {
                PanelView::Hybrid => this.step_type(1, cx),
                PanelView::Compact => this.go_in(window, cx),
            }))
            .on_action(cx.listener(|this, _: &keys::GoLeft, _, cx| match this.view {
                PanelView::Hybrid => this.step_type(-1, cx),
                PanelView::Compact => {
                    this.leave_flyout(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &keys::NextPlace, window, cx| {
                if !(this.is_on_clips() && this.take_offer(window, cx)) {
                    this.step_place(1, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &keys::PreviousPlace, window, cx| {
                if !(this.is_on_clips() && this.give_back(window, cx)) {
                    this.step_place(-1, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &keys::RemoveFilter, window, cx| {
                if !this.remove_last_filter(window, cx) {
                    cx.propagate();
                }
            }))
            .on_action(
                cx.listener(|this, _: &keys::ShowAround, window, cx| this.act(Act::Around, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &keys::KeepOnScreen, window, cx| {
                    this.act(Act::KeepOnScreen, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &keys::TogglePreview, _, cx| match this.view {
                PanelView::Hybrid => this.set_details(!this.details, cx),
                PanelView::Compact => this.toggle_preview(cx),
            }))
            .on_action(cx.listener(|this, _: &keys::MarkAll, _, cx| {
                this.mark_all(cx);
            }))
            .on_action(cx.listener(|this, _: &keys::PasteClip, window, cx| {
                this.enter(Form::Original, window, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::PastePlain, window, cx| {
                this.enter(Form::Plain, window, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::TypeClip, window, cx| this.act(Act::Type, window, cx)))
            .on_action(cx.listener(|this, _: &keys::PasteOneByOne, window, cx| {
                this.act(Act::OneByOne(None), window, cx);
            }))
            .on_action(cx.listener(|this, action: &keys::PasteNumber, window, cx| {
                this.paste_number(action.0, window, cx);
            }))
            .on_action(cx.listener(|this, action: &keys::PastePiece, window, cx| {
                this.paste_piece(action.0, window, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::CopyClip, window, cx| {
                let selected = gpui_base::TextSelection::selected_text(window, cx);
                if !selected.is_empty() {
                    cx.emit(Request::CopyText(selected.into()));
                    this.tell(t!("Copied the selected text"), false, cx);
                } else if this.search.read(cx).selected_range().is_empty() {
                    this.act(Act::Copy(Form::Original), window, cx);
                } else {
                    // The text field copies what is selected in it.
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &keys::DeleteClip, window, cx| {
                let search = this.search.read(cx);
                if search.selected_range().is_empty() && search.cursor() == search.value().len() {
                    this.delete(window, cx);
                } else {
                    // Once the text is gone, the key that is still held must not go on with clips.
                    this.last_delete = Some(Instant::now());
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &keys::SaveAs, window, cx| {
                // While editing, the same keys keep the change.
                if this.detail.update(cx, |detail, cx| detail.save(cx)) {
                    this.focus_search(window, cx);
                } else {
                    this.act(Act::SaveAs, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &keys::Rename, window, cx| this.act(Act::Rename, window, cx)))
            .on_action(cx.listener(|this, _: &keys::EditClip, window, cx| this.act(Act::Edit, window, cx)))
            .on_action(cx.listener(|this, _: &keys::MoveToGroup, window, cx| this.act(Act::Move, window, cx)))
            .on_action(cx.listener(|this, _: &keys::OpenClip, window, cx| this.act(Act::Open, window, cx)))
            .on_action(cx.listener(|this, _: &keys::TogglePin, window, cx| this.toggle_pin(window, cx)))
            .on_action(cx.listener(|this, _: &keys::ShowActions, window, cx| {
                let (clips, at) = (this.targets(), this.beside_cursor(cx));
                this.show_actions(clips, at, window, cx);
            }))
            .on_action(cx.listener(|this, _: &keys::Undo, _, cx| this.undo(cx)))
            .on_action(cx.listener(|this, _: &keys::SwitchView, window, cx| this.switch_view(window, cx)))
            .on_action(cx.listener(|this, _: &keys::FocusSearch, window, cx| {
                this.type_digits(cx);
                this.search.update(cx, |search, cx| search.select_all(window, cx));
            }))
            .on_action(cx.listener(|_, _: &keys::OpenSettings, _, cx| {
                cx.emit(Request::Settings(SettingsPage::General));
            }))
            .on_action(cx.listener(|this, _: &keys::Dismiss, window, cx| this.dismiss(window, cx)))
    }

    fn step_place(&mut self, by: isize, cx: &mut Context<Self>) {
        match self.view {
            PanelView::Hybrid => self.step_spot(by, cx),
            PanelView::Compact => self.jump(by, cx),
        }
    }

    // Doing something with clips

    /// The clips an action is for.
    pub(super) fn targets(&self) -> Vec<ClipId> {
        match self.view {
            PanelView::Hybrid => self.feed.targets(),
            PanelView::Compact => self.menu_targets(),
        }
    }

    pub(super) fn act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        let (clips, at) = (self.targets(), self.beside_cursor(cx));
        self.act_on(act, clips, at, window, cx);
    }

    /// Does something with these clips. A menu or form for it opens at `at`.
    pub(super) fn act_on(
        &mut self,
        act: Act,
        clips: Vec<ClipId>,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(first) = clips.first().copied() else { return };
        // Of several clips the one the keyboard is on gets a name or is edited.
        let current = self.feed.current().map(|item| item.row.id);
        let one = current.filter(|clip| clips.contains(clip)).unwrap_or(first);
        let number = count(clips.len() as u32, "clip");
        match act {
            Act::Move => {
                let model = self.model.clone();
                return groups::show_picker(self, clips, at, &model, window, cx);
            }
            Act::Rename | Act::Note => return self.show_text_form(act, one, at, window, cx),
            Act::Edit => return self.edit(one, window, cx),
            Act::Around => return self.show_around(one, window, cx),
            Act::Delete => self.tell(t!("Deleted {clips}", clips = number), true, cx),
            Act::Copy(_) => self.tell(t!("Copied {clips}", clips = number), false, cx),
            Act::Pin(true) => self.tell(t!("Pinned {clips}", clips = number), true, cx),
            Act::Pin(false) => self.tell(t!("Unpinned {clips}", clips = number), true, cx),
            _ => {}
        }
        let model = self.model.clone();
        match actions::perform(act, clips, &model, cx) {
            Some(request) => cx.emit(request),
            None if matches!(act, Act::OneByOne(_)) => {
                self.tell(t!("There are no lines or cells in it to paste one by one"), false, cx);
            }
            None if act == Act::Type => self.tell(t!("Only a short text can be typed out"), false, cx),
            None => {}
        }
    }

    fn edit(&mut self, clip: ClipId, window: &mut Window, cx: &mut Context<Self>) {
        match self.view {
            PanelView::Hybrid => self.set_details(true, cx),
            PanelView::Compact => self.show_preview(clip, cx),
        }
        self.detail.update(cx, |detail, cx| {
            if detail.clip() != Some(clip) {
                detail.show(Some(clip), cx);
            }
            detail.edit(window, cx);
        });
    }

    /// Opens the editor again with what was written before it closed.
    pub(super) fn go_on_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(clip) = self.detail.update(cx, |detail, _| detail.restore_draft()) else { return };
        self.notice = None;
        if self.targets() != [clip] {
            self.show_around(clip, window, cx);
        }
        self.edit(clip, window, cx);
    }

    /// Enter pastes, except where the compact menu has something to open.
    fn enter(&mut self, form: Form, window: &mut Window, cx: &mut Context<Self>) {
        if self.view == PanelView::Hybrid || !self.enter_menu(window, cx) {
            self.act(Act::Paste(form), window, cx);
        }
    }

    fn paste_number(&mut self, number: usize, window: &mut Window, cx: &mut Context<Self>) {
        let clip = match self.view {
            PanelView::Hybrid => self.feed.id(self.feed.first_visible() + number - 1),
            PanelView::Compact => self.numbered_clip(number, cx),
        };
        if let Some(clip) = clip {
            let at = self.beside_cursor(cx);
            self.act_on(Act::Paste(Form::Original), vec![clip], at, window, cx);
        }
    }

    /// Whether the digits are for the parts of the clip in the details, because Alt is held.
    pub(super) fn pieces_have_digits(&self, cx: &App) -> bool {
        self.shows_details() && self.detail.read(cx).numbers_pieces()
    }

    fn shows_details(&self) -> bool {
        match self.view {
            PanelView::Hybrid => self.details,
            PanelView::Compact => self.menu.shows_details(),
        }
    }

    /// Pastes a part of the clip in the details.
    fn paste_piece(&mut self, number: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(clip) = self.detail.read(cx).clip().filter(|_| self.shows_details()) {
            let at = self.beside_cursor(cx);
            self.act_on(Act::PastePiece(number - 1), vec![clip], at, window, cx);
        }
    }

    fn toggle_pin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let first = self.targets().first().and_then(|clip| self.model.read(cx).detail(*clip));
        if let Some(detail) = first {
            self.act(Act::Pin(!detail.row.pinned), window, cx);
        }
    }

    /// Holding the key down must not empty the history. It repeats for the first time after a
    /// second at most, and letting go of it ends this.
    fn delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let soon = self.last_delete.is_some_and(|last| last.elapsed() < Duration::from_millis(1100));
        let repeated = is_key_repeated().unwrap_or(soon);
        self.last_delete = Some(Instant::now());
        if !repeated {
            self.act(Act::Delete, window, cx);
        }
    }

    pub(super) fn undo(&mut self, cx: &mut Context<Self>) {
        if let Some(done) = self.model.update(cx, |model, cx| model.undo(cx)) {
            self.tell(done, false, cx);
        }
    }

    pub(super) fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| {
            model.update_settings(|settings| settings.capture.paused = !settings.capture.paused, cx);
        });
    }

    // Menus

    /// A place for menus opened with the keyboard: over the right part of the chosen clip.
    fn beside_cursor(&self, cx: &App) -> Point<Pixels> {
        if self.view == PanelView::Compact {
            return self.beside_line(cx);
        }
        match self.feed.list().bounds_for_item(self.feed.cursor()) {
            Some(bounds) => Point::new(bounds.right() - px(250.), bounds.top() + px(34.)),
            None => self.feed.list().viewport_bounds().origin,
        }
    }

    pub(super) fn show_actions(
        &mut self,
        clips: Vec<ClipId>,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if clips.is_empty() {
            return;
        }
        let panel = cx.entity();
        let menu = actions::menu(&clips, self.model.read(cx), {
            let clips = clips.clone();
            move |act, window, cx| {
                panel.update(cx, |panel, cx| panel.act_on(act, clips.clone(), at, window, cx));
            }
        });
        let menu = menu.open(window, cx);
        Overlay::show(menu, at, self, cx);
    }

    fn show_text_form(
        &mut self,
        act: Act,
        clip: ClipId,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(detail) = self.model.read(cx).detail(clip) else { return };
        let model = self.model.clone();
        let form = if act == Act::Note {
            TextForm::build(t!("Note"))
                .placeholder(t!("Why you kept this"))
                .text(detail.note.unwrap_or_default())
        } else {
            let name = detail.row.title.as_deref().unwrap_or_default().to_owned();
            TextForm::build(t!("Name")).placeholder(t!("A name you will search for")).text(name)
        };
        let form = form.allow_empty().keep_changes().open(
            move |entry, cx| {
                model.update(cx, |model, cx| match act {
                    Act::Note => model.set_note(clip, entry.text, cx),
                    _ => model.set_title(clip, entry.text, cx),
                });
            },
            window,
            cx,
        );
        Overlay::show(form, at, self, cx);
    }

    pub(super) fn show_folder_menu(
        &mut self,
        group: GroupId,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let model = self.model.clone();
        let delete = on(&cx.entity(), move |panel, _, cx| panel.delete_folder(group, cx));
        groups::show_menu(self, group, at, delete, &model, window, cx);
    }

    fn delete_folder(&mut self, group: GroupId, cx: &mut Context<Self>) {
        let Some(name) = self.model.read(cx).group(group).map(|group| group.name.clone()) else { return };
        self.model.update(cx, |model, cx| model.delete_group(group, cx));
        self.tell(t!("Deleted the folder {folder}", folder = name), true, cx);
    }

    pub(super) fn show_new_folder(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let model = self.model.clone();
        groups::show_new_group(self, Vec::new(), None, at, &model, window, cx);
    }

    /// What the types above the list leave out, and how much of a clip the cards show.
    pub(super) fn show_filters(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let panel = cx.entity();
        let kind = |label: &'static str, icon: Icon, kind: Kind| {
            let kinds = KindSet::of(&[kind]);
            let active = self.kinds == kinds;
            let next = if active { KindSet::EMPTY } else { kinds };
            Item::new(label, on(&panel, move |panel, _, cx| panel.set_kinds(next, cx)))
                .icon(icon)
                .checked(active)
        };
        let unfiled = self.spot == Spot::Unfiled;
        let next = if unfiled { Spot::Latest } else { Spot::Unfiled };
        let density = self.model.read(cx).settings().panel.density;
        let size = |label: &'static str, icon: Icon, value: Density| {
            let set = on(&panel, move |panel, _, cx| {
                panel.model.update(cx, |model, cx| {
                    model.update_settings(|settings| settings.panel.density = value, cx);
                });
                panel.feed.refresh(false, &panel.model, cx);
                cx.notify();
            });
            Item::new(label, set).icon(icon).checked(density == value)
        };
        let menu = Menu::build()
            .width(px(230.))
            .section(t!("Only show"))
            .item(
                Item::new(t!("Not in a folder"), on(&panel, move |panel, _, cx| panel.set_spot(next, cx)))
                    .icon(Icon::Archive)
                    .checked(unfiled),
            )
            .item(kind(t!("Email addresses"), Icon::Mail, Kind::Email))
            .item(kind(t!("Phone numbers"), Icon::Phone, Kind::Phone))
            .section(t!("Clips"))
            .item(size(t!("Lines"), Icon::List, Density::OneLine))
            .item(size(t!("Cards"), Icon::Grid, Density::Standard))
            .item(size(t!("Large cards"), Icon::TextMore, Density::Roomy))
            .open(window, cx);
        Overlay::show(menu, at, self, cx);
    }

    pub(super) fn show_more(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let panel = cx.entity();
        let request = |request: Request| on(&panel, move |_, _, cx| cx.emit(request.clone()));
        let model = self.model.read(cx);
        let paused = model.settings().capture.paused;
        let shortcuts = &model.settings().shortcuts;
        let view = match self.view {
            PanelView::Hybrid => t!("Compact view"),
            PanelView::Compact => t!("Folders and details"),
        };
        let menu = Menu::build()
            .width(px(260.))
            .item(
                Item::new(view, on(&panel, |panel, window, cx| panel.switch_view(window, cx)))
                    .icon(Icon::Sidebar)
                    .keys("secondary-b"),
            )
            .item(
                Item::new(t!("Keep this window open"), on(&panel, |panel, _, cx| panel.toggle_keep_open(cx)))
                    .icon(Icon::PinSmall)
                    .checked(self.keep_open),
            )
            .line()
            .item(
                Item::new(
                    if model.stack_in_use().is_some() { t!("End the stack") } else { t!("Collect a stack") },
                    on(&panel, |panel, _, cx| panel.toggle_stack(cx)),
                )
                .icon(Icon::Stack),
            )
            .items(Purpose::Picture.is_available().then(|| {
                Item::new(t!("Take a screenshot"), request(Request::Screenshot(Purpose::Picture)))
                    .icon(Icon::Screenshot)
                    .keys(shortcuts.screenshot.clone())
            }))
            .items(Purpose::Words.is_available().then(|| {
                Item::new(t!("Copy words from the screen"), request(Request::Screenshot(Purpose::Words)))
                    .icon(Icon::ScanText)
                    .keys(shortcuts.read_screen.clone())
            }))
            .line()
            .item(
                Item::new(
                    if paused { t!("Record again") } else { t!("Pause recording") },
                    on(&panel, |panel, _, cx| panel.toggle_pause(cx)),
                )
                .icon(if paused { Icon::Play } else { Icon::Pause }),
            )
            .line()
            .item(
                Item::new(t!("Guide"), request(Request::Settings(SettingsPage::Guide))).icon(Icon::Lightbulb),
            )
            .item(
                Item::new(t!("Settings"), request(Request::Settings(SettingsPage::General)))
                    .icon(Icon::Settings)
                    .keys("secondary-,"),
            )
            .item(Item::new(t!("Quit Copyard"), request(Request::Quit)).icon(Icon::Power))
            .open(window, cx);
        Overlay::show(menu, at, self, cx);
    }

    pub fn toggle_keep_open(&mut self, cx: &mut Context<Self>) {
        self.keep_open = !self.keep_open;
        cx.notify();
    }

    pub(super) fn toggle_stack(&mut self, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| model.toggle_stack(cx));
    }
}

/// A menu item's action that works on the panel.
fn on(
    panel: &Entity<Panel>,
    run: impl Fn(&mut Panel, &mut Window, &mut Context<Panel>) + 'static,
) -> impl Fn(&mut Window, &mut App) + 'static {
    let panel = panel.clone();
    move |window, cx| panel.update(cx, |panel, cx| run(panel, window, cx))
}
