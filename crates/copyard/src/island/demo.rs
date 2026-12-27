//! Pictures of the island at moments of our choice: single states, and film strips of its
//! movements.

use std::time::{Duration, Instant};

use copyard_core::{
    ClipRow, GroupId, Kind, Query,
    smart::{Reason, Suggestion},
    store::SkipReason,
};
use gpui::{
    AppContext, BoxShadow, Context, Div, Entity, FontWeight, Hsla, IntoElement, ParentElement, Render,
    SharedString, Styled, Subscription, Window, black, div, linear_color_stop, linear_gradient,
    prelude::FluentBuilder, px, rgb, white,
};

use super::{Clock, Island, outline, place::Place};
use crate::{
    model::{
        Model,
        stack::{Entry, Stack},
    },
    theme::ActiveTheme,
    ui::{FONT, column, row},
};

/// The moments of a film strip, in milliseconds.
pub const MOMENTS: [u64; 12] = [0, 30, 60, 90, 120, 160, 200, 260, 340, 420, 520, 700];

/// Islands next to and below each other, each at the top of a small piece of a screen.
pub struct Film {
    model: Entity<Model>,
    cells: Vec<(SharedString, Entity<Island>)>,
    columns: usize,
    cell: (f32, f32),
    screen: Screen,
    /// Where the next islands are.
    place: Place,
    frames: usize,
}

/// What is behind the islands.
#[derive(Clone, Copy)]
enum Screen {
    /// A window that fills the screen, as on Windows.
    Window,
    /// A wallpaper with a menu bar, as on a Mac.
    MenuBar,
    White,
}

pub type Steps = fn(&mut Island, &mut Take, &mut Context<Island>);

/// What a scene works with: clips to copy, and the clock.
pub struct Take {
    start: Instant,
    rows: Vec<ClipRow>,
    groups: Vec<GroupId>,
}

impl Film {
    pub fn new(model: Entity<Model>, _: &mut Window, cx: &mut Context<Self>) -> Film {
        let place = Place::default().with_look(model.read(cx).settings().island.look);
        Film { model, cells: Vec::new(), columns: 3, cell: CELL, screen: Screen::Window, place, frames: 0 }
    }

    /// The size of a window with this many islands.
    pub const fn size(columns: usize, rows: usize) -> (f32, f32) {
        (columns as f32 * CELL.0, rows as f32 * CELL.1)
    }

    /// The same for [`Film::large`].
    pub const fn large_size(rows: usize) -> (f32, f32) {
        (2. * LARGE.0, rows as f32 * LARGE.1)
    }

    /// Two next to each other, with more of the screen around them.
    pub fn large(&mut self) -> &mut Self {
        (self.columns, self.cell) = (2, LARGE);
        self
    }

    /// A white window behind everything, as a browser would be.
    pub fn on_white(&mut self) -> &mut Self {
        self.screen = Screen::White;
        self
    }

    /// On a Mac without a camera housing, or on its second screen.
    pub fn on_a_mac(&mut self) -> &mut Self {
        self.screen = Screen::MenuBar;
        self
    }

    /// On a screen with a camera housing at its top, by default that of a MacBook of 14 inches.
    pub fn with_notch(&mut self, housing: Option<(f32, f32)>) -> &mut Self {
        self.place = Place::notched(housing);
        self.on_a_mac()
    }

    /// As on a display with another scale.
    pub fn at_scale(&mut self, scale: f32, window: &mut Window) -> &mut Self {
        window.set_scale_factor(scale);
        self.columns = 2;
        self
    }

    /// One island after `steps`.
    pub fn still(&mut self, name: &'static str, steps: Steps, cx: &mut Context<Self>) -> &mut Self {
        self.add(name.into(), 0, steps, cx)
    }

    /// The same island at every moment after `steps`.
    pub fn strip(&mut self, steps: Steps, cx: &mut Context<Self>) -> &mut Self {
        for moment in MOMENTS {
            self.add(format!("{moment} ms").into(), moment, steps, cx);
        }
        self
    }

    fn add(&mut self, name: SharedString, moment: u64, steps: Steps, cx: &mut Context<Self>) -> &mut Self {
        let rows = self.model.update(cx, |model, cx| model.page(&Query::default(), 0, 200, cx).rows);
        let groups = self.model.read(cx).groups().iter().map(|group| group.id).collect();
        let mut take = Take { start: Instant::now(), rows, groups };
        let clock = Clock::Stopped(take.start);
        let island = cx.new(|cx| {
            let mut island = Island::new(self.model.clone(), clock, cx);
            // The other cells change the stack too.
            island._changes = Subscription::new(|| {});
            island.motion.hide_at(self.place);
            steps(&mut island, &mut take, cx);
            island.demo_wait(moment);
            island
        });
        self.cells.push((name, island));
        self
    }

    /// Pictures are read in the background, which takes a few frames.
    pub fn is_loading(&self) -> bool {
        self.frames < 9
    }
}

const CELL: (f32, f32) = (488., 124.);
const LARGE: (f32, f32) = (760., 168.);

