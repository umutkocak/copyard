//! The panel in a window of the tests, with clicks that go the same way as real ones.

use std::io::Cursor;

use copyard_core::{
    Capture, Format, GroupColor, Payload, Store,
    settings::{OnClick, PanelView, Settings},
    time,
};
use gpui::{
    App, Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Point, TestAppContext,
    VisualTestContext, point, px,
};

use super::{
    Opening, Panel,
    compact::{At, Entry},
    layout::{FLYOUT, FLYOUT_GAP, MARGIN, MENU},
    spot::Spot,
};
use crate::{
    clip::{LINE_HEIGHT, when},
    model::Change,
    request::Request,
    testing,
};

/// An open panel with three clips. The newest one is in a folder, next to an inner folder.
fn open(view: PanelView, click: OnClick, cx: &mut TestAppContext) -> (Entity<Panel>, &mut VisualTestContext) {
    let mut settings = Settings::default();
    (settings.panel.view, settings.panel.on_click) = (view, click);
    let fill = |store: &mut Store| {
        testing::copy_all(&["one", "two", "three"], store);
        let folder = store.add_group("Folder", GroupColor::Blue, None).unwrap();
        store.add_group("Inner", GroupColor::Blue, Some(folder)).unwrap();
        let newest = store.page(&Default::default(), 0, 1).unwrap().rows[0].id;
        store.set_group(&[newest], Some(folder)).unwrap();
    };
    let model = testing::model(settings, fill, cx);
    cx.add_window_view(|window, cx| {
        let mut panel = Panel::new(model, window, cx);
        panel.open(Opening::default(), window, cx);
        panel
    })
}

/// A window that appears with a hole looks broken, however short that is.
#[gpui::test]
fn pictures_are_there_in_the_first_frame(cx: &mut TestAppContext) {
    let mut png = Cursor::new(Vec::new());
    let picture = image::RgbaImage::from_pixel(64, 48, image::Rgba([200, 80, 40, 255]));
    picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
    let payloads = vec![Payload::new(Format::Png, png.into_inner())];
    let mut clip = None;
    let fill = |store: &mut Store| {
        testing::copy_all(&["one", "two"], store);
        clip = Some(testing::copy(Capture { payloads, ..Capture::text("", time::now()) }, store));
    };
    let model = testing::model(Settings::default(), fill, cx);
    let (panel, cx) = cx.add_window_view(|window, cx| Panel::new(model.clone(), window, cx));
    for view in [PanelView::Hybrid, PanelView::Compact] {
        cx.update(|window, cx| {
            panel.update(cx, |panel, cx| {
                panel.open(Opening { view: Some(view), ..Default::default() }, window, cx);
            });
            window.draw(cx).clear(cx);
            let picture = model.update(cx, |model, cx| model.preview(clip.unwrap(), cx));
            assert!(picture.ready().is_some(), "{view:?}");
            panel.update(cx, |panel, cx| panel.closed(cx));
        });
    }
}

#[gpui::test]
fn the_line_above_the_clips_is_not_said_a_second_time(cx: &mut TestAppContext) {
    let (panel, cx) = open(PanelView::Hybrid, OnClick::Paste, cx);
    let model = panel.read_with(cx, |panel, _| panel.model.clone());
    panel.update(cx, |panel, cx| panel.set_warning(Some("Another app uses it.".into()), cx));
    let mut said = |text: &str| {
        model.update(cx, |_, cx| cx.emit(Change::Problem(text.into())));
        panel.read_with(cx, |panel, _| panel.notice.as_ref().map(|notice| notice.text.to_string()))
    };
    assert_eq!(said("Another app uses it."), None);
    assert_eq!(said("The disk is full."), Some("The disk is full.".into()));
}

/// A list that is empty between two words and full again after them only flickers.
#[gpui::test]
fn the_list_stays_while_a_sentence_is_typed(cx: &mut TestAppContext) {
    let calendar = when::calendar(time::now());
    let yesterday = (calendar.start_of)(calendar.today) - 60 * 60 * 1000;
    let fill = |store: &mut Store| {
        testing::copy(Capture::text("https://example.com/old", yesterday), store);
        testing::copy(Capture::text("https://example.com/new", time::now()), store);
        testing::copy_all(&["one"], store);
    };
    let model = testing::model(Settings::default(), fill, cx);
    let (panel, cx) = cx.add_window_view(|window, cx| {
        let mut panel = Panel::new(model, window, cx);
        panel.open(Opening::default(), window, cx);
        panel
    });
    for sentence in ["links from yesterday", "dünkü linkler"] {
        for (end, letter) in sentence.char_indices() {
            let typed = &sentence[..end + letter.len_utf8()];
            panel.update_in(cx, |panel, window, cx| panel.demo_search(typed, window, cx));
            assert!(panel.read_with(cx, |panel, _| !panel.feed.is_empty()), "{typed}");
        }
        assert_eq!(panel.read_with(cx, |panel, _| panel.feed.total()), 1, "{sentence}");
    }
}

fn click(position: Point<Pixels>, button: MouseButton, click_count: usize, cx: &mut VisualTestContext) {
    let modifiers = Modifiers::default();
    cx.simulate_event(MouseDownEvent { position, modifiers, button, click_count, first_mouse: false });
    cx.simulate_event(MouseUpEvent { position, modifiers, button, click_count });
}

