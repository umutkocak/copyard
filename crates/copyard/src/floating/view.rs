//! One card on the screen: what it shows, and everything the pointer can do with it.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use copyard_core::t;
use copyard_platform::{
    screen,
    window::{CARDS_HAVE_SHADOWS, Native},
};
use gpui::{
    AnyElement, App, AppContext, AsyncApp, ClickEvent, Context, DispatchPhase, Div, Entity, FontWeight,
    HighlightStyle, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ObjectFit, ParentElement, Render, RenderImage, ScrollEvent, SharedString, Stateful,
    StatefulInteractiveElement, Styled, StyledImage, StyledText, Task, WeakEntity, Window, canvas, div, img,
    prelude::FluentBuilder, px,
};

use super::{
    Source,
    content::{self, Content, LINE, PADDING, TEXT, Text},
    forget,
    place::Place,
    seam::{self, Seam},
};
use crate::{
    model::Model,
    theme::{ActiveTheme, Theme},
    ui::{Icon, MONO, forget_pointer, row},
};

/// The least of a card that can still be seen.
const FAINTEST: f32 = 0.2;
const LINES_PER_NOTCH: f32 = 3.;

/// How long a message stands in the bar.
const MESSAGE: Duration = Duration::from_millis(1_100);
/// A smaller picture is made when the size has not changed for this long.
const REST: Duration = Duration::from_millis(140);
/// From this size on the graphics card scales well enough.
const SCALED_BELOW: f32 = 0.75;

const BUTTON: f32 = 24.;
/// Narrower cards have less in their bar, in points.
const ROOM_FOR_ZOOM: f32 = 132.;
const ROOM_FOR_COPY: f32 = 74.;
const ROOM_FOR_CLOSE: f32 = 34.;

pub struct Card {
    model: Entity<Model>,
    source: Source,
    content: Content,
    place: Place,
    native: Option<Native>,
    /// Where the pointer and the card were when the button went down.
    drag: Option<((i32, i32), Place)>,
    opacity: f32,
    is_hovered: bool,
    seam: Seam,
    /// How far a long text is scrolled, in points without zoom.
    scrolled: f32,
    message: Option<(SharedString, Task<()>)>,
    scaling: Option<Task<()>>,
}

impl Card {
    pub fn new(content: Content, source: Source, place: Place, model: Entity<Model>) -> Card {
        Card {
            model,
            source,
            content,
            place,
            native: None,
            drag: None,
            opacity: 1.,
            is_hovered: false,
            seam: Seam::new(Instant::now()),
            scrolled: 0.,
            message: None,
            scaling: None,
        }
    }

    /// The window is on the screen.
    pub fn native(&self) -> Option<Native> {
        self.native
    }

    pub fn shown(&mut self, native: Option<Native>, cx: &mut Context<Self>) {
        self.native = native;
        self.seam = Seam::new(Instant::now());
        self.scale_picture(cx);
        cx.notify();
    }

    pub fn put_away(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Content::Picture(picture) = &mut self.content {
            for image in picture.small.take().into_iter().chain([picture.image.clone()]) {
                cx.drop_image(image, Some(window));
            }
        }
        if let Some(handle) = window.window_handle().downcast::<Card>() {
            cx.defer(move |cx| forget(&handle, cx));
        }
        window.remove_window();
    }

    fn set_place(&mut self, place: Place, cx: &mut Context<Self>) {
        if place == self.place {
            return;
        }
        let is_scaled = place.zoom != self.place.zoom;
        self.place = place;
        if let Some(native) = self.native {
            // The window answers with messages of its own, which must not arrive while the
            // interface is in the middle of an update.
            cx.spawn(async move |_, _| native.place(place.frame())).detach();
        }
        if is_scaled {
            self.scroll_to(self.scrolled);
            self.scale_picture(cx);
        }
        cx.notify();
    }

    // The pointer

    fn pressed(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.click_count == 2 {
            return self.put_away(window, cx);
        }
        self.drag = screen::pointer().map(|pointer| (pointer, self.place));
    }

    fn pulled(&mut self, cx: &mut Context<Self>) {
        let (Some((from, place)), Some(to)) = (self.drag, screen::pointer()) else { return };
        self.set_place(place.moved((to.0 - from.0) as f32, (to.1 - from.1) as f32), cx);
    }

