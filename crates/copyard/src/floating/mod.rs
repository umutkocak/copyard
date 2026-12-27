//! Clips that stay on the screen, above all other windows, until the user puts them away: a
//! picture to draw from, a number to type off, a piece of code to compare with.
//!
//! Every card is a small window of its own. It never takes the keyboard, so the user goes on
//! typing where they were. Everything works with the pointer: drag it, turn the wheel for
//! its size, hold Shift for how much shines through, click twice to put it away.

mod content;
mod place;
mod seam;
mod view;

#[cfg(feature = "snapshots")]
pub mod demo;

use std::{sync::Arc, time::Duration};

use copyard_core::{ClipId, Format, Kind, t};
use copyard_platform::{
    memory,
    window::{Frame, Native, pointer_screen},
};
use gpui::{
    App, AppContext, AsyncApp, AsyncWindowContext, Bounds, Entity, Global, RenderImage, Task,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, px, size,
};

use crate::{
    model::{Change, Model, pictures},
    request::{Form, Request},
};
use content::{Content, Picture};
use place::Place;
use view::Card;

/// All cards on the screen, the newest last.
#[derive(Default)]
pub struct Floating {
    cards: Vec<WindowHandle<Card>>,
    trim: Option<Task<()>>,
}

impl Global for Floating {}

/// Where the content of a card can be copied from again.
#[derive(Clone)]
pub enum Source {
    Clip(ClipId),
    /// A PNG file.
    Picture(Arc<[u8]>),
}

impl Source {
    fn copy(&self) -> Request {
        match self {
            Source::Clip(clip) => Request::Copy(vec![*clip], Form::Original),
            Source::Picture(png) => Request::CopyPicture(png.clone()),
        }
    }
}

/// Whether a clip can stay on the screen. A password should not.
pub fn suits(kind: Kind, sensitive: bool) -> bool {
    kind != Kind::Files && !sensitive
}

pub fn count(cx: &App) -> usize {
    cx.try_global::<Floating>().map_or(0, |floating| floating.cards.len())
}

pub fn windows(cx: &App) -> Vec<Native> {
    let cards = cx.try_global::<Floating>().map(|floating| floating.cards.as_slice());
    cards.unwrap_or_default().iter().filter_map(|card| card.read(cx).ok()?.native()).collect()
}

/// Shows a clip in the middle of the screen the pointer is on.
pub fn keep_clip(clip: ClipId, model: &Entity<Model>, cx: &mut App) {
    let Some(detail) = model.read(cx).detail(clip) else { return };
    if !suits(detail.row.kind, detail.row.sensitive) {
        return;
    }
    let model = model.clone();
    let content = Content::of_text(&detail);
    let picture = content.is_none().then(|| {
        let payloads = model.read(cx).payloads(clip).unwrap_or_default();
        let png = payloads.into_iter().find(|payload| payload.format == Format::Png);
        cx.background_spawn(async move { pictures::decode(&png?.data, None).ready() })
    });
    cx.spawn(async move |cx: &mut AsyncApp| {
        let content = match picture {
            Some(picture) => picture.await.map(|image| Content::Picture(Picture::new(image))),
            None => content,
        };
        let Some(mut content) = content else {
            let text = t!("This clip cannot be kept on the screen");
            return model.update(cx, |_, cx| cx.emit(Change::Problem(text.into())));
        };
        let place = cx.update(|cx| {
            let screen = pointer_screen()?;
            let (width, height) = content.size(cx);
            let scale = if matches!(content, Content::Picture(_)) { 1. } else { screen.scale };
            Some(Place::in_front((width * scale).round(), (height * scale).round(), &screen, count(cx)))
        });
        let Some(place) = place else { return };
        show(content, Source::Clip(clip), place, &model, cx).await;
    })
    .detach();
}

/// Leaves a picture where it was taken from the screen.
pub async fn keep_picture(
    image: Arc<RenderImage>,
    png: Arc<[u8]>,
    frame: Frame,
    model: &Entity<Model>,
    cx: &mut AsyncApp,
) {
    let content = Content::Picture(Picture::new(image));
    show(content, Source::Picture(png), Place::over(frame), model, cx).await;
}