impl Render for Film {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.frames += 1;
        let (dark, (width, height)) = (cx.theme().dark, self.cell);
        let cell = |(name, island): &(SharedString, Entity<Island>)| -> Div {
            // In the middle of the piece, as its window is in the middle of a screen.
            let place = island.read(cx).motion.place();
            let window = place.window_size().0;
            let left = (width - window) / 2.;
            let screen = match self.screen {
                Screen::Window => behind::window(dark),
                Screen::MenuBar => behind::menu_bar(place.head_room().max(24.), dark),
                Screen::White => div().bg(white()),
            };
            let housing = place.has_housing().then(|| {
                let shape = place.shape(0., place.tucked_width(), 0.);
                let housing = behind::housing().absolute().left(px(left + shape.left)).top_0();
                housing.w(px(shape.width)).h(px(shape.height))
            });
            div()
                .relative()
                .w(px(width))
                .h(px(height))
                .overflow_hidden()
                .child(screen.absolute().inset_0())
                .child(div().absolute().left(px(left)).top_0().w(px(window)).h_full().child(island.clone()))
                // Nothing can be seen through it, so it lies above everything.
                .children(housing)
                .child(
                    div()
                        .absolute()
                        .left(px(8.))
                        .bottom(px(4.))
                        .px(px(5.))
                        .rounded(px(4.))
                        .bg(black().opacity(0.5))
                        .text_size(px(10.))
                        .text_color(white())
                        .child(name.clone()),
                )
        };
        let rows = self.cells.chunks(self.columns).map(|row| div().flex().children(row.iter().map(cell)));
        let rows: Vec<_> = rows.collect();
        column().size_full().font_family(FONT).children(rows)
    }
}

/// Pieces of invented screens.
mod behind {
    use super::*;

    /// A photo-like sky with a soft light in it.
    fn wallpaper(dark: bool) -> Div {
        let (above, below, glow) = match dark {
            true => (0x1C2A5E, 0x7A3B5E, 0xC76A58),
            false => (0x5B8DEF, 0xF3C3B4, 0xFFE2B0),
        };
        let glow: Hsla = rgb(glow).into();
        let light = div().absolute().right(px(90.)).bottom(px(-60.)).size(px(60.)).rounded_full();
        let light = light.shadow(vec![BoxShadow {
            blur_radius: px(90.),
            spread_radius: px(30.),
            ..BoxShadow::new(px(0.), px(0.), glow.opacity(0.75))
        }]);
        div()
            .bg(linear_gradient(195., linear_color_stop(rgb(above), 0.), linear_color_stop(rgb(below), 1.)))
            .child(light)
    }

    /// A menu bar that is as high as the housing in its middle.
    pub fn menu_bar(height: f32, dark: bool) -> Div {
        let (bar, ink) = if dark { (black(), white()) } else { (white(), black()) };
        let ink = ink.opacity(0.86);
        let menus = ["Notes", "File", "Edit", "View"];
        let menus = menus.into_iter().enumerate().map(|(index, name)| {
            div().when(index == 0, |name| name.font_weight(FontWeight::SEMIBOLD)).child(name)
        });
        let battery = row().h(px(11.)).w(px(23.)).p(px(1.5)).rounded(px(3.5)).border_1();
        let battery = battery.border_color(ink.opacity(0.5));
        let battery = battery.child(div().h_full().w(px(13.)).rounded(px(1.5)).bg(ink));
        let bar = row()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(height))
            .px(px(12.))
            .gap(px(14.))
            .bg(bar.opacity(if dark { 0.22 } else { 0.3 }))
            .text_size(px(12.5))
            .text_color(ink)
            .children(menus)
            .child(div().flex_1())
            .child(battery)
            .child("Fri 24 Oct  14:32");
        wallpaper(dark).child(bar)
    }

    /// A window that fills the screen, with its title and the three buttons.
    pub fn window(dark: bool) -> Div {
        let (bar, page, ink) = match dark {
            true => (rgb(0x2B2B2E), rgb(0x1C1C1F), white()),
            false => (rgb(0xE9EDF3), rgb(0xFBFCFD), black()),
        };
        let faint = ink.opacity(0.13);
        let button = |sign: Div| row().w(px(44.)).h_full().justify_center().child(sign);
        let line = |width: f32| div().w(px(width)).h(px(6.)).rounded_full().bg(faint);
        let title = row()
            .h(px(34.))
            .pl(px(12.))
            .gap(px(9.))
            .bg(bar)
            .text_size(px(12.))
            .text_color(ink.opacity(0.82))
            .child(div().size(px(14.)).rounded(px(3.)).bg(rgb(0x3F7DE0)))
            .child("Travel plan")
            .child(div().flex_1())
            .child(button(div().w(px(10.)).h(px(1.)).bg(ink.opacity(0.8))))
            .child(button(div().size(px(10.)).rounded(px(1.5)).border_1().border_color(ink.opacity(0.8))))
            .child(button(div().text_size(px(15.)).child("\u{d7}")));
        let lines = [210., 330., 290., 360., 180., 300.].map(line);
        div().bg(page).child(title).child(column().px(px(40.)).pt(px(20.)).gap(px(12.)).children(lines))
    }

    /// A camera housing as it is on a MacBook, with the camera in it.
    pub fn housing() -> Div {
        let lens = div().size(px(7.)).rounded_full().bg(rgb(0x0B1020)).border_1().border_color(rgb(0x14192A));
        let shape = outline(6., 9., black()).absolute().inset_0();
        row().justify_center().child(shape).child(lens)
    }
}

