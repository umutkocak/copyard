//! Brings the panel into the states that [`crate::snapshot`] draws. It does what a user would
//! do, through the same functions.

use std::time::Duration;

use copyard_core::{
    ClipId, ClipRow, Kind, KindSet,
    settings::PanelView,
    smart::{Reason, Suggestion},
};
use gpui::{
    App, Context, Keystroke, ListOffset, Modifiers, ModifiersChangedEvent, MouseMoveEvent, PlatformInput,
    Point, Window, px,
};

use super::{
    Opening, Panel,
    compact::{At, Entry},
    spot::Spot,
};
use crate::{
    clip::actions::Act,
    model::stack::{self, Stack},
};

/// Runs after the window has drawn itself, because only then it takes keys and the pointer.
fn later(window: &mut Window, cx: &mut Context<Panel>, run: impl FnOnce(&mut Window, &mut App) + 'static) {
    cx.spawn_in(window, async move |_, cx| {
        cx.background_executor().timer(Duration::from_millis(100)).await;
        let _ = cx.update(run);
    })
    .detach();
}

impl Panel {
    /// Opens the panel as if the user came from the first app with clips.
    pub fn demo_open(&mut self, view: PanelView, window: &mut Window, cx: &mut Context<Self>) {
        let front =
            self.model.read(cx).apps_by_count().iter().find(|app| &*app.name == "Browser").map(|app| app.id);
        self.open(Opening { view: Some(view), front, ..Default::default() }, window, cx);
    }