    pub(super) fn hovered(&mut self, is_hovered: bool, cx: &mut Context<Self>) {
        self.is_hovered = is_hovered;
        self.seam.set_lit(is_hovered, Instant::now());
        cx.notify();
    }

    fn turned(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let delta = event.delta.pixel_delta(px(LINE));
        // With Shift, the system turns up and down into left and right.
        let lines = f32::from(if delta.y == px(0.) { delta.x } else { delta.y }) / LINE;
        let notches = (lines / LINES_PER_NOTCH).clamp(-3., 3.);
        if notches == 0. {
            return;
        }
        if event.modifiers.shift {
            self.set_opacity(self.opacity + notches * 0.1, cx);
        } else if self.hidden_text() > 0. && !event.modifiers.secondary(cx) {
            self.scroll_to(self.scrolled - lines * LINE);
            cx.notify();
        } else {
            let around = screen::pointer().unwrap_or((self.place.x as i32, self.place.y as i32));
            self.set_place(self.place.zoomed(notches, around), cx);
        }
    }

    fn real_size(&mut self, cx: &mut Context<Self>) {
        let around = screen::pointer().unwrap_or((self.place.x as i32, self.place.y as i32));
        self.set_place(self.place.with_zoom(1., around), cx);
        self.set_opacity(1., cx);
    }

    fn set_opacity(&mut self, opacity: f32, cx: &mut Context<Self>) {
        let opacity = ((opacity * 20.).round() / 20.).clamp(FAINTEST, 1.);
        if opacity == self.opacity {
            return;
        }
        self.opacity = opacity;
        if let Some(native) = self.native {
            cx.spawn(async move |_, _| native.set_opacity(opacity)).detach();
        }
        self.say(t!("{percent}% visible", percent = format!("{:.0}", opacity * 100.)), cx);
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        let request = self.source.copy();
        self.model.update(cx, |_, cx| cx.emit(request));
        self.say(t!("Copied"), cx);
    }