impl Take {
    pub fn row(&self, kind: Kind) -> ClipRow {
        let found = self.rows.iter().find(|row| row.kind == kind && !row.sensitive && row.group.is_none());
        let found = found.or_else(|| self.rows.iter().find(|row| row.kind == kind && !row.sensitive));
        found.or(self.rows.first()).cloned().expect("the demo has clips")
    }

    pub fn group(&self, index: usize) -> Option<GroupId> {
        self.groups.get(index).copied()
    }

    pub fn secret(&self) -> ClipRow {
        self.rows.iter().find(|row| row.sensitive).cloned().unwrap_or_else(|| self.row(Kind::Text))
    }

    pub fn text(&self, text: &str) -> ClipRow {
        let lines = text.lines().count() as u32;
        ClipRow { preview: text.into(), lines, title: None, ..self.row(Kind::Text) }
    }
}

impl Island {
    /// Lets time pass.
    pub fn demo_wait(&mut self, milliseconds: u64) {
        self.clock = Clock::Stopped(self.clock.now() + Duration::from_millis(milliseconds));
    }

    pub fn demo_copy(&mut self, row: &ClipRow, new: bool, cx: &mut Context<Self>) {
        self.on_copied(row, new, cx);
    }

    /// A clip that would fit into the first folder.
    pub fn demo_question(&mut self, take: &Take, cx: &mut Context<Self>) {
        let row = take.row(Kind::Link);
        let Some(group) = take.group(0) else { return };
        let suggestion = Suggestion { group, confidence: 0.9, reason: Reason::Site("github.com".into()) };
        self.model.update(cx, |model, _| model.demo_suggest(row.id, suggestion));
        self.on_copied(&row, true, cx);
        // The clips of the other cells have no suggestion.
        self.model.update(cx, |model, cx| model.dismiss_suggestion(row.id, cx));
    }

    pub fn demo_not_kept(&mut self, reason: SkipReason, cx: &mut Context<Self>) {
        self.on_skipped(reason, cx);
    }

    /// The pointer comes and stays. The first folder is suggested, with this reason.
    pub fn demo_open(&mut self, reason: Option<&'static str>, cx: &mut Context<Self>) {
        self.open(cx);
        if let Some(reason) = reason {
            self.choices[0].suggest(reason, &super::Ruler::new(cx));
            while super::face::choices_width(&self.choices) > super::place::MAX_WIDTH {
                self.choices.pop();
            }
            self.stretch();
        }
    }

    pub fn demo_file(&mut self, cx: &mut Context<Self>) {
        // The clips of the other cells stay where they are.
        let Some(choice) = self.choices.first().cloned() else { return };
        let face = super::Face::filed(&choice.name, choice.color, &super::Ruler::new(cx));
        self.confirm(face, Some(choice.color), cx);
    }

    pub fn demo_pin(&mut self, cx: &mut Context<Self>) {
        self.confirm(super::Face::pinned(&super::Ruler::new(cx)), None, cx);
    }

    pub fn demo_leave(&mut self, cx: &mut Context<Self>) {
        self.leave(cx);
    }

    /// A stack with this many clips, of which some were pasted already.
    pub fn demo_stack(&mut self, take: &Take, clips: usize, pasted: usize, cx: &mut Context<Self>) {
        let ids: Vec<_> =
            take.rows.iter().filter(|row| !row.sensitive).take(clips).map(|row| row.id).collect();
        self.model.update(cx, |model, cx| {
            let mut stack = Stack::collecting();
            ids.into_iter().for_each(|id| stack.take(Some(id)));
            model.set_stack(Some(stack), cx);
            for _ in 0..pasted {
                model.next_in_stack(cx);
            }
        });
        self.on_stack(cx);
        self.model.update(cx, |model, cx| model.set_stack(None, cx));
    }

    /// The parts of a clip on a stack, which `change` brought to where it is.
    pub fn demo_parts(
        &mut self,
        take: &Take,
        parts: &[&'static str],
        change: impl FnOnce(&mut Stack),
        opens: bool,
        cx: &mut Context<Self>,
    ) {
        let clip = take.row(Kind::Text).id;
        let mut stack = Stack::of(parts.iter().map(|part| Entry::Part(clip, (*part).into())).collect());
        change(&mut stack);
        self.model.update(cx, |model, cx| model.set_stack(Some(stack), cx));
        self.on_stack(cx);
        if opens {
            self.open(cx);
        }
        // The other cells have stacks of their own.
        self.model.update(cx, |model, cx| model.set_stack(None, cx));
    }
}
