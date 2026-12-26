//! Cards on an invented screen, for the pictures of the interface. There the system does not
//! draw their shadow and their round corners, so they are drawn here.

use copyard_core::{ClipDetail, ClipId, Format};
use copyard_platform::window::Frame;
use gpui::{
    AppContext, Context, Entity, IntoElement, ParentElement, Render, RenderImage, Styled, Window, div, img,
    px,
};
use std::sync::Arc;

use super::{
    Source,
    content::{Content, Picture},
    place::Place,
    view::Card,
};
use crate::{
    model::{Model, pictures},
    shot::demo::screen,
};

/// The corner that Windows 11 gives to small windows.
const CORNER: f32 = 4.;

pub struct Desk {
    model: Entity<Model>,
    wall: Option<Arc<RenderImage>>,
    cards: Vec<(Place, Entity<Card>)>,
}

impl Desk {
    pub fn new(model: Entity<Model>, window: &mut Window, cx: &mut Context<Self>) -> Desk {
        let wall = screen(window.scale_factor(), &cx.svg_renderer());
        Desk { model, wall: wall.map(|wall| wall.image().clone()), cards: Vec::new() }
    }

    /// Lays the first clip with this in its text, or the first picture, at a place in points.
    pub fn add(
        &mut self,
        text: Option<&str>,
        at: (f32, f32),
        zoom: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let model = self.model.read(cx);
        let clips = (1..100).filter_map(|id| model.detail(ClipId(id)));
        let is_wanted = |clip: &ClipDetail| match text {
            Some(text) => clip.text.contains(text),
            None => clip.row.image.is_some(),
        };
        let Some(clip) = clips.into_iter().find(is_wanted) else { return };
        let id = clip.row.id;
        let picture = || {
            let payloads = model.payloads(id).ok()?;
            let png = payloads.into_iter().find(|payload| payload.format == Format::Png)?;
            Some(Content::Picture(Picture::new(pictures::decode(&png.data, None).ready()?)))
        };
        let Some(mut content) = Content::of_text(&clip).or_else(picture) else { return };
        let (width, height) = content.size(cx);
        let scale = window.scale_factor();
        let real = if matches!(content, Content::Picture(_)) { 1. } else { scale };
        let place = Place {
            x: at.0 * scale,
            y: at.1 * scale,
            width: (width * real).round(),
            height: (height * real).round(),
            zoom,
        };
        let model = self.model.clone();
        let card = cx.new(|cx| {
            let mut card = Card::new(content, Source::Clip(id), place, model);
            card.shown(None, cx);
            card
        });
        self.cards.push((place, card));
        cx.notify();
    }

    /// The pointer comes to the newest card.
    pub fn hover(&mut self, cx: &mut Context<Self>) {
        if let Some((_, card)) = self.cards.last() {
            card.update(cx, |card, cx| card.hovered(true, cx));
        }
    }
}

impl Render for Desk {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let scale = window.scale_factor();
        let points = |pixels: i32| px(pixels as f32 / scale);
        let cards = self.cards.iter().map(|(place, card)| {
            let Frame { x, y, width, height } = place.frame();
            div()
                .absolute()
                .left(points(x))
                .top(points(y))
                .w(points(width))
                .h(points(height))
                .rounded(px(CORNER))
                .overflow_hidden()
                .shadow_lg()
                .child(card.clone())
        });
        let wall = self.wall.clone().map(|wall| img(wall).absolute().size_full());
        div().relative().size_full().children(wall).children(cards)
    }
}