    /// Shows a few words in the bar for a moment.
    fn say(&mut self, words: impl Into<SharedString>, cx: &mut Context<Self>) {
        let ends = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(MESSAGE).await;
            let _ = this.update(cx, |this, cx| {
                this.message = None;
                cx.notify();
            });
        });
        self.message = Some((words.into(), ends));
        cx.notify();
    }

    // Long texts and small pictures

    /// How much of a text does not fit on the card, in points without zoom.
    fn hidden_text(&self) -> f32 {
        match &self.content {
            Content::Text(text) => text.hidden,
            _ => 0.,
        }
    }

    fn scroll_to(&mut self, place: f32) {
        self.scrolled = place.clamp(0., self.hidden_text());
    }

    /// Makes the picture that is shown when the card is much smaller than the picture.
    fn scale_picture(&mut self, cx: &mut Context<Self>) {
        let Content::Picture(picture) = &self.content else { return };
        self.scaling = None;
        if self.place.zoom >= SCALED_BELOW {
            return;
        }
        let (image, frame) = (picture.image.clone(), self.place.frame());
        self.scaling = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(REST).await;
            let (width, height) = (frame.width as u32, frame.height as u32);
            let small = cx.background_spawn(async move { content::scaled(&image, width, height) }).await;
            let _ = this.update(cx, |this, cx| this.use_small(small, cx));
        }));
    }

    fn use_small(&mut self, small: Option<Arc<RenderImage>>, cx: &mut Context<Self>) {
        let Content::Picture(picture) = &mut self.content else { return };
        if let Some(old) = std::mem::replace(&mut picture.small, small) {
            cx.drop_image(old, None);
        }
        cx.notify();
    }

    // Drawing

    fn text(&self, text: &Text, theme: &Theme) -> Div {
        let zoom = self.place.zoom;
        let colors = text.code.iter().map(|(range, token)| {
            let color = Some(token.color(theme));
            (range.clone(), HighlightStyle { color, ..Default::default() })
        });
        div().size_full().overflow_hidden().bg(theme.popover).child(
            div()
                .absolute()
                .left(px(PADDING * zoom))
                .top(px((PADDING - self.scrolled) * zoom))
                .font_family(text.font())
                .text_size(px(TEXT * zoom))
                .line_height(px(LINE * zoom))
                // Its lines are broken already.
                .whitespace_nowrap()
                .text_color(theme.ink)
                .child(StyledText::new(text.text.clone()).with_highlights(colors)),
        )
    }

    fn body(&self, theme: &Theme) -> AnyElement {
        let zoom = self.place.zoom;
        match &self.content {
            Content::Picture(picture) => {
                let image = picture.in_width(self.place.frame().width as u32);
                img(image).size_full().object_fit(ObjectFit::Fill).into_any_element()
            }
            Content::Color { color, ink, name } => row()
                .size_full()
                .items_end()
                .p(px(PADDING * zoom))
                // A colour that lets light through needs something behind it.
                .bg(theme.popover.blend(*color))
                .text_color(*ink)
                .font_family(MONO)
                .text_size(px(TEXT * zoom))
                .child(name.clone())
                .into_any_element(),
            Content::Text(text) => self.text(text, theme).into_any_element(),
        }
    }

    /// What can be done with the card, in its corner while the pointer is on it.
    fn bar(&self, width: f32, theme: &Theme, cx: &mut Context<Self>) -> Option<Div> {
        if width < ROOM_FOR_CLOSE || !self.is_hovered || self.drag.is_some() {
            return None;
        }
        let words = match &self.message {
            Some((words, _)) => words.clone(),
            None => t!("{percent}%", percent = self.place.percent()).into(),
        };
        let zoom = (width >= ROOM_FOR_ZOOM).then(|| {
            self.button("zoom", t!("Show it in its real size"), theme, cx, |this, _, cx| this.real_size(cx))
                .px(px(8.))
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .child(words)
        });
        let copy = (width >= ROOM_FOR_COPY).then(|| {
            self.button("copy", t!("Copy"), theme, cx, |this, _, cx| this.copy(cx))
                .w(px(BUTTON))
                .child(Icon::Copy.size(px(14.)))
        });
        let close = self
            .button("close", t!("Put away"), theme, cx, |this, window, cx| this.put_away(window, cx))
            .w(px(BUTTON))
            .child(Icon::Dismiss.size(px(14.)));
        let bar = row()
            .debug_selector(|| "tools".to_owned())
            .absolute()
            .top(px(8.))
            .right(px(8.))
            .h(px(BUTTON + 4.))
            .px(px(2.))
            .rounded_full()
            .bg(theme.popover)
            .border_1()
            .border_color(theme.line)
            .shadow_md()
            // Pressing a button does not pull the card.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        Some(bar.children(zoom).children(copy).child(close))
    }

    fn button(
        &self,
        id: &'static str,
        label: &'static str,
        theme: &Theme,
        cx: &mut Context<Self>,
        press: impl Fn(&mut Card, &mut Window, &mut Context<Card>) + 'static,
    ) -> Stateful<Div> {
        let (field, ink) = (theme.field, theme.ink);
        row()
            .id(id)
            .role(gpui::Role::Button)
            .aria_label(label)
            .flex_none()
            .justify_center()
            .h(px(BUTTON))
            .rounded_full()
            .cursor_pointer()
            .text_color(theme.ink2)
            .hover(move |style| style.bg(field).text_color(ink))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| press(this, window, cx)))
    }

    /// Follows the pointer wherever it goes while the card is pulled.
    fn pull(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let card = cx.entity();
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let pulled = card.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx: &mut App| {
                    if phase == DispatchPhase::Bubble && event.pressed_button == Some(MouseButton::Left) {
                        pulled.update(cx, |card, cx| card.pulled(cx));
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx: &mut App| {
                    if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
                        card.update(cx, |card, cx| {
                            if card.drag.take().is_some() {
                                cx.notify();
                            }
                        });
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }
}

impl Render for Card {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let (now, calm) = (Instant::now(), cx.reduce_motion());
        if !calm && self.seam.moves(now) {
            window.request_animation_frame();
        }
        let width = self.place.frame().width as f32 / window.scale_factor();
        div()
            .id("card")
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(theme.popover)
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| this.hovered(*hovered, cx)))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::pressed))
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| this.turned(event, cx)))
            .child(self.body(&theme))
            .when(!CARDS_HAVE_SHADOWS, |card| {
                // Otherwise nobody could tell where a white one ends on a white page.
                card.child(div().absolute().inset_0().border_1().border_color(theme.line_strong))
            })
            .child(seam::seam(self.seam.pose(now, calm), theme.pin).absolute().inset_0())
            .child(self.pull(cx))
            .child(forget_pointer())
            .children(self.bar(width, &theme, cx))
    }
}
