//! Whole sessions with the panel, played with keys and clicks in a window that nobody sees.

use std::{cell::RefCell, rc::Rc, sync::mpsc, time::Instant};

use copyard_core::{
    Capture, Format, GroupColor, Payload, Store,
    settings::{OnClick, Settings},
    time,
};
use copyard_platform::window::Screen;
use gpui::{
    Modifiers, OperatingSystem, Pixels, PlatformInfo, PlatformTarget, TestAppContext, VisualTestContext,
};

use super::*;
use crate::{
    clip::LINE_HEIGHT,
    testing::{self, MINUTE},
};

const VIEWS: [PanelView; 2] = [PanelView::Hybrid, PanelView::Compact];
/// No request to the shell.
const NOTHING: [&str; 0] = [];

/// The panel in a window, and what it asked the shell for.
struct Stage<'a> {
    panel: Entity<Panel>,
    model: Entity<Model>,
    requests: Rc<RefCell<Vec<String>>>,
    cx: &'a mut VisualTestContext,
}

/// Puts the clips that begin with "work" into a folder "Work", which has another one inside.
fn with_folder(store: &mut Store) {
    let work = store.add_group("Work", GroupColor::Blue, None).unwrap();
    store.add_group("Inner", GroupColor::Green, Some(work)).unwrap();
    let rows = store.page(&Query::default(), 0, 100).unwrap().rows;
    let ids: Vec<_> = rows.iter().filter(|row| row.preview.starts_with("work")).map(|row| row.id).collect();
    store.set_group(&ids, Some(work)).unwrap();
}

impl<'a> Stage<'a> {
    /// The panel with these texts. The last one is the newest, and their numbers begin with 1.
    fn new(view: PanelView, texts: &[&str], cx: &'a mut TestAppContext) -> Stage<'a> {
        Stage::with(view, texts, |_| {}, cx)
    }

    fn with(
        view: PanelView,
        texts: &[&str],
        prepare: impl FnOnce(&mut Store),
        cx: &'a mut TestAppContext,
    ) -> Stage<'a> {
        let mut settings = Settings::default();
        settings.panel.view = view;
        let fill = |store: &mut Store| {
            testing::copy_all(texts, store);
            prepare(store);
        };
        let model = testing::model(settings, fill, cx);
        let requests = Rc::new(RefCell::new(Vec::new()));
        let (panel, cx) = cx.add_window_view({
            let model = model.clone();
            |window, cx| Panel::new(model, window, cx)
        });
        let heard = requests.clone();
        cx.update(|_, cx| {
            cx.subscribe(&panel, move |_, request: &Request, _| {
                heard.borrow_mut().push(format!("{request:?}"))
            })
            .detach();
        });
        let mut stage = Stage { panel, model, requests, cx };
        stage.open(view, None);
        stage
    }

    fn open(&mut self, view: PanelView, screen: Option<&Screen>) {
        self.panel_do(|panel, window, cx| {
            panel.open(Opening { screen, view: Some(view), ..Default::default() }, window, cx);
            cx.notify();
        });
        self.settle();
    }

    fn close(&mut self) {
        self.panel_do(|panel, _, cx| {
            panel.closed(cx);
            cx.notify();
        });
        self.settle();
    }

    fn panel_do<R>(&mut self, run: impl FnOnce(&mut Panel, &mut Window, &mut Context<Panel>) -> R) -> R {
        let panel = self.panel.clone();
        self.cx.update(|window, cx| panel.update(cx, |panel, cx| run(panel, window, cx)))
    }

    fn model_do<R>(&mut self, run: impl FnOnce(&mut Model, &mut Context<Model>) -> R) -> R {
        let model = self.model.clone();
        let done = self.cx.update(|_, cx| model.update(cx, run));
        self.settle();
        done
    }

    fn read<R>(&mut self, run: impl FnOnce(&Panel, &App) -> R) -> R {
        let panel = self.panel.clone();
        self.cx.update(|_, cx| run(panel.read(cx), cx))
    }

    /// Lets the clip thread and the interface finish what they have to do.
    fn settle(&mut self) {
        for _ in 0..4 {
            self.cx.run_until_parked();
            let (done, wait) = mpsc::channel();
            let worker = self.cx.update(|_, cx| self.model.read(cx).worker().clone());
            drop(worker.run(move |_| {
                let _ = done.send(());
                Ok(())
            }));
            wait.recv().unwrap();
            self.cx.run_until_parked();
        }
    }

