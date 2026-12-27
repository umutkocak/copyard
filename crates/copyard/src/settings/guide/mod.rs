//! What Copyard can do, one thing at a time: a drawing that moves, and a few words about it.
//!
//! The guide takes over the settings window while it is open. [`list`] is where the pages are
//! otherwise, and the [`Guide`] itself is beside it.

mod chapters;
mod find;
mod paste;
mod rest;
mod screen;
mod stage;

use std::{cell::Cell, rc::Rc, sync::Arc, time::Instant};

use copyard_core::{
    lang::text,
    settings::{Settings, Shortcuts},
    t,
};
use gpui::{
    AnimationExt, AnyElement, App, Background, Context, Div, Entity, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Render, RenderImage, Role, ScrollHandle, SharedString,
    SpringAnimation, StatefulInteractiveElement, Styled, Subscription, Window, canvas, div,
    linear_color_stop, linear_gradient, point, prelude::FluentBuilder, px, rgb, transparent_black,
};
use gpui_base::Scrollbar;

pub use self::chapters::Chapter;
use self::{
    chapters::PARTS,
    stage::{ROUND, SIZE, Stage},
};
use super::{MARGIN, SIDEBAR, STRIP, TABS_EDGE};
use crate::{
    model::{Model, pictures},
    request::{Request, SettingsPage},
    theme::{ActiveTheme, Theme},
    ui::{Button, Icon, IconButton, KeyHint, LOGO, SLIDE, column, motion, row},
};

/// A drawing, how many seconds it takes, and the moment that says the most.
#[derive(Clone, Copy)]
pub struct Film {
    scene: fn(&Stage) -> Div,
    length: f32,
    rest: f32,
}

/// Keys that belong to a chapter, and what they do.
enum Keys {
    /// They work in the panel.
    Panel(&'static str, &'static str),
    /// They work everywhere, and the user chooses them.
    Global(fn(&Shortcuts) -> &String, &'static str),
}

type Act = dyn Fn(&mut Model, &mut Context<Model>);

/// Something to try right away.
#[derive(Clone)]
struct Offer {
    label: SharedString,
    act: Rc<Act>,
}

/// How often a drawing is played before it stays at the moment that says the most. Nothing should
/// move forever beside somebody who reads.
const TIMES: f32 = 2.;
/// A drawing comes and goes in this time.
const FADE: f32 = 0.16;

/// Where a drawing is in its time.
#[derive(Clone, Copy, Debug)]
struct Play {
    length: f32,
    rest: f32,
    /// Seconds that it was played before `since`.
    before: f32,
    /// `None` while it stands still.
    since: Option<Instant>,
}

impl Play {
    fn new(film: &Film) -> Play {
        Play { length: film.length, rest: film.rest, before: 0., since: None }
    }

    /// Stands at the moment that says the most.
    fn finished(film: &Film) -> Play {
        let play = Play::new(film);
        Play { before: play.end(), ..play }
    }

    fn end(&self) -> f32 {
        TIMES * self.length + self.rest
    }

    fn played(&self, now: Instant) -> f32 {
        let since = self.since.map_or(0., |since| motion::seconds(since, now));
        (self.before + since).min(self.end())
    }

    fn moves(&self, now: Instant) -> bool {
        self.since.is_some() && self.played(now) < self.end()
    }

    /// The moment of the drawing, and how much of it is there.
    fn moment(&self, now: Instant) -> (f32, f32) {
        let played = self.played(now);
        if played >= self.end() {
            return (self.rest, 1.);
        }
        let time = played % self.length;
        (time, (time.min(self.length - time) / FADE).clamp(0., 1.))
    }

    /// Goes on, or begins again after its end.
    fn start(&mut self, now: Instant) {
        let played = self.played(now);
        self.before = if played < self.end() { played } else { 0. };
        self.since = Some(now);
    }

