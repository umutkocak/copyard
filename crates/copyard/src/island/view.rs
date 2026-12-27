//! Draws the island. Where everything stands comes from [`super::motion::Pose`]; nothing here
//! depends on the frame before.

use copyard_core::{AppId, ClipId, GroupColor, t};
use gpui::{
    AnyElement, App, Bounds, BoxShadow, Context, Div, Entity, FontWeight, Hsla, InteractiveElement,
    IntoElement, ObjectFit, ParentElement, Pixels, Render, Role, SharedString, StatefulInteractiveElement,
    Styled, StyledImage, Toggled, Window, black, canvas, div, img, linear_color_stop, linear_gradient,
    prelude::FluentBuilder, px, rgb, white,
};

use super::{
    Island,
    face::{self, Choice, Face, Holds, Lead, Step, Steps, Subject, Tail},
    motion::Pose,
    outline,
    place::{End, Layout, Place, Shape},
    pocket::{self, Card, Cloth, Contents},
};
use crate::{
    clip::parts,
    model::{Model, pictures::Picture, stack::Then},
    theme::Theme,
    ui::{FONT, Icon, MONO, forget_pointer, row},
};

/// Past this share of its way, the new line can be seen.
const ROLLS_OVER: f32 = 0.28;
/// How far a line rolls.
const ROLL: f32 = 13.;

impl Render for Island {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = self.clock.now();
        if self.clock.is_running() && !self.motion.is_settled(now) {
            window.request_animation_frame();
        }
        let root = div().relative().size_full().font_family(FONT);
        let Some(face) = self.face.clone() else { return root };
        let accent = self.model.read(cx).settings().appearance.accent;
        let theme = Theme::new(true, accent, false);
        let pose = self.motion.pose(now);
        let shape = pose.shape;
        self.window.cut.begin(window);
        self.window.cut.commit(shape.pieces());
        root.opacity(pose.opacity)
            .child(forget_pointer())
            .child(body(&shape, &self.motion.place(), &theme))
            .child(
                // Everything inside is cut off at the edge of the island.
                placed(shape.left, shape.top, shape.width, shape.height)
                    .overflow_hidden()
                    .child(self.lines(&face, &pose, &theme, window, cx))
                    .children(self.second_row(&pose, &theme, cx)),
            )
            .children(self.sensor(&face, cx))
    }
}

fn placed(left: f32, top: f32, width: f32, height: f32) -> Div {
    div().absolute().left(px(left)).top(px(top)).w(px(width)).h(px(height))
}

/// The shape itself. Where it hangs from the edge of the screen it is as black as a camera housing,
/// and one with it.
fn body(shape: &Shape, place: &Place, theme: &Theme) -> Div {
    let shadow = |y: f32, blur: f32, spread: f32, strength: f32| BoxShadow {
        blur_radius: px(blur),
        spread_radius: px(spread),
        ..BoxShadow::new(px(0.), px(y), black().opacity(strength))
    };
    let body = placed(shape.left, shape.top, shape.width, shape.height).rounded_b(px(shape.radius));
    if place.hangs() {
        // The shadow grows with what comes out, and lies below the island only: beside it, it would
        // show where the edge of the screen ends.
        let out = ((shape.height - place.head_room()) / 24.).clamp(0., 1.);
        let below = body.shadow(vec![shadow(9., 22., -7., 0.42 * out), shadow(3., 7., -3., 0.3 * out)]);
        let shape = *shape;
        let paint = move |view: Bounds<Pixels>, (), window: &mut Window, _: &mut App| {
            outline::paint(shape.bounds() + view.origin, shape.ear, shape.radius, black(), window);
        };
        return div().absolute().inset_0().child(below).child(canvas(|_, _, _| (), paint).size_full());
    }
    // Near black with a hint of denim, a fine light edge and a soft shadow. Behind the edge of the
    // screen it throws none.
    let out = (shape.bottom() / 40.).clamp(0., 1.);
    let shades =
        linear_gradient(180., linear_color_stop(rgb(0x171E2E), 0.), linear_color_stop(rgb(0x0B0E17), 1.));
    body.rounded_t(px(shape.top_radius))
        .bg(shades)
        .border_1()
        .border_color(theme.rim.opacity(1.3))
        .shadow(vec![shadow(1., 2., 0., 0.32 * out), shadow(6., 20., 0., 0.36 * out)])
}

