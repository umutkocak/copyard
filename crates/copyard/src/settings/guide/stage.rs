//! What the drawings of the guide are made of.
//!
//! A drawing is a function of the time: it says where everything is at one moment. So it can
//! be played, stopped and shown as a still picture, and no moment depends on the one before.
//! Places and sizes are in units. A whole stage is [`SIZE`], however large it is on the screen.

use std::{ops::Range, sync::Arc};

use copyard_core::t;
use gpui::{
    BoxShadow, Div, FontWeight, HighlightStyle, Hsla, IntoElement, ParentElement, Path, PathBuilder, Pixels,
    RenderImage, SharedString, Styled, StyledText, Window, black, canvas, div, img, linear_color_stop,
    linear_gradient, point, prelude::FluentBuilder, px, rgb, transparent_black, white,
};

use crate::{
    clip::parts,
    island::{self, PocketPose},
    theme::Theme,
    ui::{Icon, MONO, column, key_caps, motion, row},
};

/// On a page of the usual width, a unit is a pixel.
pub const SIZE: (f32, f32) = (604., 268.);

/// Height of the bar of a window, of a clip in a pane and of the search above it.
pub const BAR: f32 = 23.;
pub const CARD: f32 = 37.;
pub const SEARCH: f32 = 31.;

/// Radius of the corners of the stage.
pub const ROUND: f32 = 14.;

/// How long a pointer is on its way.
const WAY: f32 = 0.55;

/// Left, top, width and height.
pub type Area = (f32, f32, f32, f32);

pub struct Stage {
    /// Seconds since the drawing began.
    pub time: f32,
    /// How large a unit is.
    pub scale: f32,
    pub theme: Theme,
    /// The keys that open Copyard and that take a screenshot on this computer.
    pub open_keys: SharedString,
    pub shot_keys: SharedString,
    pub logo: Option<Arc<RenderImage>>,
}

/// The programs in the drawings. They look like nobody's in particular.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum App {
    Mail,
    Browser,
    Notes,
    Photos,
    Remote,
    Terminal,
    Assistant,
}

/// The time.
impl Stage {
    /// How much of the way from one moment to the other has gone, slower at both ends.
    pub fn way(&self, from: f32, to: f32) -> f32 {
        let part = ((self.time - from) / (to - from)).clamp(0., 1.);
        part * part * (3. - 2. * part)
    }

    /// The same for something that appears: fast at first, and there after a quarter of a second.
    pub fn pop(&self, at: f32) -> f32 {
        let part = ((self.time - at) / 0.26).clamp(0., 1.);
        1. - (1. - part).powi(3)
    }

    /// 1 between the two moments, and 0 before and after them.
    pub fn there(&self, from: f32, to: f32) -> f32 {
        self.pop(from) * (1. - self.way(to - 0.16, to))
    }

    /// 1 at this moment, and 0 shortly before and after it.
    pub fn press(&self, at: f32) -> f32 {
        let since = self.time - at;
        let part = if since < 0. { 1. + since / 0.07 } else { 1. - (since - 0.1) / 0.14 };
        part.clamp(0., 1.)
    }

    /// What is left of a push at this moment. It swings.
    pub fn shake(&self, at: f32) -> f32 {
        if self.time < at { 0. } else { motion::swing(self.time - at) }
    }

    pub fn is_past(&self, moment: f32) -> bool {
        self.time >= moment
    }

    /// As much of a text as is there when somebody types it between these moments.
    pub fn typed<'a>(&self, text: &'a str, from: f32, until: f32) -> &'a str {
        let share = ((self.time - from) / (until - from)).clamp(0., 1.);
        let letters = (share * text.chars().count() as f32) as usize;
        text.char_indices().nth(letters).map_or(text, |(end, _)| &text[..end])
    }

    /// The place of something that has to be at each of these places at its moment, and waits
    /// there until it has to leave for the next one.
    pub fn along(&self, stops: &[(f32, (f32, f32))]) -> (f32, f32) {
        let mut place = stops[0].1;
        for (before, stop) in stops.iter().zip(&stops[1..]) {
            let leaves = (stop.0 - WAY).max(before.0);
            if self.is_past(leaves) {
                let share = self.way(leaves, stop.0);
                place = (between(before.1.0, stop.1.0, share), between(before.1.1, stop.1.1, share));
            }
        }
        place
    }
}