    fn stop(&mut self, now: Instant) {
        self.before = self.played(now);
        self.since = None;
    }
}

pub struct Guide {
    model: Entity<Model>,
    /// The chapters about something that exists here, with the title of their part.
    chapters: Vec<(&'static str, &'static Chapter)>,
    chosen: usize,
    offer: Option<Offer>,
    play: Play,
    /// The drawing stopped because the window is not in use, and goes on with it.
    waits: bool,
    scroll: ScrollHandle,
    /// The list has to show the chosen chapter. How far it scrolls is only known when it has a place.
    unseen: Rc<Cell<bool>>,
    logo: Option<Arc<RenderImage>>,
    _subscriptions: [Subscription; 2],
}

/// Height of a chapter in the list, and of the title above a part.
const ROW: f32 = 26.;
const TITLE: f32 = 25.;
/// What the words below the drawing need.
const WORDS: f32 = 212.;

impl Guide {
    /// Begins with this chapter.
    pub fn new(model: Entity<Model>, chosen: usize, window: &mut Window, cx: &mut Context<Self>) -> Guide {
        let parts = PARTS.iter().flat_map(|part| part.chapters.iter().map(|chapter| (part.title, chapter)));
        let chapters: Vec<_> = parts.filter(|(_, chapter)| (chapter.exists)()).collect();
        let changes = cx.observe(&model, |guide, _, cx| {
            guide.think_of_something(cx);
            cx.notify();
        });
        let used = cx.observe_window_activation(window, |guide, window, cx| {
            guide.wait(!window.is_window_active(), cx);
        });
        // From now on the panel does not point to the guide any more.
        if !model.read(cx).settings().general.guided {
            model.update(cx, |model, cx| {
                model.note_settings(|settings| settings.general.guided = true, cx);
            });
        }
        let mut guide = Guide {
            model,
            play: Play::new(&chapters[0].1.film),
            chapters,
            chosen: 0,
            offer: None,
            waits: false,
            scroll: ScrollHandle::new(),
            unseen: Rc::default(),
            logo: pictures::decode(LOGO, None).ready(),
            _subscriptions: [changes, used],
        };
        guide.show(chosen, cx);
        guide
    }

    pub fn chosen(&self) -> usize {
        self.chosen
    }

    fn chapter(&self) -> &'static Chapter {
        self.chapters[self.chosen].1
    }

    pub fn show(&mut self, index: usize, cx: &mut Context<Self>) {
        self.chosen = index.min(self.chapters.len() - 1);
        self.play = Play::new(&self.chapter().film);
        if cx.reduce_motion() {
            self.play = Play::finished(&self.chapter().film);
        } else if !self.waits {
            self.play.start(motion::now());
        }
        self.think_of_something(cx);
        self.unseen.set(true);
        cx.notify();
    }

    /// Shows the chapter before or after this one.
    pub fn step(&mut self, step: isize, cx: &mut Context<Self>) {
        let next = self.chosen.saturating_add_signed(step).min(self.chapters.len() - 1);
        if next != self.chosen {
            self.show(next, cx);
        }
    }

    pub fn play_or_pause(&mut self, cx: &mut Context<Self>) {
        let now = motion::now();
        if self.play.moves(now) {
            self.play.stop(now)
        } else {
            self.play.start(now)
        }
        cx.notify();
    }

    /// Stands still while the user is in another window, and goes on after that.
    fn wait(&mut self, waits: bool, cx: &mut Context<Self>) {
        let now = motion::now();
        if waits && self.play.moves(now) {
            self.play.stop(now);
            self.waits = true;
        } else if !waits && std::mem::take(&mut self.waits) {
            self.play.start(now);
        }
        cx.notify();
    }

    /// What there is to try depends on the clips and the settings.
    fn think_of_something(&mut self, cx: &mut Context<Self>) {
        let offer = self.chapter().offer;
        self.offer = self.model.update(cx, offer);
    }

    fn ask(&self, request: Request, cx: &mut Context<Self>) {
        self.model.update(cx, |_, cx| cx.emit(request));
    }

    /// Where a chapter begins in the list.
    fn place(&self, index: usize) -> f32 {
        let before = &self.chapters[..=index];
        let titles = 1 + before.windows(2).filter(|pair| pair[0].0 != pair[1].0).count();
        TITLE * titles as f32 + ROW * index as f32
    }