impl Island {
    /// The first row: the line that is there, and the one that rolls away.
    fn lines(
        &self,
        face: &Face,
        pose: &Pose,
        theme: &Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let shape = &pose.shape;
        let layout = self.motion.place().layout();
        let is_split = layout.head > 0.;
        let seat_left = shape_left(pose);
        // It counts up from below, and down from above.
        let last = self.last.as_ref().filter(|_| pose.roll != 1.);
        let counts_down = last.is_some_and(|last| last.cards > face.cards);
        let (going, coming) = (Turn::going(pose.roll, counts_down), Turn::coming(pose.roll, counts_down));

        // What both lines have in common stays where it is.
        let same_lead = last.is_none_or(|last| last.lead.looks_like(&face.lead));
        let same_text = last.is_none_or(|last| last.count.is_some() && last.text == face.text);
        let mut layers = [Turn::STILL.layer(), going.layer(), coming.layer()];
        let mut put = |layer: Layer, part: Option<Div>| {
            let layer = &mut layers[layer as usize];
            *layer = std::mem::replace(layer, div()).children(part);
        };
        let here = |stays: bool| if last.is_none() || stays { Layer::Still } else { Layer::Coming };
        let gone = |stays: bool| last.filter(|_| !stays);
        let mut lead = |face: &Face| {
            let lead = self.lead(face, &layout, seat_left, theme, window, cx)?;
            Some(lead.opacity(inside(seat_left + layout.lead.inset, layout.lead.side, shape)))
        };
        put(here(same_lead), lead(face));
        put(Layer::Going, gone(same_lead).and_then(&mut lead));
        // Text that stays goes from where it was to where it will be, and takes along what stands
        // around it. It makes room for a longer number, or for other words when all are centered.
        let words = Words { layout: &layout, width: pose.seat, theme };
        let still_there = last.filter(|_| same_text);
        let slid = still_there.map_or(0., |last| words.at(last) - words.at(face));
        let began = still_there.map_or(0., |last| slid - last.count_width + face.count_width);
        let (to_come, gone_by) = (1. - pose.roll, -pose.roll);
        put(here(same_text), Some(words.text(face, slid * to_come)));
        put(Layer::Going, gone(same_text).map(|last| words.text(last, 0.)));
        put(here(false), words.count(face, began * to_come));
        put(Layer::Going, last.and_then(|last| words.count(last, began * gone_by)));
        put(here(false), words.tail(face, slid * to_come));
        put(Layer::Going, last.and_then(|last| words.tail(last, slid * gone_by)));

        // Words never run under the pocket while the island changes its width. Below a camera housing
        // they have a row of their own.
        let pocket_at = pocket_left(pose, layout.pocket);
        let has_pocket = |face: &Face| face.subject != Subject::Problem;
        let ends_there = has_pocket(face) && pose.side < 0.5 && !is_split;
        let room = if ends_there { pocket_at - 6. - shape.left } else { shape.width };
        let height = shape.height.max(layout.head + layout.row);
        let [still, going_away, coming_in] = layers.map(|layer| layer.left(px(seat_left - shape.left)));
        let lines = placed(0., 0., room.max(0.), height)
            .overflow_hidden()
            .opacity(pose.words)
            .child(still)
            .children(last.map(|_| going_away))
            .children(last.map(|_| coming_in));

        // The pocket and the button only come and go with what they belong to.
        let share = |is_here: bool, was_here: Option<bool>| match (is_here, was_here) {
            (true, None | Some(true)) => 1.,
            (true, Some(false)) => coming.share,
            (false, Some(true)) => going.share,
            _ => 0.,
        };
        let pocket_share =
            share(has_pocket(face), last.map(has_pocket)) * inside(pocket_at, layout.pocket.side, shape);
        let pocket = (pocket_share > 0.).then(|| {
            let of = if has_pocket(face) { face } else { last.unwrap_or(face) };
            placed(pocket_at - shape.left, 0., layout.pocket.side, layout.band)
                .opacity(pose.words * pocket_share)
                .child(self.pocket(of, layout.pocket.side, pose, theme, cx))
        });
        let is_stack = |face: &Face| face.subject == Subject::Stack;
        let button_share = share(is_stack(face), last.map(is_stack));
        let button = (button_share > 0.).then(|| {
            let End { side, inset } = layout.button;
            let left = seat_left + pose.seat - side - inset - shape.left;
            placed(left, (layout.band - side) / 2., side, side)
                .opacity(pose.words * button_share)
                .child(end_button(theme, cx))
        });
        div().child(lines).children(pocket).children(button)
    }

