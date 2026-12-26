//! What an overlay does with keys and the pointer, tried out in windows that nobody sees.

use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

use copyard_platform::{screen::Screen, window::Frame};
use gpui::{
    ClipboardItem, Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext,
    WindowHandle, point, px, size,
};

use super::{
    Covered, Session,
    frozen::Frozen,
    geometry::Area,
    style::Tool,
    view::{Event, Overlay},
};
use crate::{model::Model, request::Purpose};

/// The size of the invented screen in points. Each has two pixels in both directions.
const SIZE: (i32, i32) = (1000, 700);

fn model(cx: &mut TestAppContext) -> Entity<Model> {
    let model = cx.update(Model::empty);
    cx.update(super::bind_keys);
    model
}

/// An overlay on a screen that is black on the left and white on the right.
fn overlay(model: &Entity<Model>, cx: &mut TestAppContext) -> WindowHandle<Overlay> {
    let (model, (width, height)) = (model.clone(), SIZE);
    let half = |pixel: [u8; 4]| pixel.repeat(width as usize);
    let row = [half([0, 0, 0, 255]), half([255; 4])].concat();
    let frozen = Frozen::new(width * 2, height * 2, row.repeat(height as usize * 2)).unwrap();
    let frame = Frame { x: 0, y: 0, width: width * 2, height: height * 2 };
    let window = cx.open_window(size(px(width as f32), px(height as f32)), |window, cx| {
        let screen = Screen { id: 1, frame, scale: 2. };
        let mut overlay = Overlay::new(model, Purpose::Picture, screen, window, cx);
        overlay.freeze(frozen, &[], None, window, cx);
        overlay
    });
    cx.run_until_parked();
    window
}

/// Two overlays, as on a computer with two screens.
fn screenshot(cx: &mut TestAppContext) -> [WindowHandle<Overlay>; 2] {
    let model = model(cx);
    let overlays = [overlay(&model, cx), overlay(&model, cx)];
    cx.update(|cx| {
        super::begin(cx);
        for window in overlays {
            super::join(Covered { window, native: None }, cx).unwrap();
        }
    });
    overlays
}

/// Counts how often an overlay asks to be closed.
fn closings(window: WindowHandle<Overlay>, cx: &mut TestAppContext) -> Rc<Cell<usize>> {
    let closings = Rc::new(Cell::new(0));
    let (view, count) = (window.root(cx).unwrap(), closings.clone());
    let follow = move |_: Entity<Overlay>, event: &Event, _: &mut gpui::App| {
        count.set(count.get() + usize::from(matches!(event, Event::Closed)));
    };
    cx.update(|cx| cx.subscribe(&view, follow).detach());
    closings
}