    pub fn demo_search(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |search, cx| search.set_value(text.to_owned(), window, cx));
        self.search_again(cx);
    }

    /// Presses Tab on what the search understood.
    pub fn demo_take(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.take_offer(window, cx);
    }

    /// Presses Shift+Tab in the search.
    pub fn demo_give_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.give_back(window, cx);
    }

    /// Chooses the first clip of a kind.
    pub fn demo_choose(&mut self, kind: Kind, cx: &mut Context<Self>) {
        self.demo_choose_first(|row| row.kind == kind, cx);
    }

    pub fn demo_choose_first(&mut self, wanted: impl Fn(&ClipRow) -> bool, cx: &mut Context<Self>) {
        let index =
            (0..self.feed.len()).find(|index| self.feed.item(*index).is_some_and(|item| wanted(&item.row)));
        if let Some(index) = index {
            self.choose(index, cx);
        }
    }

    /// Chooses the first clip with this in its text.
    pub fn demo_choose_text(&mut self, text: &str, cx: &mut Context<Self>) {
        let index = (0..self.feed.len())
            .find(|index| self.feed.item(*index).is_some_and(|item| item.row.preview.contains(text)));
        if let Some(index) = index {
            self.choose(index, cx);
            // Two clips above it stay on screen.
            let top = ListOffset { item_ix: index.saturating_sub(2), offset_in_item: px(0.) };
            self.feed.list().scroll_to(top);
            self.fit_menu(cx);
        }
    }

    /// Presses or lets go of keys such as Alt, once the first frame is there.
    pub fn demo_hold(&mut self, modifiers: Modifiers, window: &mut Window, cx: &mut Context<Self>) {
        later(window, cx, move |window, cx| {
            let event = ModifiersChangedEvent { modifiers, ..Default::default() };
            window.dispatch_event(PlatformInput::ModifiersChanged(event), cx);
        });
    }

    /// Types into whatever has the focus, once the first frame is there.
    pub fn demo_type(&mut self, text: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        later(window, cx, move |window, cx| {
            for letter in text.split_inclusive(|_: char| true) {
                if let Ok(key) = Keystroke::parse(letter) {
                    window.dispatch_keystroke(key, cx);
                }
            }
        });
    }

    /// Moves the pointer, once the first frame is there.
    pub fn demo_point_at(&mut self, at: (f32, f32), window: &mut Window, cx: &mut Context<Self>) {
        later(window, cx, move |window, cx| {
            let position = Point::new(px(at.0), px(at.1));
            let event = MouseMoveEvent { position, ..Default::default() };
            window.dispatch_event(PlatformInput::MouseMove(event), cx);
        });
    }

    pub fn demo_steps(&mut self, steps: usize, extend: bool, cx: &mut Context<Self>) {
        (0..steps).for_each(|_| self.step(1, extend, cx));
    }

    pub fn demo_folder(&mut self, name: &str, cx: &mut Context<Self>) {
        let group =
            self.model.read(cx).groups().iter().find(|group| &*group.name == name).map(|group| group.id);
        self.demo_place(group.map(Spot::Folder), cx);
    }

    /// Chooses the place for the app the user came from.
    pub fn demo_for_front(&mut self, cx: &mut Context<Self>) {
        self.demo_place(self.for_front(), cx);
    }

    fn demo_place(&mut self, spot: Option<Spot>, cx: &mut Context<Self>) {
        let Some(spot) = spot else { return };
        match self.view {
            PanelView::Hybrid => self.set_spot(spot, cx),
            PanelView::Compact => self.menu.at = At::Entry(Entry::Place(spot)),
        }
    }

    pub fn demo_paste_as(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu.at = At::Entry(Entry::PasteAs);
        self.go_in(window, cx);
    }

    pub fn demo_go_in(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go_in(window, cx);
    }

    pub fn demo_kind(&mut self, kind: Kind, cx: &mut Context<Self>) {
        self.set_kinds(KindSet::of(&[kind]), cx);
    }

    pub fn demo_details(&mut self, cx: &mut Context<Self>) {
        self.set_details(!self.details, cx);
    }

    /// Puts the chosen clip into a folder.
    pub fn demo_file(&mut self, folder: &str, cx: &mut Context<Self>) {
        let group = self.model.read(cx).groups().iter().find(|group| &*group.name == folder);
        let group = group.map(|group| group.id);
        self.file(self.targets(), group, cx);
    }

    /// Offers a folder for the newest clip.
    pub fn demo_suggest(&mut self, folder: &str, cx: &mut Context<Self>) {
        let group = self.model.read(cx).groups().iter().find(|group| &*group.name == folder);
        let (Some(group), Some(item)) = (group.map(|group| group.id), self.feed.item(0)) else { return };
        let suggestion = Suggestion { group, confidence: 0.9, reason: Reason::Words(vec!["honey".into()]) };
        let clip = item.row.id;
        self.model.update(cx, |model, _| model.demo_suggest(clip, suggestion));
    }

    /// Whether a picture in the details is still being read.
    pub fn demo_is_loading(&self, cx: &gpui::App) -> bool {
        self.detail.read(cx).is_loading()
    }

    pub fn demo_preview(&mut self, cx: &mut Context<Self>) {
        self.toggle_preview(cx);
    }

    pub fn demo_act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        self.act(act, window, cx);
    }

    /// A change was not saved when the panel closed.
    pub fn demo_unsaved(&mut self, cx: &mut Context<Self>) {
        self.offer_last_change(cx);
    }

    pub fn demo_actions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let clips = self.targets();
        self.show_actions(clips, Point::new(px(560.), px(230.)), window, cx);
    }

    /// A damaged history was put aside.
    pub fn demo_damaged(&mut self, cx: &mut Context<Self>) {
        self.model.update(cx, |model, _| model.set_damaged(Some("clips.damaged".into())));
    }

    /// A stack of two parts is waiting, or asleep.
    pub fn demo_stack(&mut self, sleeps: bool, cx: &mut Context<Self>) {
        let parts =
            ["Ada Lovelace", "ada@example.com"].map(|part| stack::Entry::Part(ClipId(1), part.into()));
        let mut stack = Stack::of(parts.into());
        stack.set_sleeping(sleeps);
        self.model.update(cx, |model, cx| model.set_stack(Some(stack), cx));
    }

    pub fn demo_more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_more(Point::new(px(390.), px(140.)), window, cx);
    }
}