    fn lead(
        &self,
        face: &Face,
        layout: &Layout,
        seat_left: f32,
        theme: &Theme,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        // Between two pixels of the screen, a small picture would be blurred.
        let scale = window.scale_factor();
        let sharp = |at: f32| (at * scale).round() / scale;
        let End { side, inset } = layout.lead;
        let side = sharp(side);
        let tile = |color: Hsla, icon: Icon| {
            row()
                .justify_center()
                .size_full()
                .rounded(px(7.))
                .bg(color.opacity(0.18))
                .text_color(color)
                .child(icon.size(px(14.)))
        };
        let picture: AnyElement = match face.lead {
            Lead::Pocket => return None,
            Lead::App(app, fallback) => app_icon(app, fallback, side, &self.model, theme, window, cx),
            Lead::Picture(clip) => thumbnail(clip, &self.model, theme, cx),
            Lead::Swatch(color) => {
                let swatch = parts::swatch(color, side - 2., false, theme);
                row().size_full().justify_center().child(swatch).into_any_element()
            }
            Lead::Secret => tile(theme.ink2, Icon::Lock).into_any_element(),
            Lead::Folder(color) => parts::folder_icon(theme.group(color), side).into_any_element(),
            Lead::Pin => tile(theme.pin, Icon::PinFilled).into_any_element(),
            Lead::Problem => tile(theme.warning, Icon::Warning).into_any_element(),
        };
        // Next to a long message, the sign stays with the first line.
        let lower = if face.lines > 1 && layout.head == 0. { 1. } else { 0. };
        let (left, top) = (sharp(seat_left + inset) - seat_left, sharp((layout.band - side) / 2. + lower));
        Some(placed(left, top, side, side).child(picture))
    }

    fn pocket(
        &self,
        face: &Face,
        width: f32,
        pose: &Pose,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut card = |holds: Holds| match holds {
            Holds::Paper => Card::Paper,
            Holds::Color(color) => Card::Color(color),
            Holds::Picture(clip) => match self.model.update(cx, |model, cx| model.preview(clip, cx)) {
                Picture::Ready(image) => Card::Picture(image),
                _ => Card::Paper,
            },
        };
        let contents = match face.subject {
            // The card that leaves is still there, one more than those that stay.
            Subject::Stack => stacked(face.cards + pose.pocket.leaps as usize),
            _ => Contents {
                cards: vec![card(self.cards.1)],
                newest: 0,
                sinking: (pose.pocket.sunk < 1.).then(|| card(self.cards.0)),
            },
        };
        let cloth = |color: Option<GroupColor>| {
            color.map_or_else(Cloth::denim, |color| Cloth::of(theme.group(color)))
        };
        let cloth = pocket::dyed(cloth(self.cloth.0), cloth(self.cloth.1), pose.pocket.dye);
        pocket::pocket(width, contents, pose.pocket, cloth, theme.pin).size_full()
    }

    /// The folders, or the way through a stack, one click away.
    fn second_row(&self, pose: &Pose, theme: &Theme, cx: &mut Context<Self>) -> Option<Div> {
        // It can be read from here on, and is gone early when the island closes.
        let share = ((pose.open - 0.35) / 0.5).clamp(0., 1.) * pose.words;
        let is_empty = self.choices.is_empty() && self.steps.is_none();
        if is_empty && !self.is_open || share <= 0. {
            return None;
        }
        let layout = self.motion.place().layout();
        let rest = layout.head + layout.open - face::CHIP - face::INSET;
        let top = rest - (1. - pose.open.min(1.)) * 10.;
        // Set for the whole width from the start, so nothing in it moves while it opens. What
        // the island is still too narrow for comes last.
        let start = shape_left(pose);
        let seen = |left: f32, width: f32| inside(start + left, width, &pose.shape);
        let chips = match &self.steps {
            Some(steps) => self.steps_row(steps, seen, theme, cx),
            None => self.folders_row(seen, theme, cx),
        };
        let row = placed(start - pose.shape.left, top, self.open_width, face::CHIP);
        Some(row.opacity(share).child(chips))
    }