    /// A Mac has Cmd where the others have Ctrl.
    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(&keys.replace("ctrl-", "secondary-"));
        self.settle();
    }

    /// Clicks a button of the panel, found by its id.
    fn click(&mut self, id: &'static str) {
        let bounds = self.cx.debug_bounds(id).unwrap_or_else(|| panic!("no button {id}"));
        self.cx.simulate_mouse_move(bounds.center(), None, Modifiers::none());
        self.cx.simulate_click(bounds.center(), Modifiers::none());
        self.settle();
    }

    /// Moves the pointer there and waits until a tooltip has had its time.
    fn rest_at(&mut self, place: Point<Pixels>) {
        self.cx.simulate_mouse_move(place, None, Modifiers::none());
        self.cx.executor().advance_clock(Duration::from_secs(1));
        self.settle();
    }

    /// Presses the left button, moves the pointer and lets go only when it is said.
    fn pull(&mut self, from: Point<Pixels>, to: Point<Pixels>, release: bool) {
        self.cx.simulate_mouse_move(from, None, Modifiers::none());
        self.cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        self.cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::none());
        if release {
            self.cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        }
        self.settle();
    }

    /// The middle of a clip in the list.
    fn clip_at(&mut self, index: usize) -> Point<Pixels> {
        self.read(|panel, cx| match panel.view {
            PanelView::Hybrid => panel.feed.list().bounds_for_item(index).unwrap().center(),
            PanelView::Compact => panel.line_bounds(index, cx).unwrap().center(),
        })
    }

    /// Something is copied in another app.
    fn copy(&mut self, capture: Capture) {
        let worker = self.cx.update(|_, cx| self.model.read(cx).worker().clone());
        worker.capture(capture);
        self.settle();
    }

    /// What the clip thread does by itself within half a minute, see `State::next_tidy`.
    fn tidy(&mut self) {
        let worker = self.cx.update(|_, cx| self.model.read(cx).worker().clone());
        drop(worker.run(|store| store.prune(&Settings::default().history, time::now()).map(drop)));
        self.settle();
    }

    fn requests(&self) -> Vec<String> {
        self.requests.borrow().clone()
    }

    /// The texts of all clips, from the top.
    fn stored(&mut self) -> Vec<String> {
        self.model_do(|model, cx| {
            let rows = model.page(&Query::default(), 0, 1000, cx).rows;
            rows.iter().map(|row| model.text(row.id).unwrap()).collect()
        })
    }

    /// The names of the clips in the list, from the top.
    fn names(&mut self) -> Vec<Option<String>> {
        self.read(|panel, _| {
            let name = |index| panel.feed.item(index).unwrap().row.title.as_deref().map(str::to_owned);
            (0..panel.feed.len()).map(name).collect()
        })
    }

    fn pinned(&mut self) -> Vec<bool> {
        self.read(|panel, _| {
            (0..panel.feed.len()).map(|index| panel.feed.item(index).unwrap().row.pinned).collect()
        })
    }

    /// The text of the first clip that is not scrolled away.
    fn first_in_sight(&mut self) -> String {
        self.read(|panel, _| {
            let index = match panel.view {
                PanelView::Hybrid => panel.feed.first_visible(),
                PanelView::Compact => panel.menu.top(),
            };
            panel.feed.item(index).unwrap().row.preview.to_string()
        })
    }

    fn chosen(&mut self) -> String {
        self.read(|panel, _| {
            panel.feed.current().map(|item| item.row.preview.to_string()).unwrap_or_default()
        })
    }

    /// What the editor of the clip holds, while there is one.
    fn edited(&mut self) -> Option<String> {
        self.read(|panel, cx| panel.detail.read(cx).editor_text(cx))
    }

    /// The text the details show.
    fn shown(&mut self) -> Option<String> {
        self.read(|panel, cx| panel.detail.read(cx).shown_text())
    }

    /// Whether this text of the clip on top is stored, or in the editor once it opens again.
    fn is_kept(&mut self, text: &str) -> bool {
        if self.edited().is_none() && !self.stored().iter().any(|stored| stored == text) {
            self.keys("home ctrl-e");
        }
        self.edited().as_deref() == Some(text) || self.stored().iter().any(|stored| stored == text)
    }

    fn notice(&mut self) -> String {
        self.read(|panel, _| panel.notice.as_ref().map(|notice| notice.text.to_string()).unwrap_or_default())
    }

    fn searches(&mut self) -> bool {
        let panel = self.panel.clone();
        self.cx.update(|window, cx| panel.read(cx).search.focus_handle(cx).is_focused(window))
    }

    fn is_dragging(&mut self) -> bool {
        self.cx.update(|_, cx| cx.has_active_drag())
    }
}

/// The panel with its keys on a Mac. The other systems can play this too.
#[gpui::test]
fn a_mac_has_keys_of_its_own(cx: &mut TestAppContext) {
    for view in VIEWS {
        let mut cx = cx.new_app();
        cx.set_platform_info(PlatformInfo { os: OperatingSystem::Mac, target: PlatformTarget::Native });
        let mut stage = Stage::new(view, &["one", "two", "three"], &mut cx);
        let has_details = stage.shown().is_some();
        stage.keys("cmd-y");
        assert_ne!(stage.shown().is_some(), has_details, "{view:?}");
        // Once something is typed, this is for the text.
        stage.keys("cmd-y o cmd-backspace");
        assert_eq!(stage.stored(), ["three", "two", "one"], "{view:?}");
        stage.keys("backspace cmd-backspace");
        assert_eq!(stage.stored(), ["two", "one"], "{view:?}");
    }
}

// The keys of the panel also work in everything that is open inside it.