    /// Scrolls the list to the chosen chapter, right before the list is placed.
    fn reveal(&self) -> impl IntoElement {
        let (unseen, scroll, top) = (self.unseen.clone(), self.scroll.clone(), self.place(self.chosen));
        let scroll_there = move |height: f32| {
            let offset = scroll.offset();
            // The chapters beside it can be seen as well.
            let wanted = (-f32::from(offset.y)).max(top + 2. * ROW - height).min(top - TITLE).max(0.);
            scroll.set_offset(point(offset.x, px(-wanted)));
        };
        canvas(
            move |bounds, _, _| {
                if unseen.take() {
                    scroll_there(bounds.size.height.into());
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    }

    fn stage(&self, scale: f32, time: f32, cx: &App) -> Stage {
        let shortcuts = &self.model.read(cx).settings().shortcuts;
        stage_with(shortcuts, scale, time, self.logo.clone(), cx)
    }

    fn render_drawing(&self, scale: f32, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let (now, film) = (motion::now(), self.chapter().film);
        let (moves, (time, shown)) = (self.play.moves(now), self.play.moment(now));
        let (icon, label) = if moves { (Icon::Pause, t!("Pause")) } else { (Icon::Play, t!("Play")) };
        let button = div()
            .absolute()
            .right(px(10.))
            .bottom(px(18.))
            .rounded_full()
            .bg(theme.popover)
            .shadow_sm()
            // It would be in the way of what moves.
            .when(moves, |button| button.opacity(0.).group_hover("drawing", |style| style.opacity(1.)))
            .child(
                IconButton::new("play", icon, label)
                    .round()
                    .size(30. * scale.clamp(0.8, 1.2))
                    .tab()
                    .on_click(cx.listener(|guide, _, _, cx| guide.play_or_pause(cx))),
            );
        backdrop(scale, &theme)
            .id("drawing")
            .group("drawing")
            .role(Role::Image)
            .aria_label(t!("A drawing that moves: {name}", name = text(self.chapter().name)))
            .cursor_pointer()
            .on_click(cx.listener(|guide, _, _, cx| guide.play_or_pause(cx)))
            .child((film.scene)(&self.stage(scale, time, cx)).opacity(shown))
            .child(hem(time / film.length, &theme))
            .child(button)
    }

    fn render_words(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let chapter = self.chapter();
        let offer = self.offer.clone().map(|offer| {
            let model = self.model.clone();
            Button::new("offer", offer.label)
                .primary()
                .tab()
                .on_click(move |_, _, cx| model.update(cx, |model, cx| (offer.act)(model, cx)))
        });
        let shortcuts = self.model.read(cx).settings().shortcuts.clone();
        let keys = chapter.keys.iter().map(|keys| match keys {
            Keys::Panel(binding, does) => KeyHint::new(binding, text(does)).into_any_element(),
            Keys::Global(shortcut, does) if shortcut(&shortcuts).is_empty() => self.render_missing(does, cx),
            Keys::Global(shortcut, does) => KeyHint::new(shortcut(&shortcuts), text(does)).into_any_element(),
        });
        column()
            .pt(px(20.))
            .child(
                div()
                    .id("name")
                    .role(Role::Heading)
                    .text_size(px(20.))
                    .line_height(px(26.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text(chapter.name)),
            )
            .child(
                div()
                    .pt(px(6.))
                    .max_w(px(560.))
                    .text_size(px(14.))
                    .line_height(px(21.))
                    .text_color(theme.ink2)
                    .child(text(chapter.text)),
            )
            .child(
                row()
                    .pt(px(16.))
                    .gap(px(18.))
                    .text_color(theme.ink2)
                    .children(offer)
                    .children(keys.collect::<Vec<_>>()),
            )
    }

    /// A shortcut that has no keys yet, and the way to them.
    fn render_missing(&self, does: &'static str, cx: &mut Context<Self>) -> AnyElement {
        Button::new(does, t!("Choose a shortcut for it"))
            .quiet()
            .icon(Icon::Keyboard)
            .tab()
            .on_click(cx.listener(|guide, _, _, cx| {
                guide.ask(Request::Settings(SettingsPage::Shortcuts), cx);
            }))
            .into_any_element()
    }

    /// The names of the chapters before and after this one.
    fn render_neighbors(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let name = |index: usize| self.chapters.get(index).map(|(_, chapter)| text(chapter.name));
        let button = |id: &'static str, name: &'static str, step: isize| {
            Button::new(id, name)
                .quiet()
                .tab()
                .on_click(cx.listener(move |guide, _, _, cx| guide.step(step, cx)))
        };
        let before = self.chosen.checked_sub(1).and_then(name);
        row()
            .justify_between()
            // The words of the buttons are on the edges of the drawing, not their backgrounds.
            .mx(px(-8.))
            .pb(px(20.))
            .child(div().children(before.map(|name| button("before", name, -1).icon(Icon::ChevronLeft))))
            .children(
                name(self.chosen + 1).map(|name| button("after", name, 1).icon_after(Icon::ChevronRight)),
            )
    }
}

fn stage_with(
    shortcuts: &Shortcuts,
    scale: f32,
    time: f32,
    logo: Option<Arc<RenderImage>>,
    cx: &App,
) -> Stage {
    let usual = Settings::default().shortcuts;
    let keys = |chosen: &String, usual: String| if chosen.is_empty() { usual } else { chosen.clone() };
    Stage {
        time,
        scale,
        theme: cx.theme().solid(),
        open_keys: keys(&shortcuts.open_panel, usual.open_panel).into(),
        shot_keys: keys(&shortcuts.screenshot, usual.screenshot).into(),
        logo,
    }
}

/// The wall behind a drawing.
fn backdrop(scale: f32, theme: &Theme) -> Div {
    let (top, bottom) = if theme.dark { (0x232D47, 0x1A2133) } else { (0xE3EBFB, 0xD2DFF7) };
    let shades: Background =
        linear_gradient(165., linear_color_stop(rgb(top), 0.), linear_color_stop(rgb(bottom), 1.));
    div()
        .relative()
        .flex_none()
        .w(px(SIZE.0 * scale))
        .h(px(SIZE.1 * scale))
        .rounded(px(ROUND * scale))
        .overflow_hidden()
        .bg(shades)
}

/// The seam along the lower edge of a drawing. A thread runs through it as time goes by.
fn hem(gone: f32, theme: &Theme) -> impl IntoElement {
    const STITCHES: usize = 44;
    let stitches = (0..STITCHES).map(|index| {
        let sewn = (gone * STITCHES as f32 - index as f32).clamp(0., 1.);
        let hole = div().flex_1().h(px(2.)).rounded_full().bg(theme.ink.opacity(0.1));
        hole.when(sewn > 0., |hole| hole.bg(theme.pin.opacity(0.2 + 0.8 * sewn)))
    });
    row().absolute().left(px(16.)).right(px(16.)).bottom(px(7.)).gap(px(5.)).children(stitches)
}

/// How large a drawing can be, so that the words below it have their place.
fn scale(window: &Window) -> f32 {
    let room = window.viewport_size();
    let shadows = 2. * window.client_inset().map_or(0., f32::from);
    let width = f32::from(room.width) - shadows - SIDEBAR - 2. * MARGIN;
    let height = f32::from(room.height) - shadows - STRIP - WORDS;
    (width / SIZE.0).min(height / SIZE.1).clamp(0.6, 2.)
}

impl Render for Guide {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.play.moves(motion::now()) {
            window.request_animation_frame();
        }
        let scale = scale(window);
        column()
            .h_full()
            .w(px(SIZE.0 * scale))
            .mx_auto()
            .child(self.render_drawing(scale, cx))
            .child(self.render_words(cx))
            .child(div().flex_1())
            .child(self.render_neighbors(cx))
    }
}

/// The chapters below each other, for the side of the window.
pub fn list(guide: &Entity<Guide>, focus: &FocusHandle, window: &Window, cx: &App) -> impl IntoElement {
    let theme = *cx.theme();
    let view = guide.read(cx);
    let ringed = focus.is_focused(window) && window.last_input_was_keyboard();
    let place = px(view.place(view.chosen));
    let highlight = div()
        .absolute()
        .left(px(TABS_EDGE))
        .right(px(TABS_EDGE))
        .h(px(ROW))
        .rounded(px(8.))
        .map(|highlight| match theme.dark {
            true => highlight.bg(theme.field),
            false => highlight.bg(theme.sheet).shadow_sm(),
        })
        .border_2()
        .border_color(if ringed { theme.accent_ink } else { transparent_black() })
        .with_spring("chosen chapter", SpringAnimation::new(SLIDE).to(place), |highlight, top| {
            highlight.top(top)
        });
    let mut lines: Vec<AnyElement> = Vec::new();
    let mut last = "";
    for (index, &(part, chapter)) in view.chapters.iter().enumerate() {
        if std::mem::replace(&mut last, part) != part {
            lines.push(
                row()
                    .flex_none()
                    .items_end()
                    .h(px(TITLE))
                    .px(px(10.))
                    .pb(px(4.))
                    .text_size(px(11.))
                    .line_height(px(14.))
                    .text_color(theme.ink3)
                    .child(text(part))
                    .into_any_element(),
            );
        }
        let active = index == view.chosen;
        let guide = guide.clone();
        lines.push(
            row()
                .id(chapter.name)
                .role(Role::Tab)
                .aria_label(text(chapter.name))
                .aria_selected(active)
                .relative()
                .flex_none()
                .h(px(ROW))
                .px(px(10.))
                .gap(px(9.))
                .rounded(px(8.))
                .cursor_pointer()
                .text_size(px(12.5))
                .text_color(if active { theme.ink } else { theme.ink2 })
                .map(|line| match active {
                    true => line.font_weight(FontWeight::MEDIUM),
                    false => line.hover(|style| style.bg(theme.field).text_color(theme.ink)),
                })
                .on_click(move |_, _, cx| guide.update(cx, |guide, cx| guide.show(index, cx)))
                .child(chapter.icon.size(px(16.)))
                .child(div().flex_1().min_w_0().truncate().child(text(chapter.name)))
                .into_any_element(),
        );
    }
    div()
        .relative()
        .flex_1()
        .min_h_0()
        .child(view.reveal())
        .child(
            column().id("chapters").size_full().overflow_y_scroll().track_scroll(&view.scroll).child(
                column()
                    .id("chapter list")
                    .key_context("Navigation")
                    .track_focus(focus)
                    .role(Role::TabList)
                    .aria_label(t!("Chapters"))
                    .relative()
                    .flex_none()
                    .px(px(TABS_EDGE))
                    .pb(px(12.))
                    .child(highlight)
                    .children(lines),
            ),
        )
        .child(Scrollbar::vertical(&view.scroll))
}

#[cfg(feature = "snapshots")]
pub mod demo {
    //! The drawings on their own, for pictures of them.

    use super::*;

    /// All chapters there are, on any system.
    pub fn names() -> Vec<&'static str> {
        PARTS.iter().flat_map(|part| part.chapters).map(|chapter| chapter.name).collect()
    }

    /// Several moments of one drawing beside each other.
    pub struct Sheet {
        pub chapter: usize,
        pub moments: Vec<f32>,
        pub scale: f32,
        /// Drawings in a row.
        pub columns: usize,
        logo: Option<Arc<RenderImage>>,
    }

    impl Sheet {
        pub fn new(_: Entity<Model>, _: &mut Window, _: &mut Context<Self>) -> Sheet {
            let logo = pictures::decode(LOGO, None).ready();
            Sheet { chapter: 0, moments: vec![0.], scale: 1., columns: 1, logo }
        }

        /// How many seconds the drawing takes.
        pub fn length(&self) -> f32 {
            self.film().length
        }

        /// The moment at which it stands still in the end.
        pub fn rest(&self) -> f32 {
            self.film().rest
        }

        fn film(&self) -> Film {
            let chapters = PARTS.iter().flat_map(|part| part.chapters);
            chapters.map(|chapter| chapter.film).nth(self.chapter).expect("there is such a chapter")
        }
    }

    impl Render for Sheet {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let (theme, film) = (*cx.theme(), self.film());
            let stage = |time: f32| {
                let keys = Settings::default().shortcuts;
                let stage = stage_with(&keys, self.scale, time, self.logo.clone(), cx);
                backdrop(self.scale, &theme).child((film.scene)(&stage))
            };
            let rows = self
                .moments
                .chunks(self.columns)
                .map(|moments| row().gap(px(8.)).children(moments.iter().map(|moment| stage(*moment))));
            column()
                .size_full()
                .gap(px(8.))
                .bg(theme.window)
                .font_family(crate::ui::FONT)
                .children(rows.collect::<Vec<_>>())
        }
    }
}

#[cfg(all(test, feature = "snapshots"))]
mod tests {
    use std::time::Duration;