    /// `seen` says how much can be seen of something, from its left edge and width.
    fn folders_row(&self, seen: impl Fn(f32, f32) -> f32, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let mut chips = row().size_full().px(px(face::INSET)).gap(px(face::CHIP_GAP));
        let mut left = face::INSET;
        for (index, choice) in self.choices.iter().enumerate() {
            let seen = seen(left, choice.width());
            chips = chips.child(self.chip(index, choice, theme, cx).opacity(seen));
            left += choice.width() + face::CHIP_GAP;
        }
        let seen = seen(self.open_width - face::INSET - face::CHIP, face::CHIP);
        chips.child(self.pin_chip(theme, cx).ml_auto().opacity(seen))
    }

    /// The one before, what comes next, and the key after every paste.
    fn steps_row(
        &self,
        steps: &Steps,
        seen: impl Fn(f32, f32) -> f32,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut chips = row().size_full().px(px(face::INSET)).gap(px(face::CHIP_GAP));
        chips = chips.child(back_chip(steps.goes_back, theme, cx));
        let mut left = face::INSET + face::CHIP + face::CHIP_GAP;
        for (place, step) in steps.next.iter().enumerate() {
            let seen = seen(left, step.width());
            chips = chips.child(step_chip(step, place == 0, theme, cx).opacity(seen));
            left += step.width() + face::CHIP_GAP;
        }
        let keys = steps.keys.iter().map(|(then, words, width)| {
            let on = steps.then == *then;
            key_chip(*then, words, *width, on, theme, cx)
        });
        let width = steps.keys_width();
        let lead = div()
            .w(px(steps.lead.1 + 2.))
            .flex_none()
            .text_size(px(face::QUIET))
            .text_color(theme.ink3)
            .child(steps.lead.0.clone());
        let seen = seen(self.open_width - face::INSET - width, width);
        let keys = row().flex_none().ml_auto().gap(px(face::KEY_GAP)).child(lead).children(keys);
        chips.child(keys.opacity(seen))
    }

    fn chip(
        &self,
        index: usize,
        choice: &Choice,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + Styled + use<> {
        let color = theme.group(choice.color);
        let label = match &choice.reason {
            Some(reason) => t!("Move to {folder}, suggested: {reason}", folder = choice.name, reason),
            None => t!("Move to {folder}", folder = choice.name),
        };
        let picked = choice.clone();
        row()
            .id(("folder", index))
            .role(Role::Button)
            .aria_label(label)
            .flex_none()
            .h(px(face::CHIP))
            .w(px(choice.width()))
            .px(px(face::CHIP_PAD))
            .gap(px(5.))
            .rounded_full()
            .border_1()
            .map(|chip| match choice.suggested {
                true => {
                    chip.border_dashed().border_color(theme.pin.opacity(0.75)).bg(theme.pin.opacity(0.09))
                }
                false => chip.border_color(theme.line).bg(theme.card),
            })
            .cursor_pointer()
            .hover(move |chip| chip.bg(color.opacity(0.26)).border_color(color.opacity(0.7)))
            .active(move |chip| chip.bg(color.opacity(0.4)))
            .on_click(cx.listener(move |this, _, _, cx| this.file(&picked, cx)))
            .child(parts::folder_icon(color, face::CHIP_ICON))
            .child(
                div()
                    .w(px(choice.name_width))
                    .truncate()
                    .text_size(px(face::CHIP_TEXT))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.ink)
                    .child(choice.name.clone()),
            )
            .children(choice.reason.clone().map(|reason| {
                div()
                    .w(px(choice.reason_width))
                    .truncate()
                    .text_size(px(face::QUIET))
                    .text_color(theme.ink3)
                    .child(reason)
            }))
    }

    fn pin_chip(&self, theme: &Theme, cx: &mut Context<Self>) -> impl IntoElement + Styled + use<> {
        let pin = theme.pin;
        row()
            .id("pin")
            .role(Role::Button)
            .aria_label(t!("Pin"))
            .flex_none()
            .justify_center()
            .size(px(face::CHIP))
            .rounded_full()
            .border_1()
            .border_color(theme.line)
            .bg(theme.card)
            .text_color(theme.ink2)
            .cursor_pointer()
            .hover(move |chip| chip.bg(pin.opacity(0.2)).border_color(pin.opacity(0.6)).text_color(pin))
            .active(move |chip| chip.bg(pin.opacity(0.32)))
            .on_click(cx.listener(|this, _, _, cx| this.pin(cx)))
            .child(Icon::Pin.size(px(16.)))
    }