/// Clicks twice in the same place and returns how often that pasted.
fn pastes_of_a_double_click(at: Point<Pixels>, panel: &Entity<Panel>, cx: &mut VisualTestContext) -> usize {
    let mut requests = cx.events::<Request, _>(panel);
    [1, 2].into_iter().for_each(|count| click(at, MouseButton::Left, count, cx));
    std::iter::from_fn(|| requests.try_recv().ok())
        .filter(|request| matches!(request, Request::Paste(..)))
        .count()
}

/// Opens what belongs to an entry of the compact menu, and goes there.
fn go_into(entry: Entry, panel: &Entity<Panel>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        panel.update(cx, |panel, cx| {
            panel.menu.at = At::Entry(entry);
            panel.go_in(window, cx);
        });
    });
}

/// The middle of the row beside the compact menu that the keyboard is on.
fn row_beside(panel: &Entity<Panel>, cx: &mut VisualTestContext) -> Point<Pixels> {
    cx.run_until_parked();
    panel.read_with(cx, |panel, cx| {
        let flyout = panel.menu.flyout.as_ref().unwrap();
        let row = panel.flyout_top(flyout, cx) + Panel::flyout_row(flyout);
        let left = MARGIN + MENU.0 + FLYOUT_GAP;
        point(px(left + FLYOUT / 2.), px(MARGIN + row + LINE_HEIGHT / 2.))
    })
}

fn folder(panel: &Entity<Panel>, cx: &mut VisualTestContext) -> Entry {
    let first = |panel: &Panel, cx: &App| panel.model.read(cx).groups()[0].id;
    Entry::Place(Spot::Folder(panel.read_with(cx, first)))
}

#[gpui::test]
fn a_double_click_on_a_card_pastes_once(cx: &mut TestAppContext) {
    for click in [OnClick::Paste, OnClick::Select] {
        let (panel, cx) = open(PanelView::Hybrid, click, cx);
        let card = panel.read_with(cx, |panel, _| panel.feed.list().bounds_for_item(1)).unwrap();
        assert_eq!(pastes_of_a_double_click(card.center(), &panel, cx), 1, "{click:?}");
    }
}

/// The menu is gone with the first click, and the second one lands on the clip behind it.
#[gpui::test]
fn a_double_click_in_a_menu_leaves_the_clip_behind_it_alone(cx: &mut TestAppContext) {
    for on_click in [OnClick::Paste, OnClick::Select] {
        let (panel, cx) = open(PanelView::Hybrid, on_click, cx);
        let cards = panel.read_with(cx, |panel, _| {
            [0, 1, 2].map(|index| panel.feed.list().bounds_for_item(index).unwrap())
        });
        click(cards[0].center(), MouseButton::Right, 1, cx);
        let line = cx.debug_bounds("menu: Copy").unwrap().center();
        assert!(cards.iter().any(|card| card.contains(&line)));
        assert_eq!(pastes_of_a_double_click(line, &panel, cx), 0, "{on_click:?}");
        assert!(cx.debug_bounds("menu: Copy").is_none());
    }
}

/// A menu can open so that one of its lines lies under the pointer.
#[gpui::test]
fn the_second_half_of_a_double_click_chooses_nothing_in_a_menu(cx: &mut TestAppContext) {
    let (panel, cx) = open(PanelView::Hybrid, OnClick::Paste, cx);
    let card = panel.read_with(cx, |panel, _| panel.feed.list().bounds_for_item(0)).unwrap();
    click(card.center(), MouseButton::Right, 1, cx);
    let line = cx.debug_bounds("menu: Delete").unwrap().center();
    click(line, MouseButton::Left, 2, cx);
    assert!(cx.debug_bounds("menu: Delete").is_some());
}

#[gpui::test]
fn a_double_click_on_a_line_pastes_once(cx: &mut TestAppContext) {
    let (panel, cx) = open(PanelView::Compact, OnClick::Paste, cx);
    let line = panel.read_with(cx, |panel, cx| panel.line_bounds(1, cx)).unwrap();
    assert_eq!(pastes_of_a_double_click(line.center(), &panel, cx), 1);
}

#[gpui::test]
fn a_double_click_beside_the_menu_pastes_once(cx: &mut TestAppContext) {
    let (panel, cx) = open(PanelView::Compact, OnClick::Paste, cx);
    for entry in [folder(&panel, cx), Entry::PasteAs] {
        go_into(entry, &panel, cx);
        let row = row_beside(&panel, cx);
        assert_eq!(pastes_of_a_double_click(row, &panel, cx), 1, "{entry:?}");
    }
}

/// The second click lands on what the first one brought there: the way back, or a clip.
#[gpui::test]
fn a_double_click_on_a_folder_only_opens_it(cx: &mut TestAppContext) {
    let (panel, cx) = open(PanelView::Compact, OnClick::Paste, cx);
    go_into(folder(&panel, cx), &panel, cx);
    panel.update(cx, |panel, cx| panel.step_flyout(-1, cx));
    let row = row_beside(&panel, cx);
    assert_eq!(pastes_of_a_double_click(row, &panel, cx), 0);
    assert!(panel.read_with(cx, |panel, _| panel.menu.flyout.as_ref().unwrap().under.is_some()));
}