async fn show(content: Content, source: Source, place: Place, model: &Entity<Model>, cx: &mut AsyncApp) {
    let card_model = model.clone();
    let opened = cx.update(|cx| {
        cx.open_window(options(), move |window, cx| {
            let card = cx.new(|_| Card::new(content, source, place, card_model));
            // Some programs ask every window to close. It stays until it has answered them.
            let asked = card.downgrade();
            window.on_window_should_close(cx, move |window, cx| {
                let card = asked.clone();
                let put_away = async move |cx: &mut AsyncWindowContext| {
                    let _ = card.update_in(cx, |card, window, cx| card.put_away(window, cx));
                };
                window.spawn(cx, put_away).detach();
                false
            });
            card
        })
    });
    let handle = match opened.await {
        Ok(handle) => handle,
        Err(error) => return log::error!("a card could not be opened: {error}"),
    };
    let native = handle.update(cx, |_, window, _| Native::new(window, window.scale_factor())).ok().flatten();
    let hidden = cx.update(|cx| model.read(cx).settings().panel.hidden_in_captures);
    // Outside of the update above: the window answers these calls right away.
    if let Some(native) = &native {
        native.make_card();
        native.hide_in_captures(hidden);
        let frame = place.frame();
        native.place(frame);
        // On a screen with another scale the window changes its size by itself.
        if native.frame() != frame {
            native.place(frame);
        }
        // The first picture is complete before anyone sees the window.
        native.draw();
        native.show(false);
        native.set_always_on_top(true);
    }
    // It can be put away already.
    if handle.update(cx, |card, _, cx| card.shown(native, cx)).is_err() {
        return;
    }
    cx.update(|cx| {
        let floating = cx.default_global::<Floating>();
        floating.cards.push(handle);
        floating.trim = None;
    });
}

/// Forgets a card that was put away. After the last one, its memory is worth more elsewhere.
fn forget(card: &WindowHandle<Card>, cx: &mut App) {
    cx.default_global::<Floating>().cards.retain(|other| other != card);
    if count(cx) > 0 {
        return;
    }
    let trim = cx.spawn(async move |cx: &mut AsyncApp| {
        cx.background_executor().timer(Duration::from_secs(1)).await;
        cx.background_spawn(async { memory::trim() }).await;
    });
    cx.default_global::<Floating>().trim = Some(trim);
}

/// Puts everything away.
pub fn clear(cx: &mut App) {
    for card in std::mem::take(&mut cx.default_global::<Floating>().cards) {
        let _ = card.update(cx, |card, window, cx| card.put_away(window, cx));
    }
}

fn options() -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            gpui::Point::default(),
            size(px(200.), px(120.)),
        ))),
        titlebar: None,
        focus: false,
        show: false,
        kind: WindowKind::PopUp,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Opaque,
        // It moves, but it is never the active window.
        inactive_frame_interval: None,
        ..Default::default()
    }
}

#[cfg(all(test, feature = "snapshots"))]
mod tests {
    use gpui::{Modifiers, MouseExitEvent, TestAppContext, VisualTestContext, point};

    use super::*;

    async fn keep_a_picture(cx: &mut TestAppContext) -> VisualTestContext {
        let model = cx.update(Model::empty);
        let image =
            crate::shot::demo::screen(1., &cx.update(|cx| cx.svg_renderer())).unwrap().image().clone();
        let frame = Frame { x: 0, y: 0, width: 300, height: 200 };
        keep_picture(image, Arc::default(), frame, &model, &mut cx.to_async()).await;
        assert_eq!(cx.read(count), 1);
        VisualTestContext::from_window(cx.windows()[0], cx)
    }

    #[gpui::test]
    async fn a_card_that_is_told_to_close_is_put_away(cx: &mut TestAppContext) {
        keep_a_picture(cx).await.simulate_close();
        cx.run_until_parked();
        assert_eq!((cx.read(count), cx.windows().len()), (0, 0));
    }

    /// The card is as large as its window, so the last place the window hears of is on the card.
    #[gpui::test]
    async fn the_tools_of_a_card_go_with_the_pointer(cx: &mut TestAppContext) {
        let mut card = keep_a_picture(cx).await;
        let place = point(px(60.), px(60.));
        card.simulate_mouse_move(place, None, Modifiers::none());
        assert!(card.debug_bounds("tools").is_some());
        card.simulate_event(MouseExitEvent { position: place, ..Default::default() });
        assert!(card.debug_bounds("tools").is_none());
    }
}