    /// Notices the pointer, and clicks on the line. It is as large as the island will be, so
    /// a movement never pulls it away from under the pointer.
    fn sensor(&self, face: &Face, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let rest = self.rest_shape()?;
        let layout = self.motion.place().layout();
        let is_receipt = matches!(face.subject, Subject::Receipt(_));
        let row = if self.is_open { layout.head + layout.row } else { rest.height };
        let line = placed(0., 0., rest.width, row)
            .id("line")
            .when(is_receipt && self.is_open, |line| {
                line.role(Role::Button).aria_label(t!("Open Copyard")).cursor_pointer()
            })
            .when(face.subject == Subject::Stack, |line| {
                let End { side, inset } = layout.button;
                line.w(px(rest.width - side - inset))
            })
            .on_click(cx.listener(|this, _, _, cx| this.on_line_clicked(cx)));
        let sensor = placed(rest.left, rest.top, rest.width, rest.height)
            .id("island")
            .role(if face.subject == Subject::Problem { Role::Alert } else { Role::Status })
            .aria_label(spoken(face))
            .on_hover(cx.listener(|this, inside, _, cx| this.on_pointer(*inside, cx)))
            .child(line);
        Some(sensor)
    }
}

/// Pastes the one before once more.
fn back_chip(goes_back: bool, theme: &Theme, cx: &mut Context<Island>) -> impl IntoElement + use<> {
    let hover = theme.ink.opacity(0.14);
    let chip = row()
        .id("back")
        .role(Role::Button)
        .aria_label(t!("Paste the one before again"))
        .flex_none()
        .justify_center()
        .size(px(face::CHIP))
        .rounded_full()
        .border_1()
        .border_color(theme.line)
        .bg(theme.card)
        .text_color(theme.ink2)
        .child(Icon::ChevronLeft.size(px(16.)));
    match goes_back {
        true => chip
            .cursor_pointer()
            .hover(move |chip| chip.bg(hover))
            .on_click(cx.listener(|this, _, _, cx| this.change_stack(|stack| stack.go_back(), cx))),
        false => chip.opacity(0.4),
    }
}

/// Goes on from here. The next one stands out.
fn step_chip(
    step: &Step,
    is_next: bool,
    theme: &Theme,
    cx: &mut Context<Island>,
) -> impl IntoElement + Styled + use<> {
    let (accent, index) = (theme.accent, step.index);
    row()
        .id(("step", index))
        .role(Role::Button)
        .aria_label(t!("Go on with {clip}", clip = step.words))
        .flex_none()
        .h(px(face::CHIP))
        .w(px(step.width()))
        .px(px(face::CHIP_PAD))
        .rounded_full()
        .border_1()
        .map(|chip| match is_next {
            true => chip.border_color(accent.opacity(0.85)).bg(accent.opacity(0.3)),
            false => chip.border_color(theme.line).bg(theme.card),
        })
        .cursor_pointer()
        .hover(move |chip| chip.bg(accent.opacity(0.4)).border_color(accent))
        .on_click(cx.listener(move |this, _, _, cx| this.change_stack(|stack| stack.go_to(index), cx)))
        .child(
            div()
                .w_full()
                .truncate()
                .text_size(px(face::CHIP_TEXT))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if is_next { theme.ink } else { theme.ink2 })
                .child(step.words.clone()),
        )
}

/// A key that is pressed after every paste while it is on.
fn key_chip(
    then: Then,
    words: &SharedString,
    width: f32,
    on: bool,
    theme: &Theme,
    cx: &mut Context<Island>,
) -> impl IntoElement + use<> {
    let accent = theme.accent;
    row()
        .id(words.clone())
        .role(Role::Switch)
        .aria_label(t!("Press {key} after every paste", key = words))
        .aria_toggled(if on { Toggled::True } else { Toggled::False })
        .flex_none()
        .justify_center()
        .h(px(24.))
        .w(px(width))
        .rounded(px(7.))
        .border_1()
        .border_b_2()
        .text_size(px(face::CHIP_TEXT))
        .font_weight(FontWeight::MEDIUM)
        .map(|key| match on {
            true => key.border_color(accent).bg(accent).text_color(white()),
            false => key.border_color(theme.line).bg(theme.card).text_color(theme.ink2),
        })
        .cursor_pointer()
        .hover(move |key| key.border_color(accent))
        .on_click(cx.listener(move |this, _, _, cx| this.choose_key(then, cx)))
        .child(words.clone())
}