pub fn between(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

/// Where something is that flies from one place to another, in an arc of this height.
pub fn flight(from: Area, to: Area, share: f32, height: f32) -> Area {
    let part = |from, to| between(from, to, share);
    let arc = height * (share * std::f32::consts::PI).sin();
    (part(from.0, to.0), part(from.1, to.1) - arc, part(from.2, to.2), part(from.3, to.3))
}

/// A colour on its way to another one. Both are solid.
pub fn mix(from: Hsla, to: Hsla, share: f32) -> Hsla {
    from.blend(to.opacity(share.clamp(0., 1.)))
}

/// Where a part is in the words, with large letters or small ones. The two can differ in their bytes.
fn place_of(part: &str, words: &str) -> Option<Range<usize>> {
    let is_there = |rest: &str| {
        let mut letters = rest.chars();
        part.chars().all(|a| letters.next().is_some_and(|b| a.to_lowercase().eq(b.to_lowercase())))
    };
    let start = words.char_indices().map(|(at, _)| at).find(|at| is_there(&words[*at..]))?;
    let length: usize = words[start..].chars().zip(part.chars()).map(|(letter, _)| letter.len_utf8()).sum();
    (length > 0).then_some(start..start + length)
}

/// Places and text.
impl Stage {
    pub fn px(&self, units: f32) -> Pixels {
        px(units * self.scale)
    }

    pub fn whole(&self) -> Div {
        self.at((0., 0., SIZE.0, SIZE.1))
    }

    pub fn at(&self, (left, top, width, height): Area) -> Div {
        div().absolute().left(self.px(left)).top(self.px(top)).w(self.px(width)).h(self.px(height))
    }

    /// One line of words.
    pub fn text(&self, words: impl Into<SharedString>, size: f32, color: Hsla) -> Div {
        self.line(size, color).child(words.into())
    }

    pub fn strong(&self, words: impl Into<SharedString>, size: f32, color: Hsla) -> Div {
        self.text(words, size, color).font_weight(FontWeight::SEMIBOLD)
    }

    fn line(&self, size: f32, color: Hsla) -> Div {
        div()
            .flex_none()
            .text_size(self.px(size))
            .line_height(self.px(size * 1.4))
            .text_color(color)
            .whitespace_nowrap()
    }

    /// Words with a colour behind a part of them.
    pub fn marked(&self, words: &str, part: &str, size: f32, ink: Hsla, mark: Hsla) -> Div {
        let marks = place_of(part, words).map(|place| {
            let style = HighlightStyle { background_color: Some(mark), ..Default::default() };
            (place, style)
        });
        self.line(size, ink).child(StyledText::new(words.to_owned()).with_highlights(marks))
    }

    /// Words that somebody has selected, or that have just been pasted.
    pub fn selected(&self, words: impl IntoElement, strength: f32) -> Div {
        div()
            .flex_none()
            .mx(self.px(-3.))
            .px(self.px(3.))
            .rounded(self.px(3.))
            .bg(self.theme.accent_wash.opacity(strength))
            .child(words)
    }

    /// Words that nobody has to read.
    pub fn gray(&self, width: f32) -> Div {
        div().flex_none().w(self.px(width)).h(self.px(4.)).rounded_full().bg(self.theme.ink.opacity(0.14))
    }

    pub fn caret(&self, height: f32) -> Div {
        let shown = if (self.time * 1.5).fract() < 0.62 { 1. } else { 0. };
        div().flex_none().w(self.px(1.4)).h(self.px(height)).bg(self.theme.accent_ink.opacity(shown))
    }

    fn shadow(&self, far: f32, strength: f32) -> Vec<BoxShadow> {
        let strength = if self.theme.dark { strength * 2. } else { strength };
        vec![
            BoxShadow::new(px(0.), self.px(far), black().opacity(strength)).blur_radius(self.px(far * 2.6)),
            BoxShadow::new(px(0.), self.px(1.), black().opacity(strength * 0.6)).blur_radius(self.px(2.)),
        ]
    }
}

/// Things.
impl Stage {
    /// The sign of a program.
    pub fn app(&self, app: App, size: f32) -> Div {
        let (top, bottom, icon) = match app {
            App::Mail => (0x5FC0FF, 0x2B86EA, Icon::Mail),
            App::Browser => (0x5C93FF, 0x2B5FD4, Icon::Globe),
            App::Notes => (0xFFD15E, 0xF0A21F, Icon::Text),
            App::Photos => (0xFF9474, 0xEE4F75, Icon::Image),
            App::Remote => (0x55CFA7, 0x178A63, Icon::OnScreen),
            App::Terminal => (0x414B5A, 0x1B2029, Icon::Code),
            App::Assistant => (0xB08CFF, 0x7348DC, Icon::Bot),
        };
        let shades =
            linear_gradient(180., linear_color_stop(rgb(top), 0.), linear_color_stop(rgb(bottom), 1.));
        row()
            .flex_none()
            .justify_center()
            .size(self.px(size))
            .rounded(self.px(size * 0.27))
            .bg(shades)
            .text_color(white())
            .child(icon.size(self.px(size * 0.64)))
    }

    /// A window of another program. What is in it begins below [`BAR`].
    pub fn window(&self, area: Area, app: App, title: &'static str) -> Div {
        let theme = &self.theme;
        let mac = cfg!(target_os = "macos");
        let lights = [0xFF5F57, 0xFEBC2E, 0x28C840]
            .map(|light| div().flex_none().size(self.px(6.5)).rounded_full().bg(rgb(light)));
        let signs = [Icon::WindowMinimize, Icon::WindowMaximize, Icon::DismissSmall]
            .map(|sign| sign.size(self.px(10.)).text_color(theme.ink3));
        let bar = row()
            .flex_none()
            .h(self.px(BAR))
            .px(self.px(9.))
            .gap(self.px(6.))
            .rounded_t(self.px(8.))
            .bg(theme.field)
            .when(mac, |bar| bar.child(row().gap(self.px(4.)).pr(self.px(3.)).children(lights)))
            .child(self.app(app, 13.))
            .child(self.text(title, 10.5, theme.ink2))
            .when(!mac, |bar| bar.child(row().ml_auto().gap(self.px(7.)).children(signs)));
        self.at(area)
            .flex()
            .flex_col()
            .rounded(self.px(9.))
            .bg(theme.popover)
            .border_1()
            .border_color(theme.line)
            .shadow(self.shadow(5., 0.09))
            .child(bar)
    }

    /// A part of Copyard. It comes from a little below while it is not wholly `shown`.
    pub fn pane(&self, (left, top, width, height): Area, shown: f32) -> Div {
        self.at((left, top + 9. * (1. - shown), width, height))
            .flex()
            .flex_col()
            .opacity(shown)
            .rounded(self.px(11.))
            .bg(self.theme.surface)
            .border_1()
            .border_color(self.theme.rim)
            .shadow(self.shadow(9., 0.13))
    }

    /// The first line of a pane, with what is typed there.
    pub fn search(&self, typed: &str) -> Div {
        self.marked_search(typed, transparent_black())
    }

    /// The same with a colour behind the words.
    pub fn marked_search(&self, typed: &str, mark: Hsla) -> Div {
        let theme = &self.theme;
        row()
            .flex_none()
            .h(self.px(SEARCH))
            .px(self.px(11.))
            .child(Icon::Search.size(self.px(13.)).text_color(theme.ink3))
            .child(div().w(self.px(8.)))
            .when(!typed.is_empty(), |search| {
                search.child(self.text(typed.to_owned(), 12., theme.ink).rounded(self.px(3.)).bg(mark))
            })
            .child(self.caret(14.))
            .when(typed.is_empty(), |search| {
                search.child(self.text(t!("Search clips"), 12., theme.ink3).pl(self.px(1.)))
            })
    }

    /// The background of a clip with the sign of its program. The one that would be pasted is
    /// `chosen`, from 0 to 1.
    pub fn tile(&self, app: App, height: f32, chosen: f32) -> Div {
        row()
            .flex_none()
            .h(self.px(height))
            .px(self.px(8.))
            .gap(self.px(8.))
            .rounded(self.px(8.))
            .bg(mix(self.card(), self.theme.accent, chosen))
            .child(self.app(app, 19.))
    }

    /// A clip in a pane.
    pub fn clip(
        &self,
        app: App,
        title: impl IntoElement,
        note: &'static str,
        when: impl Into<SharedString>,
        chosen: f32,
    ) -> Div {
        self.tile(app, CARD, chosen)
            .child(column().flex_1().min_w_0().overflow_hidden().child(title).child(self.text(
                note,
                9.5,
                self.quiet(chosen),
            )))
            .child(self.text(when, 9.5, self.quiet(chosen)))
    }

    /// The background of a clip.
    pub fn card(&self) -> Hsla {
        self.theme.surface.blend(self.theme.card_hover)
    }

    /// The ink of a clip that is `chosen` this much, for its title and for the rest.
    pub fn loud(&self, chosen: f32) -> Hsla {
        mix(self.theme.ink, self.theme.on_accent, chosen)
    }

    pub fn quiet(&self, chosen: f32) -> Hsla {
        mix(self.card().blend(self.theme.ink3), self.theme.on_accent.opacity(0.85), chosen)
    }

    /// The title of a clip.
    pub fn title(&self, words: impl Into<SharedString>, chosen: f32) -> Div {
        self.text(words, 11.5, self.loud(chosen)).font_weight(FontWeight::MEDIUM)
    }

    /// The title of a clip with a colour behind a part of it.
    pub fn marked_title(&self, words: &str, part: &str, chosen: f32, mark: Hsla) -> Div {
        self.marked(words, part, 11.5, self.loud(chosen), mark).font_weight(FontWeight::MEDIUM)
    }

    /// A clip on its way into a folder of this color. Its title goes first when it gets small.
    pub fn flying(&self, area: Area, words: &'static str, color: Hsla) -> Div {
        self.at(area)
            .flex()
            .items_center()
            .overflow_hidden()
            .px(self.px(7.))
            .rounded(self.px(6.))
            .bg(color)
            .child(self.text(words, 10., white()).font_weight(FontWeight::MEDIUM))
    }

    /// What the panel says above its clips.
    pub fn banner(&self, icon: Icon, quiet: &str, loud: &'static str) -> Div {
        let theme = &self.theme;
        row()
            .flex_none()
            .h(self.px(34.))
            .px(self.px(10.))
            .gap(self.px(8.))
            .rounded(self.px(8.))
            .bg(theme.field)
            .child(icon.size(self.px(13.)).text_color(theme.pin))
            .child(
                column()
                    .when(!quiet.is_empty(), |words| {
                        words.child(self.text(quiet.to_owned(), 9.5, theme.ink2))
                    })
                    .child(self.strong(loud, 10., theme.ink)),
            )
    }

    /// Something in a list that makes room or takes it, with everything in it.
    pub fn folded(&self, height: f32, gap: f32, shown: f32, content: impl IntoElement) -> Div {
        div()
            .flex_none()
            .overflow_hidden()
            .h(self.px((height + gap) * shown))
            .opacity(shown)
            .child(div().h(self.px(height)).child(content))
    }

    /// Keys that go down at this moment. They come a little before it and leave a little after.
    pub fn keys(&self, binding: &str, at: f32) -> Div {
        self.held_keys(binding, &[at])
    }

    /// The same for keys that are pressed several times.
    pub fn held_keys(&self, binding: &str, moments: &[f32]) -> Div {
        let (first, last) = (moments[0], moments[moments.len() - 1]);
        let down = moments.iter().map(|at| self.press(*at)).fold(0., f32::max);
        let caps = key_caps(binding).into_iter().map(|cap| self.key(cap, down));
        self.at((0., 226., SIZE.0, 28.))
            .flex()
            .items_center()
            .justify_center()
            .gap(self.px(5.))
            .opacity(self.there(first - 0.6, last + 0.6))
            .children(caps)
    }

    fn key(&self, name: SharedString, down: f32) -> Div {
        let theme = &self.theme;
        let name = if &*name == "↵" { t!("Enter").into() } else { name };
        let depth = 2.6;
        let side = theme.window.blend(theme.ink.opacity(if theme.dark { 0.34 } else { 0.24 }));
        let face = row()
            .justify_center()
            .h(self.px(24.))
            .min_w(self.px(26.))
            .px(self.px(8.))
            .rounded(self.px(6.5))
            .bg(mix(theme.popover, theme.accent, down))
            .border_1()
            .border_color(mix(side, theme.accent, down))
            .child(self.text(name, 11.5, self.loud(down)).font_weight(FontWeight::MEDIUM));
        div()
            .flex_none()
            .mt(self.px(depth * down))
            .pb(self.px(depth * (1. - down)))
            .rounded(self.px(7.))
            .bg(side)
            .child(face)
    }

    /// The pointer of the mouse. A click sends a ring out at its moment.
    pub fn pointer(&self, (x, y): (f32, f32), clicks: &[f32]) -> Div {
        let scale = self.scale;
        let arrow = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                const TIP: [(f32, f32); 7] =
                    [(0., 0.), (0., 15.6), (3.7, 12.3), (6.3, 18.2), (8.9, 17.1), (6.4, 11.4), (11.4, 11.4)];
                let outline = TIP.map(|(x, y)| bounds.origin + point(px(x * scale), px(y * scale)));
                let shape = |mut path: PathBuilder| {
                    path.add_polygon(&outline, true);
                    path.build()
                };
                fill(shape(PathBuilder::stroke(px(2.6 * scale))), white(), window);
                fill(shape(PathBuilder::fill()), rgb(0x15191B).into(), window);
            },
        );
        let rings = clicks.iter().map(|at| {
            let share = ((self.time - at) / 0.42).clamp(0., 1.);
            let size = between(6., 30., 1. - (1. - share).powi(2));
            let seen = if self.is_past(*at) { 1. - share } else { 0. };
            self.at((-size / 2., -size / 2., size, size))
                .rounded_full()
                .border(self.px(1.8))
                .border_color(self.theme.accent_ink.opacity(seen))
        });
        self.at((x, y, 13., 20.)).children(rings).child(arrow.size_full())
    }

    /// The island, with what is on it from the left to the right. It grows out of the upper edge of
    /// the stage, as the real one does out of the edge of the screen.
    pub fn island(&self, width: f32, shown: f32) -> Div {
        let (width, height) = (width + 6., 32.);
        let hidden = height * (1. - shown);
        let (ear, radius) = (10. * shown, 14.5 * shown);
        let shape = div()
            .absolute()
            .inset_0()
            .top(self.px(hidden))
            .rounded_b(self.px(radius))
            .shadow(self.shadow(5., 0.2 * shown))
            .child(island::outline(ear * self.scale, radius * self.scale, black()).size_full());
        self.at(((SIZE.0 - width) / 2., -hidden, width, height))
            .flex()
            .items_center()
            .gap(self.px(7.))
            .px(self.px(12.))
            .child(shape)
    }

    /// The pocket with this many cards in it. At each moment one falls in, or jumps out.
    pub fn pocket(&self, cards: usize, falls: &[f32], jumps: &[f32]) -> Div {
        let last = |moments: &[f32]| moments.iter().copied().filter(|at| self.is_past(*at)).fold(None, max);
        let (fell, jumped) = (last(falls), last(jumps));
        let mut pose = PocketPose { rest: 0.55, ..Default::default() };
        let mut cards = cards;
        if let Some(at) = fell.filter(|_| jumped < fell) {
            pose.raised = 1. - self.pop(at);
            pose.dip = 2.4 * self.shake(at + 0.08);
            pose.stitch = self.way(at + 0.1, at + 0.75);
        }
        if let Some(at) = jumped.filter(|at| fell < jumped && self.time < at + 0.26) {
            pose.raised = self.pop(at);
            cards += 1;
        }
        let thread = rgb(0xFFC04D).into();
        div()
            .flex_none()
            .w(self.px(24.))
            .h(self.px(32.))
            .child(island::pocket(24. * self.scale, cards, pose, thread).size_full())
    }

    /// What the island asks for, as something to click on.
    pub fn chip(&self, color: Hsla, name: &'static str, down: f32) -> Div {
        row()
            .flex_none()
            .h(self.px(20.))
            .px(self.px(7.))
            .gap(self.px(4.))
            .rounded_full()
            .border_1()
            .border_dashed()
            .border_color(rgb(0xFFC04D).opacity(0.8))
            .bg(mix(rgb(0x262A33).into(), color, down * 0.7))
            .child(self.folder(color, 12., 0.))
            .child(self.text(name, 10.5, white()).font_weight(FontWeight::MEDIUM))
    }

    /// A folder. Its front gives way when something falls in.
    pub fn folder(&self, color: Hsla, size: f32, open: f32) -> Div {
        parts::pocket_icon(color, size * self.scale, open)
    }

    pub fn sign(&self, size: f32) -> Div {
        let logo = self.logo.clone().map(|logo| img(logo).size_full());
        div().flex_none().size(self.px(size)).children(logo)
    }

    /// A photo of a beach.
    pub fn beach(&self, (width, height): (f32, f32), radius: f32) -> Div {
        let (scale, radius) = (self.scale, self.px(radius));
        let shades =
            linear_gradient(160., linear_color_stop(rgb(0x5CC6DA), 0.), linear_color_stop(rgb(0x2F7FC6), 1.));
        let sand = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                let at =
                    |x: f32, y: f32| bounds.origin + point(bounds.size.width * x, bounds.size.height * y);
                let round = radius.min(bounds.size.height * 0.3);
                let mut path = PathBuilder::fill();
                path.move_to(at(0., 0.74));
                path.curve_to(at(0.42, 0.74), at(0.2, 0.52));
                path.curve_to(at(1., 0.6), at(0.72, 1.));
                path.line_to(at(1., 1.) - point(px(0.), round));
                path.curve_to(at(1., 1.) - point(round, px(0.)), at(1., 1.));
                path.line_to(at(0., 1.) + point(round, px(0.)));
                path.curve_to(at(0., 1.) - point(px(0.), round), at(0., 1.));
                path.close();
                fill(path.build(), rgb(0xF3E3C3).into(), window);
            },
        );
        let sun = height * 0.24;
        div()
            .relative()
            .flex_none()
            .w(px(width * scale))
            .h(px(height * scale))
            .rounded(radius)
            .bg(shades)
            .child(self.at((width * 0.76, height * 0.2, sun, sun)).rounded_full().bg(rgb(0xFFF1BE)))
            .child(sand.absolute().inset_0())
    }

    /// A thread with this much of it sewn, through these places.
    pub fn seam(&self, places: &[(f32, f32)], share: f32) -> Div {
        let (scale, color) = (self.scale, self.theme.pin);
        let places = places.to_vec();
        self.whole().child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let at = |(x, y): (f32, f32)| bounds.origin + point(px(x * scale), px(y * scale));
                    for dash in dashes(&places, 5., 3.6, share) {
                        let mut path = PathBuilder::stroke(px(1.7 * scale));
                        path.move_to(at(dash.0));
                        path.line_to(at(dash.1));
                        fill(path.build(), color, window);
                    }
                },
            )
            .size_full(),
        )
    }

    /// Text in which every letter is as wide as the others.
    pub fn code(&self, words: impl Into<SharedString>, size: f32, color: Hsla) -> Div {
        self.text(words, size, color).font_family(MONO)
    }
}

fn max(latest: Option<f32>, moment: f32) -> Option<f32> {
    Some(latest.map_or(moment, |latest| latest.max(moment)))
}

fn fill(path: gpui::Result<Path>, color: Hsla, window: &mut Window) {
    if let Ok(path) = path {
        window.paint_path(path, color);
    }
}

type Place = (f32, f32);

/// The dashes of a thread through these places, up to this share of its length.
fn dashes(places: &[Place], length: f32, gap: f32, share: f32) -> Vec<(Place, Place)> {
    let ways = places.iter().zip(&places[1..]);
    let long = |a: &Place, b: &Place| ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
    let whole: f32 = ways.clone().map(|(a, b)| long(a, b)).sum();
    let along = |distance: f32| {
        let mut left = distance;
        for (a, b) in ways.clone() {
            let long = long(a, b);
            if left <= long {
                let share = left / long.max(0.01);
                return (between(a.0, b.0, share), between(a.1, b.1, share));
            }
            left -= long;
        }
        places[places.len() - 1]
    };
    let end = whole * share.clamp(0., 1.);
    let starts = (0..).map(|index| index as f32 * (length + gap)).take_while(|start| *start < end);
    starts.map(|start| (along(start), along((start + length).min(end)))).collect()
}