#[gpui::test]
fn enter_makes_a_new_line_in_the_editor(cx: &mut TestAppContext) {
    for view in VIEWS {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(view, &["one", "two", "three"], &mut cx);
        stage.keys("ctrl-e enter x");
        assert_eq!(stage.requests(), NOTHING, "{view:?}");
        stage.keys("ctrl-s");
        assert_eq!(stage.stored(), ["\nxthree", "two", "one"], "{view:?}");
    }
}

#[gpui::test]
fn the_editor_keeps_its_keys(cx: &mut TestAppContext) {
    let mut wrong = Vec::new();
    for view in VIEWS {
        for keys in ["space", "delete", "down", "left", "right", "ctrl-a", "ctrl-c", "ctrl-z", "1"] {
            let mut cx = cx.new_app();
            let mut stage = Stage::new(view, &["one", "two", "three"], &mut cx);
            stage.keys("ctrl-e");
            stage.keys(keys);
            let (edited, stored, requests) = (stage.edited(), stage.stored().len(), stage.requests());
            let marked = stage.read(|panel, _| panel.targets().len());
            if edited.is_none() || (stored, marked) != (3, 1) || !requests.is_empty() {
                wrong.push(format!(
                    "{view:?} {keys}: {edited:?}, {stored} clips, {marked} marked, {requests:?}"
                ));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[gpui::test]
fn enter_saves_a_name(cx: &mut TestAppContext) {
    for view in VIEWS {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(view, &["one", "two", "three"], &mut cx);
        stage.keys("f2 a space b enter");
        assert_eq!(stage.requests(), NOTHING, "{view:?}");
        assert_eq!(stage.names(), [Some("a b".into()), None, None], "{view:?}");
    }
}

#[gpui::test]
fn the_action_menu_has_the_keyboard(cx: &mut TestAppContext) {
    for view in VIEWS {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(view, &["one", "two", "three"], &mut cx);
        stage.keys("ctrl-k down");
        assert_eq!(stage.chosen(), "three", "{view:?}");
        stage.keys("escape");
        assert_eq!(stage.requests(), NOTHING, "{view:?}");
        assert!(stage.read(|panel, _| panel.overlay.is_none()), "{view:?}");
    }
}

// What somebody wrote must not disappear.

#[gpui::test]
fn an_edit_outlives_the_panel(cx: &mut TestAppContext) {
    for view in VIEWS {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(view, &["one", "two", "three"], &mut cx);
        stage.keys("ctrl-e x");
        // Another window gets the focus.
        stage.close();
        stage.open(view, None);
        assert!(stage.is_kept("xthree"), "{view:?} {:?} {:?}", stage.stored(), stage.edited());
    }
}

#[gpui::test]
fn an_edit_outlives_a_new_copy(cx: &mut TestAppContext) {
    for view in VIEWS {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(view, &["one", "two", "three"], &mut cx);
        stage.panel_do(|panel, _, cx| panel.toggle_keep_open(cx));
        stage.keys("ctrl-e x");
        stage.copy(Capture::text("four", time::now()));
        let (stored, edited) = (stage.stored(), stage.edited());
        let is_safe = stored.contains(&"xthree".into()) || edited.as_deref() == Some("xthree");
        assert!(is_safe, "{view:?} {stored:?} {edited:?}");
    }
}

#[gpui::test]
fn an_edit_outlives_a_click_on_another_clip(cx: &mut TestAppContext) {
    let mut stage = Stage::new(PanelView::Hybrid, &["one", "two", "three"], cx);
    stage.model_do(|model, cx| {
        model.update_settings(|settings| settings.panel.on_click = OnClick::Select, cx)
    });
    stage.keys("ctrl-e x");
    let other = stage.clip_at(2);
    stage.pull(other, other, true);
    assert!(stage.is_kept("xthree"), "{:?} {:?}", stage.stored(), stage.edited());
}

#[gpui::test]
fn a_change_that_is_not_saved_is_offered_again(cx: &mut TestAppContext) {
    for view in VIEWS {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(view, &["one", "two", "three"], &mut cx);
        stage.keys("ctrl-e x");
        stage.close();
        stage.open(view, None);
        assert_eq!(stage.notice(), "Your last change is not saved", "{view:?}");
        // Something else is copied and chosen before it is taken up again.
        stage.copy(Capture::text("four", time::now()));
        stage.click("offer");
        assert_eq!(
            (stage.edited().as_deref(), stage.chosen().as_str()),
            (Some("xthree"), "three"),
            "{view:?}"
        );
        stage.keys("ctrl-s");
        assert_eq!(stage.stored(), ["four", "xthree", "two", "one"], "{view:?}");
        stage.close();
        stage.open(view, None);
        assert_eq!(stage.notice(), "", "{view:?}");
    }
}

#[gpui::test]
fn a_discarded_change_comes_back_only_on_request(cx: &mut TestAppContext) {
    for view in VIEWS {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(view, &["one", "two", "three"], &mut cx);
        stage.keys("ctrl-e x escape");
        assert_eq!((stage.edited(), stage.notice().as_str()), (None, "Change discarded"), "{view:?}");
        stage.click("offer");
        assert_eq!(stage.edited().as_deref(), Some("xthree"), "{view:?}");
        stage.keys("escape ctrl-e");
        assert_eq!(stage.edited().as_deref(), Some("three"), "{view:?}");
    }
}

#[gpui::test]
fn a_name_is_kept_when_the_panel_closes(cx: &mut TestAppContext) {
    for (keys, name) in [("f2 a b", Some("ab")), ("f2 a b escape", None)] {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(PanelView::Hybrid, &["one"], &mut cx);
        stage.keys(keys);
        stage.close();
        stage.open(PanelView::Hybrid, None);
        assert_eq!(stage.names(), [name.map(str::to_owned)], "{keys}");
    }
}

// The numbers in the compact view.

/// The first nine clips keep their digits wherever the list is. A digit never pastes a clip that
/// is not in sight, so nothing happens when somebody types the number of a clip further down.
#[gpui::test]
fn a_digit_belongs_to_one_clip_however_far_the_list_is_turned(cx: &mut TestAppContext) {
    let texts: Vec<String> = (1..=30).map(|number| format!("clip {number}")).collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    for (keys, pasted) in [
        ("3", Some(28)),
        // The third to the eleventh clip are in sight.
        ("down down down down down down down down down down 3", Some(28)),
        ("down down down down down down down down down down 1", None),
        ("down down down down down down down down down down 1 1", None),
        ("end 1", None),
        ("end home 1", Some(30)),
    ] {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(PanelView::Compact, &texts, &mut cx);
        stage.keys(keys);
        let pasted: Vec<_> = pasted.iter().map(|id| format!("Paste([ClipId({id})], Original)")).collect();
        assert_eq!(stage.requests(), pasted, "{keys}");
    }
}

// The details of a clip in a folder, in the compact view.

#[gpui::test]
fn a_clip_in_a_folder_can_be_edited_twice(cx: &mut TestAppContext) {
    let texts = ["work c", "work b", "work a", "two", "one"];
    let mut stage = Stage::with(PanelView::Compact, &texts, with_folder, cx);
    stage.keys("tab right space ctrl-e x ctrl-s");
    assert!(stage.stored().contains(&"xwork a".into()));
    stage.keys("ctrl-e y ctrl-s");
    let stored = stage.stored();
    assert!(stored.contains(&"yxwork a".into()), "{stored:?}");
}

#[gpui::test]
fn enter_pastes_the_clip_in_the_details_of_a_folder(cx: &mut TestAppContext) {
    let texts = ["work c", "work b", "work a", "two", "one"];
    let mut stage = Stage::with(PanelView::Compact, &texts, with_folder, cx);
    stage.keys("tab right space enter");
    assert_eq!(stage.requests(), ["Paste([ClipId(3)], Original)"]);
}

#[gpui::test]
fn the_details_in_a_folder_go_on_after_deleting(cx: &mut TestAppContext) {
    let texts = ["work c", "work b", "work a", "two", "one"];
    let mut stage = Stage::with(PanelView::Compact, &texts, with_folder, cx);
    stage.keys("tab right space");
    assert_eq!(stage.shown().as_deref(), Some("work a"));
    stage.keys("delete");
    // Another delete would hit this one, so it must be seen.
    assert_eq!(stage.shown().as_deref(), Some("work b"), "{:?}", stage.stored());
}

// The mouse.

fn screen_with_pointer(x: i32, y: i32) -> Screen {
    let bounds = Frame { x: 0, y: 0, width: 1920, height: 1080 };
    let work_area = Frame { height: 1032, ..bounds };
    Screen { pointer: Some((x, y)), bounds, work_area, scale: 1., notch: None }
}

/// The menu has to stay on the screen, so it often opens under the pointer. Windows then sends a
/// message with the place of the pointer, although nobody touched the mouse.
#[gpui::test]
fn a_resting_pointer_chooses_nothing(cx: &mut TestAppContext) {
    let texts: Vec<String> = (1..=20).map(|number| format!("clip {number}")).collect();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    let mut stage = Stage::new(PanelView::Compact, &texts, cx);
    stage.close();
    stage.open(PanelView::Compact, Some(&screen_with_pointer(960, 700)));
    let window = stage.read(|panel, _| panel.frame().unwrap());
    let pointer = Point::new(px((960 - window.x) as f32), px((700 - window.y) as f32));
    stage.cx.simulate_mouse_move(pointer, None, Modifiers::none());
    stage.settle();
    stage.keys("enter");
    assert_eq!(stage.requests(), ["Paste([ClipId(20)], Original)"]);
}

#[gpui::test]
fn a_moving_pointer_chooses_the_line_below_it(cx: &mut TestAppContext) {
    let mut stage = Stage::new(PanelView::Compact, &["one", "two", "three"], cx);
    let (second, third) = (stage.clip_at(1), stage.clip_at(2));
    stage.cx.simulate_mouse_move(third, None, Modifiers::none());
    stage.cx.simulate_mouse_move(second, None, Modifiers::none());
    stage.settle();
    stage.keys("enter");
    assert_eq!(stage.requests(), ["Paste([ClipId(2)], Original)"]);
}

/// The panes keep the mouse to themselves. Whoever moves the panel or pulls at its edge is over
/// one of them most of the time, and lets go there.
#[gpui::test]
fn a_drag_of_the_panel_ends_where_the_mouse_is_released(cx: &mut TestAppContext) {
    if pointer().is_none() {
        return; // This desktop does not say where the mouse is.
    }
    for view in VIEWS {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(view, &["one", "two", "three"], &mut cx);
        stage.close();
        stage.open(view, Some(&screen_with_pointer(400, 200)));
        let sign = stage.cx.debug_bounds("handle").unwrap().center();
        let over_a_pane = sign + Point::new(px(30.), px(60.));
        stage.pull(sign, over_a_pane, false);
        assert!(stage.read(|panel, _| panel.drag.is_some()), "{view:?}");
        stage.cx.simulate_mouse_up(over_a_pane, MouseButton::Left, Modifiers::none());
        assert!(stage.read(|panel, _| panel.drag.is_none()), "{view:?}");
        assert_eq!(stage.requests(), NOTHING);
    }
}

/// Whoever presses a button does not wait for its name, and the menu opens where it would be.
#[gpui::test]
fn a_pressed_button_keeps_its_name_to_itself(cx: &mut TestAppContext) {
    let mut stage = Stage::new(PanelView::Hybrid, &["one"], cx);
    let filter = stage.cx.debug_bounds("filter").unwrap().center();
    stage.rest_at(filter);
    assert!(stage.cx.debug_bounds("tooltip").is_some());
    stage.cx.simulate_click(filter, Modifiers::none());
    stage.rest_at(filter + Point::new(px(1.), px(0.)));
    assert!(stage.cx.debug_bounds("tooltip").is_none());
}

/// The name is on its way when the button is pressed at once, and the menu lies over the button then.
#[gpui::test]
fn a_menu_opens_before_the_name_of_its_button(cx: &mut TestAppContext) {
    let mut stage = Stage::new(PanelView::Hybrid, &["one"], cx);
    let more = stage.cx.debug_bounds("more").unwrap().center();
    stage.cx.simulate_mouse_move(more, None, Modifiers::none());
    stage.cx.simulate_click(more, Modifiers::none());
    stage.settle();
    stage.cx.executor().advance_clock(Duration::from_secs(1));
    stage.settle();
    assert!(stage.cx.debug_bounds("tooltip").is_none());
}

#[gpui::test]
fn a_dragged_clip_hangs_at_the_pointer(cx: &mut TestAppContext) {
    for view in VIEWS {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(view, &["one", "two", "three"], &mut cx);
        let clip = stage.clip_at(0);
        let pointer = clip + Point::new(px(-120.), px(50.));
        stage.pull(clip, clip + Point::new(px(-20.), px(10.)), false);
        stage.cx.simulate_mouse_move(pointer, Some(MouseButton::Left), Modifiers::none());
        stage.settle();
        let label = stage.cx.debug_bounds("drag-label").unwrap();
        assert_eq!(label.origin, pointer + Point::new(px(10.), px(12.)), "{view:?}");
    }
}

/// Hands are not still. Windows itself calls it dragging from 4 pixels on.
#[gpui::test]
fn the_pointer_may_move_a_little_in_a_click(cx: &mut TestAppContext) {
    for view in VIEWS {
        for by in [2., 3.] {
            let mut cx = cx.new_app();
            let mut stage = Stage::new(view, &["one", "two", "three"], &mut cx);
            let clip = stage.clip_at(1);
            stage.pull(clip, clip + Point::new(px(by), px(0.)), true);
            assert_eq!(stage.requests(), ["Paste([ClipId(2)], Original)"], "{view:?}, {by} pixels");
        }
    }
}

#[gpui::test]
fn the_pointer_may_move_a_little_on_a_folder(cx: &mut TestAppContext) {
    let mut stage = Stage::with(PanelView::Hybrid, &["work a", "two", "one"], with_folder, cx);
    // The highlight, two places and the title of the folders come before the first folder.
    let folder = stage.read(|panel, cx| {
        let folders = panel.model.read(cx).groups().len();
        let row = panel.tree.bounds_for_item(panel.tree.children_count() - folders).unwrap();
        row.center() + panel.tree.offset()
    });
    stage.pull(folder, folder + Point::new(px(4.), px(0.)), true);
    assert_eq!(stage.read(|panel, _| panel.spot), Spot::Folder(GroupId(1)));
}

#[gpui::test]
fn the_pointer_may_move_a_little_beside_the_menu(cx: &mut TestAppContext) {
    let texts = ["work c", "work b", "work a", "two", "one"];
    let mut stage = Stage::with(PanelView::Compact, &texts, with_folder, cx);
    stage.keys("tab right");
    let clip = stage.read(|panel, cx| {
        let flyout = panel.menu.flyout.as_ref().unwrap();
        let row = panel.flyout_top(flyout, cx) + Panel::flyout_row(flyout);
        let left = layout::MARGIN + MENU.0 + layout::FLYOUT_GAP;
        Point::new(px(left + layout::FLYOUT / 2.), px(layout::MARGIN + row + LINE_HEIGHT / 2.))
    });
    stage.pull(clip, clip + Point::new(px(4.), px(0.)), true);
    assert_eq!(stage.requests(), ["Paste([ClipId(3)], Original)"]);
}

/// Over a pane and in the gap between two of them it can still be dropped in the panel.
#[gpui::test]
fn a_clip_can_be_dragged_out_of_the_panel(cx: &mut TestAppContext) {
    for view in VIEWS {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(view, &["one", "two", "three"], &mut cx);
        let clip = stage.clip_at(1);
        stage.pull(clip, clip + Point::new(px(40.), px(30.)), false);
        assert_eq!((stage.is_dragging(), stage.requests()), (true, Vec::new()), "{view:?}");
        stage.cx.simulate_mouse_move(
            Point::new(px(-20.), clip.y),
            Some(MouseButton::Left),
            Modifiers::none(),
        );
        stage.settle();
        // Where the system cannot take the clip yet, the drag goes on in the panel.
        let left = if copyard_platform::drag::is_available() {
            (false, vec!["DragOut([ClipId(2)])".to_owned()])
        } else {
            (true, Vec::new())
        };
        assert_eq!((stage.is_dragging(), stage.requests()), left, "{view:?}");
    }
}

#[gpui::test]
fn escape_ends_a_drag(cx: &mut TestAppContext) {
    let mut stage = Stage::with(PanelView::Hybrid, &["work a", "two", "one"], with_folder, cx);
    let clip = stage.clip_at(0);
    stage.pull(clip, clip + Point::new(px(-60.), px(10.)), false);
    assert!(stage.is_dragging());
    stage.keys("escape");
    assert_eq!((stage.is_dragging(), stage.requests()), (false, Vec::new()));
}

#[gpui::test]
fn only_the_selected_text_is_copied(cx: &mut TestAppContext) {
    let mut stage = Stage::new(PanelView::Hybrid, &["one", "two", "three four five six seven"], cx);
    let list = stage.read(|panel, _| panel.feed.list().viewport_bounds());
    let at = |x: f32| Point::new(list.right() + px(x), list.top() + px(20.));
    stage.pull(at(34.), at(132.), true);
    let selected = stage.cx.update(gpui_base::TextSelection::selected_text);
    assert!(!selected.is_empty() && selected.len() < 20, "{selected:?}");
    stage.keys("ctrl-c");
    assert_ne!(stage.requests(), ["Copy([ClipId(3)], Original)"], "only {selected:?} was selected");
}

// The keyboard after the editor.

#[cfg(windows)]
#[gpui::test]
fn only_a_short_text_can_be_typed_out(cx: &mut TestAppContext) {
    let long = "a long text ".repeat(1_000);
    for view in VIEWS {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(view, &[&long, "short"], &mut cx);
        stage.keys("ctrl-shift-enter");
        assert_eq!(stage.requests(), ["Type(ClipId(2))"], "{view:?}");
        stage.keys("down ctrl-shift-enter");
        assert_eq!(stage.requests().len(), 1, "{view:?}");
        assert_eq!(stage.notice(), "Only a short text can be typed out", "{view:?}");
    }
}

#[gpui::test]
fn the_keyboard_works_after_a_click_in_the_editor(cx: &mut TestAppContext) {
    for view in VIEWS {
        for button in ["save", "cancel"] {
            let mut cx = cx.new_app();
            let mut stage = Stage::new(view, &["one", "two", "three"], &mut cx);
            stage.keys("ctrl-e x");
            stage.click(button);
            assert_eq!(stage.edited(), None);
            assert!(stage.searches(), "{view:?}, {button}: no field has the keyboard");
        }
    }
}

#[gpui::test]
fn an_editor_that_is_not_shown_takes_no_keys(cx: &mut TestAppContext) {
    let mut stage = Stage::new(PanelView::Compact, &["one", "two", "three"], cx);
    // On to "Paste as", above the clips.
    stage.keys("up ctrl-e");
    let is_shown =
        stage.read(|panel, _| panel.menu.flyout.as_ref().is_some_and(|flyout| flyout.is_preview()));
    assert_eq!(stage.edited().is_some(), is_shown);
}

// Undo.

#[gpui::test]
fn undo_takes_back_what_the_message_tells(cx: &mut TestAppContext) {
    let mut stage = Stage::new(PanelView::Hybrid, &["one", "two", "three"], cx);
    // Closes the details, so that the only button to pin is the one on the card.
    stage.keys("space delete");
    assert_eq!(stage.notice(), "Deleted 1 clip");
    let two = stage.clip_at(0);
    stage.cx.simulate_mouse_move(two, None, Modifiers::none());
    stage.settle();
    stage.click("pin");
    assert_eq!((stage.notice().as_str(), stage.pinned()), ("Pinned 1 clip", vec![true, false]));
    stage.click("offer");
    assert_eq!(stage.pinned(), [false, false]);
    stage.keys("ctrl-z");
    assert_eq!(stage.stored(), ["three", "two", "one"]);
}

#[gpui::test]
fn undoing_a_pin_keeps_older_pins(cx: &mut TestAppContext) {
    let mut stage = Stage::new(PanelView::Hybrid, &["one", "two", "three"], cx);
    stage.keys("down ctrl-p");
    assert_eq!(stage.pinned(), [false, true, false]);
    stage.keys("ctrl-a ctrl-p ctrl-z");
    assert_eq!(stage.pinned(), [false, true, false]);
}

/// Windows repeats a key that is held after half a second for the first time, and then about
/// thirty times a second.
#[gpui::test]
fn holding_delete_takes_one_clip(cx: &mut TestAppContext) {
    let mut stage = Stage::new(PanelView::Hybrid, &["one", "two", "three"], cx);
    stage.keys("delete");
    for wait in [500, 33, 33] {
        std::thread::sleep(Duration::from_millis(wait));
        let keystroke = gpui::Keystroke::parse("delete").unwrap();
        stage.cx.simulate_event(gpui::KeyDownEvent {
            keystroke,
            is_held: true,
            prefer_character_input: false,
        });
        stage.settle();
    }
    assert_eq!(stage.stored(), ["two", "one"], "{}", stage.notice());
}

// What was put away on purpose.

/// Passwords stay while they are pinned or in a folder. Afterwards they have a whole day, however
/// long ago they were used, so there is time to undo it.
#[gpui::test]
fn a_password_outlives_its_pin_and_its_folder(cx: &mut TestAppContext) {
    const TOKEN: &str = concat!("ghp_", "16C7e42F292c6912E7710c838347Ae178B4a");
    let mut lost = Vec::new();
    for change in ["unpin", "take out", "delete the folder"] {
        let prepare = |store: &mut Store| {
            let old = testing::copy(Capture::text(TOKEN, time::now() - 2 * 24 * 60 * MINUTE), store);
            assert!(store.row(old).unwrap().sensitive);
            if change == "unpin" {
                store.set_pinned(&[old], true).unwrap();
            } else {
                let folder = store.add_group("Passwords", GroupColor::Blue, None).unwrap();
                store.set_group(&[old], Some(folder)).unwrap();
            }
        };
        let mut cx = cx.new_app();
        let mut stage = Stage::with(PanelView::Hybrid, &["one", "two"], prepare, &mut cx);
        stage.tidy();
        assert_eq!(stage.stored().len(), 3);
        let id = stage.read(|panel, _| {
            let rows = (0..panel.feed.len()).map(|index| &panel.feed.item(index).unwrap().row);
            rows.filter(|row| row.sensitive).map(|row| row.id).next().unwrap()
        });
        stage.model_do(|model, cx| match change {
            "unpin" => {
                model.set_pinned(vec![id], false, cx);
            }
            "take out" => model.file(vec![id], None, cx),
            // "Delete folder, keep its clips"
            _ => model.delete_group(GroupId(1), cx),
        });
        stage.tidy();
        stage.keys("ctrl-z");
        if stage.stored().len() != 3 {
            lost.push(format!("{change}: {:?}, {:?}", stage.stored(), stage.notice()));
        }
        // It is again where it does not get old.
        let row = stage.model_do(|model, _| model.detail(id)).map(|detail| detail.row);
        if !row.is_some_and(|row| row.pinned || row.group.is_some()) {
            lost.push(format!("{change} is not undone: {:?}", stage.notice()));
        }
    }
    assert!(lost.is_empty(), "{lost:#?}");
}

// Many clips, many files, many folders.

#[gpui::test]
fn the_chosen_folder_is_in_sight(cx: &mut TestAppContext) {
    const FOLDERS: usize = 30;
    let folders = |store: &mut Store| {
        for number in 1..=FOLDERS {
            store.add_group(&format!("Folder {number}"), GroupColor::Blue, None).unwrap();
        }
    };
    let mut stage = Stage::with(PanelView::Hybrid, &["one"], folders, cx);
    let mut hidden = Vec::new();
    for _ in 0..FOLDERS + 6 {
        stage.keys("tab");
        stage.read(|panel, _| {
            let (tree, Spot::Folder(folder)) = (&panel.tree, panel.spot) else { return };
            // The folders are the last rows.
            let row = tree.bounds_for_item(tree.children_count() - 1 - FOLDERS + folder.0 as usize).unwrap();
            let (end, pane) = (row.bottom() + tree.offset().y, tree.bounds().bottom());
            if end > pane {
                hidden.push(format!("Folder {} ends at {end:?}, the pane at {pane:?}", folder.0));
            }
        });
    }
    assert!(hidden.is_empty(), "{hidden:#?}");
}

/// "clip 1" to "clip 200", more than the list reads at a time.
fn many() -> Vec<String> {
    (1..=200).map(|number| format!("clip {number}")).collect()
}

#[gpui::test]
fn everything_means_every_clip(cx: &mut TestAppContext) {
    let texts = many();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    for keys in ["ctrl-a delete", "end ctrl-a delete"] {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(PanelView::Hybrid, &texts, &mut cx);
        stage.keys(keys);
        let left = stage.stored().len();
        assert_eq!(left, 0, "{keys}: {}", stage.notice());
    }
}

#[gpui::test]
fn marking_everything_leaves_the_list_where_it_is(cx: &mut TestAppContext) {
    let texts = many();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    for view in VIEWS {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(view, &texts, &mut cx);
        stage.keys("end up up");
        let before = stage.first_in_sight();
        stage.keys("ctrl-a");
        assert_eq!((stage.chosen(), stage.first_in_sight()), ("clip 3".into(), before), "{view:?}");
        assert_eq!(stage.read(|panel, _| panel.targets().len()), 200, "{view:?}");
    }
}

#[gpui::test]
fn home_and_end_go_all_the_way(cx: &mut TestAppContext) {
    let texts = many();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    for view in VIEWS {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(view, &texts, &mut cx);
        // From the last clip the compact view goes on to what is below the clips and from
        // there back to the first one.
        for (keys, clip) in [("end", "clip 1"), ("up", "clip 2"), ("home", "clip 200"), ("end", "clip 1")] {
            stage.keys(keys);
            assert_eq!(stage.chosen(), clip, "{view:?}, {keys}");
        }
        if view == PanelView::Compact {
            stage.keys("down home");
            assert_eq!(stage.chosen(), "clip 200");
        }
    }
}

#[gpui::test]
fn a_new_copy_does_not_move_the_last_clip_out_of_the_list(cx: &mut TestAppContext) {
    let texts = many();
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    for view in VIEWS {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(view, &texts, &mut cx);
        stage.keys("end");
        for text in ["new", "newer"] {
            stage.copy(Capture::text(text, time::now()));
            assert_eq!(stage.chosen(), "clip 1", "{view:?}, {text}");
        }
    }
}

/// The details list only the first ones, and do not wait for the disk.
#[gpui::test]
fn thousands_of_files_are_as_quick_as_a_hundred(cx: &mut TestAppContext) {
    let [few, many] = [100, 4000].map(|number| {
        let mut cx = cx.new_app();
        let mut stage = Stage::new(PanelView::Hybrid, &["one"], &mut cx);
        let paths: Vec<String> =
            (0..number).map(|n| format!("C:\\Photos\\Holiday\\IMG_{n:05}.jpg")).collect();
        let mut capture = Capture::text("", time::now());
        capture.payloads = vec![Payload::new(Format::Files, paths.join("\n").into_bytes())];
        stage.copy(capture);
        stage.keys("home");
        let start = Instant::now();
        for _ in 0..3 {
            stage.cx.update(|window, _| window.refresh());
            stage.cx.run_until_parked();
        }
        start.elapsed() / 3
    });
    assert!(many < few * 5, "a frame takes {many:?} instead of {few:?}");
}

#[gpui::test]
fn the_panel_points_to_the_guide_until_it_was_open_or_sent_away(cx: &mut TestAppContext) {
    let mut stage = Stage::new(PanelView::Hybrid, &["one", "two"], cx);
    for view in VIEWS {
        stage.model_do(|model, cx| {
            model.note_settings(
                |settings| (settings.general.welcomed, settings.general.guided) = (false, false),
                cx,
            );
        });
        stage.open(view, None);
        // Nobody was welcomed yet.
        assert!(stage.cx.debug_bounds("guide").is_none());
        stage.model_do(|model, cx| model.note_settings(|settings| settings.general.welcomed = true, cx));
        stage.open(view, None);
        stage.click("guide");
        assert_eq!(stage.requests().pop().as_deref(), Some("Settings(Guide)"));
        // The shell opens it, and that is where it is noted. Here somebody closes the line instead.
        stage.open(view, None);
        stage.click("no-guide");
        assert!(stage.cx.debug_bounds("guide").is_none());
        assert!(stage.model_do(|model, _| model.settings().general.guided));
        assert!(!stage.read(|panel, cx| panel.has_banner(cx)));
        // A state that matters more comes first.
        stage.model_do(|model, cx| {
            model.note_settings(|settings| settings.general.guided = false, cx);
            model.update_settings(|settings| settings.capture.paused = true, cx);
        });
        stage.open(view, None);
        assert!(stage.cx.debug_bounds("resume").is_some() && stage.cx.debug_bounds("guide").is_none());
        stage.model_do(|model, cx| model.update_settings(|settings| settings.capture.paused = false, cx));
    }
}

#[gpui::test]
fn a_label_says_more_about_buttons_whose_name_is_not_enough(cx: &mut TestAppContext) {
    let mut stage = Stage::new(PanelView::Hybrid, &["one"], cx);
    let height = |id: &'static str, stage: &mut Stage| {
        let place = stage.cx.debug_bounds(id).unwrap().center();
        stage.rest_at(place);
        stage.cx.debug_bounds("tooltip").unwrap().size.height
    };
    let (long, short) = (height("stack", &mut stage), height("settings", &mut stage));
    assert!(long > short + px(16.), "{long} {short}");
}