/// What a screen reader says.
fn spoken(face: &Face) -> SharedString {
    let count = face.count.as_ref().map(|count| format!("{count} ")).unwrap_or_default();
    match &face.tail {
        Tail::Nothing => format!("{count}{}", face.text.text).into(),
        Tail::Words(tail) | Tail::Folder(tail, _) | Tail::Question(tail, _) => {
            format!("{count}{}, {tail}", face.text.text).into()
        }
    }
}

/// How something stands while one line takes the place of another.
#[derive(Clone, Copy)]
struct Turn {
    down: f32,
    share: f32,
}

/// The places in [`Island::lines`] where the parts of a line go.
#[derive(Clone, Copy)]
enum Layer {
    Still,
    Going,
    Coming,
}

impl Turn {
    const STILL: Turn = Turn { down: 0., share: 1. };

    fn going(roll: f32, downwards: bool) -> Turn {
        let down = if downwards { ROLL * roll } else { -ROLL * roll };
        Turn { down, share: (1. - roll / 0.45).clamp(0., 1.) }
    }

    fn coming(roll: f32, downwards: bool) -> Turn {
        let left = ROLL * (1. - roll);
        let share = ((roll - ROLLS_OVER) / (0.8 - ROLLS_OVER)).clamp(0., 1.);
        Turn { down: if downwards { -left } else { left }, share }
    }

    fn layer(self) -> Div {
        div().absolute().top(px(self.down)).size_full().opacity(self.share)
    }
}

/// Puts the words of a line to their places, or a little beside them while they are on their way.
struct Words<'a> {
    layout: &'a Layout,
    /// The width of the island they are set for.
    width: f32,
    theme: &'a Theme,
}

impl Words<'_> {
    /// Where the text of a line begins.
    fn at(&self, face: &Face) -> f32 {
        face.text_at(self.layout, self.width)
    }

    /// A part of a line, in the height of the row and as wide as its words.
    fn part(&self, left: f32, width: f32, height: f32) -> Div {
        let part = placed(left, self.layout.head, width, height);
        part.flex().items_center().line_height(px(face::LINE))
    }

    /// The number that stands before the text.
    fn count(&self, face: &Face, beside: f32) -> Option<Div> {
        let count = face.count.clone()?;
        let left = self.at(face) - face.count_width + beside;
        let count = self
            .part(left, face.count_width, self.layout.words)
            .text_size(px(face::TEXT))
            .font_weight(FontWeight::MEDIUM)
            .text_color(self.theme.ink)
            .child(count);
        Some(count)
    }

    fn text(&self, face: &Face, beside: f32) -> Div {
        let words = match face.lines {
            1 => div().truncate().child(parts::styled(&face.text, false, self.theme)),
            lines => div().line_clamp(lines).text_ellipsis().child(face.text.text.clone()),
        };
        let height = self.layout.words + (face.lines - 1) as f32 * face::LINE;
        self.part(self.at(face) + beside, face.text_shown(self.layout), height)
            .text_size(px(if face.code { face::CODE } else { face::TEXT }))
            .font_weight(FontWeight::MEDIUM)
            .text_color(self.theme.ink)
            .when(face.code, |words| words.font_family(MONO))
            .when(self.layout.head > 0., |words| words.text_center())
            .child(words.w_full())
    }

    /// The quiet words, or the folder, after the text.
    fn tail(&self, face: &Face, beside: f32) -> Option<Div> {
        let theme = self.theme;
        let left = self.at(face) + face.text_shown(self.layout) + face::TAIL_GAP + beside;
        let tail = self.part(left, face.tail_width, self.layout.words).text_size(px(face::QUIET));
        let words = |words: &SharedString| div().min_w_0().truncate().child(words.clone());
        match &face.tail {
            Tail::Nothing => None,
            Tail::Words(text) => Some(tail.text_color(theme.ink3).child(words(text))),
            Tail::Folder(name, color) => {
                let icon = parts::folder_icon(theme.group(*color), 14.);
                Some(tail.gap(px(5.)).text_color(theme.ink2).child(icon).child(words(name)))
            }
            Tail::Question(name, color) => {
                let icon = parts::folder_icon(theme.group(*color), 14.);
                // Stitched on loosely, as every suggestion is.
                let patch = row()
                    .w_full()
                    .h(px(if self.layout.head > 0. { 20. } else { 22. }))
                    .px(px(face::QUESTION_PAD))
                    .gap(px(5.))
                    .rounded_full()
                    .border_1()
                    .border_dashed()
                    .border_color(theme.pin.opacity(0.75))
                    .bg(theme.pin.opacity(0.09));
                Some(tail.text_color(theme.ink).child(patch.child(icon).child(words(name))))
            }
        }
    }
}