    use gpui::{AppContext, TestAppContext};

    use super::*;

    const FILM: Film = Film { scene: find::open, length: 4., rest: 1.5 };

    #[test]
    fn a_drawing_stops_where_it_says_the_most() {
        let start = Instant::now();
        let after = |seconds: f32| start + Duration::from_secs_f32(seconds);
        let mut play = Play::new(&FILM);
        assert!(!play.moves(after(1.)));
        play.start(start);
        let time = |play: &Play, seconds: f32| (play.moment(after(seconds)).0 * 100.).round() / 100.;
        assert_eq!((time(&play, 1.), time(&play, 5.), time(&play, 9.)), (1., 1., 1.));
        assert!(play.moves(after(9.4)) && !play.moves(after(9.6)));
        assert_eq!((time(&play, 9.6), time(&play, 60.)), (1.5, 1.5));
        // Another click begins again.
        play.start(after(60.));
        assert_eq!((time(&play, 60.5), play.moves(after(60.5))), (0.5, true));
    }

    #[test]
    fn a_pause_leaves_a_drawing_where_it_is() {
        let start = Instant::now();
        let after = |seconds: f32| start + Duration::from_secs_f32(seconds);
        let mut play = Play::new(&FILM);
        play.start(start);
        play.stop(after(2.));
        assert_eq!((play.moment(after(30.)).0, play.moves(after(30.))), (2., false));
        play.start(after(30.));
        assert!((play.moment(after(31.)).0 - 3.).abs() < 0.01);
    }