fn at(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

fn selection(window: WindowHandle<Overlay>, cx: &mut VisualTestContext) -> Option<Area> {
    window.update(cx, |overlay, _, _| overlay.stage.selection()).unwrap()
}

fn move_to(window: WindowHandle<Overlay>, spot: Point<Pixels>, cx: &mut TestAppContext) {
    VisualTestContext::from_window(*window, cx).simulate_mouse_move(spot, None, Modifiers::none());
}

/// Chooses the middle of the screen.
fn choose(cx: &mut VisualTestContext) {
    cx.simulate_mouse_down(at(200., 100.), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(at(800., 500.), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at(800., 500.), MouseButton::Left, Modifiers::none());
}

#[gpui::test]
fn a_drag_ends_when_its_button_was_let_go_of_somewhere_else(cx: &mut TestAppContext) {
    let window = overlay(&model(cx), cx);
    let cx = &mut VisualTestContext::from_window(*window, cx);
    cx.simulate_mouse_down(at(100., 100.), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(at(299.5, 199.5), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(at(600., 600.), None, Modifiers::none());
    assert_eq!(selection(window, cx), Some(Area::new(200, 200, 400, 200)));
}

#[gpui::test]
fn a_file_that_is_pasted_does_not_stop_the_overlay(cx: &mut TestAppContext) {
    let window = overlay(&model(cx), cx);
    let cx = &mut VisualTestContext::from_window(*window, cx);
    choose(cx);
    cx.simulate_keystrokes(Tool::Text.key());
    cx.simulate_click(at(300., 200.), Modifiers::none());
    cx.write_to_clipboard(ClipboardItem::new_string("line\r\n".repeat(10_000)));
    cx.simulate_keystrokes("secondary-v");
    let text = window.update(cx, |overlay, _, _| overlay.stage.typing().unwrap().mark.text.clone()).unwrap();
    assert_eq!(text, ["line"; 20].join("\n"));
}

#[gpui::test]
fn escape_works_after_the_bar_had_the_keyboard(cx: &mut TestAppContext) {
    let window = overlay(&model(cx), cx);
    let closings = closings(window, cx);
    let cx = &mut VisualTestContext::from_window(*window, cx);
    choose(cx);
    cx.simulate_keystrokes("tab escape");
    assert_eq!((selection(window, cx), closings.get()), (None, 0));
    cx.simulate_keystrokes("escape");
    assert_eq!(closings.get(), 1);
}

#[gpui::test]
fn keys_work_after_a_button_was_switched_off(cx: &mut TestAppContext) {
    let window = overlay(&model(cx), cx);
    let cx = &mut VisualTestContext::from_window(*window, cx);
    choose(cx);
    cx.simulate_keystrokes(Tool::Arrow.key());
    cx.simulate_mouse_down(at(300., 200.), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(at(500., 300.), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at(500., 300.), MouseButton::Left, Modifiers::none());
    let marks =
        |cx: &mut VisualTestContext| window.update(cx, |overlay, _, _| overlay.stage.marks().len()).unwrap();
    assert_eq!(marks(cx), 1);
    // Behind the button for moving and the tools comes the one that takes the arrow back.
    (0..Tool::ALL.len() + 2).for_each(|_| cx.simulate_keystrokes("tab"));
    cx.simulate_keystrokes("enter");
    assert_eq!(marks(cx), 0);
    cx.simulate_keystrokes("secondary-y");
    assert_eq!(marks(cx), 1);
}

#[gpui::test]
fn escape_stops_reading_after_the_bar_had_the_keyboard(cx: &mut TestAppContext) {
    let window = overlay(&model(cx), cx);
    let cx = &mut VisualTestContext::from_window(*window, cx);
    choose(cx);
    cx.simulate_keystrokes("tab");
    window.update(cx, |overlay, _, cx| overlay.demo_read(cx)).unwrap();
    cx.simulate_keystrokes("escape");
    assert!(window.update(cx, |overlay, _, _| overlay.reading.is_none()).unwrap());
    assert!(selection(window, cx).is_some());
}

#[gpui::test]
fn the_keyboard_follows_the_pointer_to_another_screen(cx: &mut TestAppContext) {
    let screens = screenshot(cx);
    // What the key for the colour would copy on each of them.
    let colors = |cx: &mut TestAppContext| {
        screens.map(|window| window.update(cx, |overlay, _, _| overlay.pointed_color()).unwrap())
    };
    move_to(screens[0], at(100., 100.), cx);
    assert_eq!(colors(cx), [Some("#000000".into()), None]);
    assert_eq!(cx.update(|cx| cx.active_window()), Some(screens[0].into()));
    move_to(screens[1], at(900., 100.), cx);
    assert_eq!(colors(cx), [None, Some("#FFFFFF".into())]);
    assert_eq!(cx.update(|cx| cx.active_window()), Some(screens[1].into()));
}

#[gpui::test]
fn the_keyboard_stays_where_something_is_chosen(cx: &mut TestAppContext) {
    let [first, second] = screenshot(cx);
    move_to(first, at(100., 100.), cx);
    choose(&mut VisualTestContext::from_window(*first, cx));
    move_to(second, at(900., 100.), cx);
    assert_eq!(cx.update(|cx| cx.active_window()), Some(first.into()));
    assert!(first.update(cx, |overlay, _, _| overlay.stage.selection().is_some()).unwrap());
}

/// Another program takes the keyboard.
fn leave(window: WindowHandle<Overlay>, cx: &mut TestAppContext) {
    VisualTestContext::from_window(*window, cx).deactivate_window();
}

#[gpui::test]
fn a_screenshot_ends_when_another_program_gets_the_keyboard(cx: &mut TestAppContext) {
    let [window, _] = screenshot(cx);
    move_to(window, at(100., 100.), cx);
    leave(window, cx);
    assert!(!cx.update(|cx| super::is_open(cx)));
}

#[gpui::test]
fn a_selection_stays_and_gets_the_keyboard_back(cx: &mut TestAppContext) {
    let [window, other] = screenshot(cx);
    move_to(window, at(100., 100.), cx);
    choose(&mut VisualTestContext::from_window(*window, cx));
    for spot in [at(300., 300.), at(20., 20.)] {
        leave(window, cx);
        assert_eq!(cx.update(|cx| cx.active_window()), None);
        move_to(window, spot, cx);
        assert_eq!(cx.update(|cx| cx.active_window()), Some(window.into()));
    }
    // Also when the pointer is on the other screen.
    leave(window, cx);
    move_to(other, at(100., 100.), cx);
    assert_eq!(cx.update(|cx| cx.active_window()), Some(window.into()));
    assert!(window.update(cx, |overlay, _, _| overlay.stage.selection().is_some()).unwrap());
}

#[gpui::test]
fn a_drawing_without_a_selection_stays(cx: &mut TestAppContext) {
    let [window, _] = screenshot(cx);
    move_to(window, at(100., 100.), cx);
    let on_window = &mut VisualTestContext::from_window(*window, cx);
    choose(on_window);
    on_window.simulate_keystrokes(Tool::Arrow.key());
    on_window.simulate_mouse_down(at(300., 200.), MouseButton::Left, Modifiers::none());
    on_window.simulate_mouse_move(at(500., 300.), MouseButton::Left, Modifiers::none());
    on_window.simulate_mouse_up(at(500., 300.), MouseButton::Left, Modifiers::none());
    on_window.simulate_keystrokes("escape escape");
    assert_eq!(selection(window, on_window), None);
    leave(window, cx);
    assert!(cx.update(|cx| super::is_open(cx)));
}

#[gpui::test]
fn the_keyboard_is_not_lost_right_after_the_start(cx: &mut TestAppContext) {
    let [window, _] = screenshot(cx);
    move_to(window, at(100., 100.), cx);
    cx.update(|cx| cx.global_mut::<Session>().settles = Some(Instant::now() + Duration::from_secs(600)));
    leave(window, cx);
    assert!(cx.update(|cx| super::is_open(cx)));
    assert_eq!(cx.update(|cx| cx.active_window()), Some(window.into()));
}

#[gpui::test]
fn alt_f4_ends_the_screenshot_on_all_screens(cx: &mut TestAppContext) {
    let [window, _] = screenshot(cx);
    assert!(cx.update(|cx| super::is_open(cx)));
    VisualTestContext::from_window(*window, cx).simulate_close();
    cx.run_until_parked();
    assert!(!cx.update(|cx| super::is_open(cx)));
    assert!(cx.windows().is_empty());
}

#[gpui::test]
fn a_screenshot_ends_when_one_of_its_windows_is_gone(cx: &mut TestAppContext) {
    let [window, _] = screenshot(cx);
    window.update(cx, |_, window, _| window.remove_window()).unwrap();
    cx.run_until_parked();
    assert!(!cx.update(|cx| super::is_open(cx)));
    assert!(cx.windows().is_empty());
}

#[gpui::test]
async fn an_overlay_goes_again_when_the_screenshot_is_over_already(cx: &mut TestAppContext) {
    let model = model(cx);
    let screen = Screen { id: 1, frame: Frame { x: 0, y: 0, width: 400, height: 300 }, scale: 1. };
    let opened = super::open_window(&model, Purpose::Picture, screen, &mut cx.to_async()).await;
    assert!(opened.is_err());
    assert!(cx.windows().is_empty());
}