/// Where the words begin. The island is narrower than they need while it comes in.
fn shape_left(pose: &Pose) -> f32 {
    pose.shape.left + (pose.shape.width - pose.seat) / 2.
}

fn pocket_left(pose: &Pose, pocket: End) -> f32 {
    let left = shape_left(pose);
    let right_end = left + pose.seat - pocket.inset - pocket.side;
    let left_end = left + pocket.inset;
    right_end + (left_end - right_end) * pose.side
}

/// How much of something at the end of the island can be seen. While the island is still too
/// narrow for it, its round end would cut it in two.
fn inside(left: f32, width: f32, shape: &Shape) -> f32 {
    let distance = (left - shape.left).min(shape.right() - left - width);
    ((distance + 1.) / 6.).clamp(0., 1.)
}

/// The cards of the logo, one after another. The fourth and later ones look like the first.
pub(super) fn stacked(count: usize) -> Contents {
    let (cards, newest) = match count {
        0 => (Vec::new(), 0),
        1 => (vec![Card::Paper], 0),
        2 => (vec![Card::Amber, Card::Paper], 0),
        3 => (vec![Card::Amber, Card::Coral, Card::Paper], 1),
        _ => (vec![Card::Amber, Card::Coral, Card::Paper, Card::Paper], 3),
    };
    Contents { cards, newest, sinking: None }
}

fn end_button(theme: &Theme, cx: &mut Context<Island>) -> impl IntoElement {
    let (hover, pressed) = (theme.chip, theme.card_hover);
    let ink = theme.ink;
    row()
        .id("end")
        .role(Role::Button)
        .aria_label(t!("End the stack"))
        .justify_center()
        .size_full()
        .rounded_full()
        .text_color(theme.ink3)
        .cursor_pointer()
        .hover(move |button| button.bg(hover).text_color(ink))
        .active(move |button| button.bg(pressed))
        .on_click(cx.listener(|this, _, _, cx| this.end_stack(cx)))
        .child(Icon::DismissSmall.size(px(14.)))
}

fn app_icon(
    app: Option<AppId>,
    fallback: Icon,
    side: f32,
    model: &Entity<Model>,
    theme: &Theme,
    window: &Window,
    cx: &mut App,
) -> AnyElement {
    let pixels = (side * window.scale_factor()).round() as u32;
    match app.and_then(|app| model.update(cx, |model, cx| model.icon(app, pixels, cx))) {
        Some(icon) => img(icon).size_full().into_any_element(),
        None => row()
            .justify_center()
            .size_full()
            .rounded(px(7.))
            .bg(theme.field)
            .text_color(theme.ink2)
            .child(fallback.size(px(14.)))
            .into_any_element(),
    }
}

fn thumbnail(clip: ClipId, model: &Entity<Model>, theme: &Theme, cx: &mut App) -> AnyElement {
    let frame = row().justify_center().size_full().rounded(px(6.)).bg(theme.field);
    match model.update(cx, |model, cx| model.preview(clip, cx)) {
        Picture::Ready(image) => {
            let image = img(image).size_full().object_fit(ObjectFit::Cover).rounded(px(6.));
            frame.border_1().border_color(white().opacity(0.16)).child(image)
        }
        Picture::Loading => frame,
        Picture::Missing => frame.text_color(theme.ink2).child(Icon::Image.size(px(14.))),
    }
    .into_any_element()
}