    #[cfg(feature = "snapshots")]
    #[gpui::test]
    fn every_moment_of_every_drawing_can_be_drawn(cx: &mut TestAppContext) {
        let model = cx.update(Model::empty);
        let (sheet, cx) = cx.add_window_view(|window, cx| demo::Sheet::new(model, window, cx));
        for chapter in 0..demo::names().len() {
            for (scale, moments) in [(0.6, 12), (2., 7)] {
                sheet.update(cx, |sheet, cx| {
                    (sheet.chapter, sheet.scale, sheet.columns) = (chapter, scale, 4);
                    let moment = |index| sheet.length() * index as f32 / moments as f32;
                    sheet.moments = (0..=moments).map(moment).collect();
                    cx.notify();
                });
                cx.run_until_parked();
            }
        }
    }

    #[gpui::test]
    fn the_list_goes_to_the_chapter_that_is_open(cx: &mut TestAppContext) {
        let model = cx.update(Model::empty);
        struct Side(Entity<Guide>, FocusHandle);
        impl Render for Side {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                column().w(px(SIDEBAR)).h(px(300.)).child(list(&self.0, &self.1, window, cx))
            }
        }
        let (side, cx) = cx.add_window_view(|window, cx| {
            Side(cx.new(|cx| Guide::new(model, usize::MAX, window, cx)), cx.focus_handle())
        });
        let guide = side.read_with(cx, |side, _| side.0.clone());
        let in_sight = |cx: &mut gpui::VisualTestContext| {
            guide.read_with(cx, |guide, _| {
                let top = guide.place(guide.chosen) + f32::from(guide.scroll.offset().y);
                top >= 0. && top + ROW <= f32::from(guide.scroll.bounds().size.height)
            })
        };
        cx.run_until_parked();
        assert!(guide.read_with(cx, |guide, _| guide.chosen + 1 == guide.chapters.len()));
        assert!(in_sight(cx));
        for chapter in [0, 9, 4, 12] {
            guide.update(cx, |guide, cx| guide.show(chapter, cx));
            side.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
            assert!(in_sight(cx), "{chapter}");
        }
    }

    #[test]
    fn a_drawing_comes_and_goes_softly() {
        let start = Instant::now();
        let mut play = Play::new(&FILM);
        play.start(start);
        let shown = |seconds: f32| play.moment(start + Duration::from_secs_f32(seconds)).1;
        assert!(shown(0.) == 0. && shown(0.08) > 0.4 && shown(1.) == 1. && shown(3.95) < 0.4);
        assert_eq!(Play::finished(&FILM).moment(start), (1.5, 1.));
    }
}
