//! The bar next to the selection, its size, and the magnifier next to the pointer.

use std::{sync::Arc, time::Instant};

use copyard_core::{lang, mark, t};
use copyard_platform::ocr;
use gpui::{
    AnyElement, App, Bounds, Context, Corners, Div, FontWeight, Hsla, InteractiveElement, IntoElement,
    ParentElement, RenderImage, SharedString, StatefulInteractiveElement, Styled, Window, canvas, div,
    prelude::FluentBuilder, px, transparent_black,
};

use super::{
    frozen::hex,
    geometry::{Area, Side, place_bar, place_beside, place_label},
    keys, loupe,
    paint::on_window,
    style::{INKS, Size, Tool},
    view::{Event, Goal, Overlay, progress},
};
use crate::{
    theme::Theme,
    ui::{Icon, Tooltip, column, key_caps, row, shortcut_label},
};

/// All measures of the bar, in points. It has a fixed size, so its place is known before it
/// is drawn.
const HEIGHT: f32 = 42.;
const PADDING: f32 = 4.;
const BUTTON: f32 = 34.;
const GAP: f32 = 2.;
const DIVIDER: f32 = 11.;
const MAIN: f32 = 88.;
/// The second row with colours and sizes.
const STYLES: f32 = 38.;
const STYLE: f32 = STYLES - 2. * PADDING;
const STYLES_WIDTH: f32 = (INKS.len() + Size::ALL.len()) as f32 * (STYLE + GAP) + DIVIDER + 2. * PADDING;
const BETWEEN: f32 = 8.;
/// The distance between the bar and the selection.
const AWAY: f32 = 12.;

/// How long the bar needs to rise, and how far it comes from.
const RISE: f32 = 0.14;
const RISE_FROM: f32 = 10.;

/// What a button of the bar shows.
struct Face {
    icon: Icon,
    label: &'static str,
    keys: &'static str,
    /// Only tools can be active.
    is_active: Option<bool>,
    is_enabled: bool,
}

impl Face {
    fn new(icon: Icon, label: &'static str, keys: &'static str) -> Face {
        Face { icon, label, keys, is_active: None, is_enabled: true }
    }

    fn active(self, is_active: bool) -> Face {
        Face { is_active: Some(is_active), ..self }
    }

    fn enabled(self, is_enabled: bool) -> Face {
        Face { is_enabled, ..self }
    }
}

/// How wide the first row is.
fn width() -> f32 {
    // Tools with the pointer in front, both arrows, and close, keep, save and maybe words.
    let buttons = Tool::ALL.len() + 1 + 2 + 3 + usize::from(ocr::is_available());
    buttons as f32 * (BUTTON + GAP) + 2. * (DIVIDER + GAP) + MAIN + 2. * PADDING
}

impl Overlay {
    /// Where the bar with both of its rows is, seen from the selection.
    fn bar_place(&self) -> Option<(Area, Side)> {
        let selection = self.stage.selection().filter(|_| self.has_bar())?;
        let pixels = |points: f32| (points * self.stage.scale).ceil() as i32;
        let height = pixels(HEIGHT + BETWEEN + STYLES);
        Some(place_bar(selection, pixels(width()), height, pixels(AWAY), self.stage.screen))
    }

    pub(super) fn bar(
        &mut self,
        theme: Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (place, side) = self.bar_place()?;
        let scale = self.stage.scale;
        let pixels = |points: f32| (points * scale).ceil() as i32;
        let since = self.bar_at.unwrap_or_else(Instant::now);
        let part = if cx.reduce_motion() { 1. } else { progress(since, RISE) };
        if part < 1. {
            window.request_animation_frame();
        }
        let bounds = on_window(place, scale);
        // It comes out of the selection.
        let from = match side {
            Side::Below => -RISE_FROM,
            _ => RISE_FROM,
        };
        // The tools are always next to the selection.
        let tools_first = matches!(side, Side::Below | Side::Beside);
        let (tools_top, styles_top) =
            if tools_first { (0., HEIGHT + BETWEEN) } else { (STYLES + BETWEEN, 0.) };
        let glass = |this: &mut Overlay, top: f32, width: f32, height: f32| {
            let pane = Area::new(place.x, place.y + pixels(top), pixels(width), pixels(height));
            // Without glass the pane covers everything anyway.
            (theme.surface.a < 1.).then(|| this.glass_behind(pane, theme.dark)).flatten()
        };
        let behind_tools = glass(self, tools_top, width(), HEIGHT);
        let behind_styles = self.styled().and_then(|_| glass(self, styles_top, STYLES_WIDTH, STYLES));
        let tools = self.tools(behind_tools, theme, cx);
        let styles = self.styles(behind_styles, theme, cx);
        let rise = |top: f32| bounds.origin.y + px(top + from * (1. - part));
        let place_row = |row: gpui::Stateful<Div>, top: f32| {
            row.absolute().left(bounds.origin.x).top(rise(top)).opacity(part)
        };
        let rows = [Some(place_row(tools, tools_top)), styles.map(|styles| place_row(styles, styles_top))];
        Some(div().absolute().size_full().children(rows.into_iter().flatten()).into_any_element())
    }

    fn tools(
        &self,
        glass: Option<Arc<RenderImage>>,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let style = self.stage.style();
        let face = Face::new(Icon::Cursor, mark!("Move"), "v").active(style.tool.is_none());
        let mut bar = capsule(theme, HEIGHT, glass)
            .id("tools")
            .role(gpui::Role::Toolbar)
            .aria_label(t!("Drawing"))
            .w(px(width()))
            .child(
                self.button(face, theme, cx, |this, _, cx| this.change(cx, |stage| stage.pick_tool(None))),
            );
        for tool in Tool::ALL {
            let face = Face::new(tool.icon(), tool.label(), tool.key()).active(style.tool == Some(tool));
            let press = move |this: &mut Overlay, _: &mut Window, cx: &mut Context<Overlay>| {
                this.change(cx, |stage| stage.pick_tool(Some(tool)));
            };
            bar = bar.child(self.button(face, theme, cx, press));
        }
        let undo = Face::new(Icon::Undo, mark!("Undo"), "secondary-z").enabled(self.stage.can_undo());
        let redo = Face::new(Icon::Redo, mark!("Redo"), "secondary-y").enabled(self.stage.can_redo());
        let close = Face::new(Icon::Dismiss, mark!("Close"), "escape");
        let words = Face::new(Icon::ScanText, mark!("Copy words"), "secondary-t");
        let keep = Face::new(Icon::OnScreen, mark!("Keep on screen"), "secondary-p");
        let save = Face::new(Icon::Save, mark!("Save as file"), "secondary-s");
        bar.child(divider(theme))
            .child(self.button(undo, theme, cx, |this, _, cx| this.change(cx, |stage| stage.undo())))
            .child(self.button(redo, theme, cx, |this, _, cx| this.change(cx, |stage| stage.redo())))
            .child(divider(theme))
            .child(self.button(close, theme, cx, |_, _, cx| cx.emit(Event::Closed)))
            .children(ocr::is_available().then(|| {
                self.button(words, theme, cx, |this, window, cx| this.deliver(Goal::Words, window, cx))
            }))
            .child(self.button(keep, theme, cx, |this, window, cx| this.deliver(Goal::Keep, window, cx)))
            .child(self.button(save, theme, cx, |this, window, cx| this.deliver(Goal::Save, window, cx)))
            .child(self.main_button(theme, cx))
    }

    /// A round button with an icon.
    fn button(
        &self,
        face: Face,
        theme: Theme,
        cx: &mut Context<Self>,
        press: impl Fn(&mut Overlay, &mut Window, &mut Context<Overlay>) + Clone + 'static,
    ) -> AnyElement {
        let Face { icon, label, keys, is_active: active, is_enabled } = face;
        let is_active = active == Some(true);
        let color = if is_active { theme.on_accent } else { theme.ink2 };
        let button = row()
            .id(label)
            .role(gpui::Role::Button)
            .aria_label(lang::text(label))
            .flex_none()
            .justify_center()
            .size(px(BUTTON))
            .rounded_full()
            .text_color(color)
            .when_some(active, |button, active| button.aria_toggled(active.into()))
            .when(is_active, |button| button.bg(theme.accent))
            .tooltip(Tooltip::build(lang::text(label), keys))
            .child(icon.size(px(18.)));
        if !is_enabled {
            return button.opacity(0.35).into_any_element();
        }
        self.pressable(button, theme, cx, press)
            .when(!is_active, |button| {
                button
                    .hover(|style| style.bg(theme.field).text_color(theme.ink))
                    .active(|style| style.bg(theme.line_strong))
            })
            .into_any_element()
    }

    /// Makes something work with the pointer and with the keyboard.
    fn pressable(
        &self,
        button: gpui::Stateful<Div>,
        theme: Theme,
        cx: &mut Context<Self>,
        press: impl Fn(&mut Overlay, &mut Window, &mut Context<Overlay>) + Clone + 'static,
    ) -> gpui::Stateful<Div> {
        let by_key = press.clone();
        button
            .cursor_pointer()
            .key_context(keys::BUTTON)
            .focusable()
            .tab_stop(true)
            .border_2()
            .border_color(gpui::transparent_black())
            .focus_visible(|style| style.border_color(theme.accent_ink))
            .on_action(cx.listener(move |this, _: &keys::PressButton, window, cx| by_key(this, window, cx)))
            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                cx.stop_propagation();
                // With the pointer the keys stay with the picture: Enter copies it.
                if !event.is_keyboard() {
                    window.focus(&this.focus, cx);
                }
                press(this, window, cx);
            }))
    }

    fn main_button(&self, theme: Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let button = row()
            .id("copy")
            .role(gpui::Role::Button)
            .aria_label(t!("Copy"))
            .flex_none()
            .justify_center()
            .gap(px(7.))
            .w(px(MAIN))
            .h(px(BUTTON))
            .rounded_full()
            .bg(theme.accent)
            .text_size(px(13.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.on_accent)
            .child(t!("Copy"))
            .child(div().text_size(px(12.)).opacity(0.8).child(shortcut_label("enter")));
        self.pressable(button, theme, cx, |this, window, cx| this.deliver(Goal::Copy, window, cx))
            .hover(|style| style.bg(theme.accent.opacity(0.88)))
            .active(|style| style.opacity(0.8))
    }

    /// What colours and sizes are for right now: the chosen mark, or the next one.
    fn styled(&self) -> Option<Tool> {
        let chosen = self.stage.chosen().map(|mark| mark.tool);
        chosen.or(self.stage.style().tool).filter(|tool| tool.has_ink())
    }

    /// Colours and sizes, while there is something to use them for.
    fn styles(
        &self,
        glass: Option<Arc<RenderImage>>,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<Div>> {
        let tool = self.styled()?;
        let style = self.stage.style();
        let (ink, size) = self.stage.chosen().map_or((style.ink, style.size), |mark| (mark.ink, mark.size));
        let mut bar = capsule(theme, STYLES, glass)
            .id("styles")
            .role(gpui::Role::Toolbar)
            .aria_label(t!("Colour and size"))
            .w(px(STYLES_WIDTH));
        for (index, option) in INKS.into_iter().enumerate() {
            let dot = row()
                .id(option.name)
                .role(gpui::Role::RadioButton)
                .aria_label(lang::text(option.name))
                .aria_toggled((index == ink).into())
                .flex_none()
                .justify_center()
                .size(px(STYLE))
                .rounded_full()
                .tooltip(Tooltip::build(lang::text(option.name), keys::INK_KEYS[index]))
                .child(swatch(option.color().into(), index == ink, theme));
            bar = bar.child(
                self.pressable(dot, theme, cx, move |this, _, cx| {
                    this.change(cx, |stage| stage.pick_ink(index))
                })
                .hover(|style| style.bg(theme.field)),
            );
        }
        bar = bar.child(divider(theme));
        for option in Size::ALL {
            let is_chosen = option == size;
            let place = option as usize;
            let sample = if tool == Tool::Text {
                div()
                    .text_size(px([11., 14., 18.][place]))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("A")
                    .into_any_element()
            } else {
                div().size(px([5., 9., 14.][place])).rounded_full().bg(theme.ink).into_any_element()
            };
            let button = row()
                .id(option.label())
                .role(gpui::Role::RadioButton)
                .aria_label(lang::text(option.label()))
                .aria_toggled(is_chosen.into())
                .flex_none()
                .justify_center()
                .size(px(STYLE))
                .rounded_full()
                .text_color(theme.ink)
                .when(is_chosen, |button| button.bg(theme.chip).shadow_sm())
                .tooltip(Tooltip::build(lang::text(option.label()), ""))
                .child(sample);
            bar = bar.child(
                self.pressable(button, theme, cx, move |this, _, cx| {
                    this.change(cx, |stage| stage.pick_size(option))
                })
                .when(!is_chosen, |button| button.hover(|style| style.bg(theme.field))),
            );
        }
        Some(bar)
    }

    /// How large the bright part is, in pixels.
    pub(super) fn size_label(&self, theme: Theme) -> Option<AnyElement> {
        let area = self.stage.bright()?;
        let text = format!("{} \u{d7} {}", area.width, area.height);
        // Every digit is as wide as the others, so the label does not twitch.
        let (width, height) = (text.chars().count() as f32 * 7.4 + 18., 24.);
        let scale = self.stage.scale;
        let pixels = |points: f32| (points * scale).round() as i32;
        let bar = self.bar_place().map(|(place, _)| place);
        let place = place_label(area, pixels(width), pixels(height), pixels(8.), self.stage.screen, bar);
        let bounds = on_window(place, scale);
        Some(
            label(theme)
                .absolute()
                .left(bounds.origin.x)
                .top(bounds.origin.y)
                .w(bounds.size.width)
                .h(bounds.size.height)
                .justify_center()
                .child(text)
                .into_any_element(),
        )
    }

    /// The enlarged pixels with their place and colour.
    pub(super) fn magnifier(&mut self, theme: Theme, window: &mut Window) -> Option<AnyElement> {
        let (spot, image) = self.magnified(window)?;
        let frozen = self.frozen.as_ref()?;
        let scale = self.stage.scale;
        let side = (loupe::CELLS * loupe::cell(scale)) as f32 / scale;
        let (width, height) = (side.max(132.), side + 58.);
        let pixels = |points: f32| (points * scale).round() as i32;
        let place = place_beside(spot, pixels(width), pixels(height), pixels(18.), self.stage.screen);
        let bounds = on_window(place, scale);
        let color = frozen.color(spot.x as i32, spot.y as i32);
        let sample = gpui::rgb(u32::from_be_bytes([0, color[0], color[1], color[2]]));
        Some(
            column()
                .absolute()
                .left(bounds.origin.x)
                .top(bounds.origin.y)
                .w(bounds.size.width)
                .items_center()
                .gap(px(8.))
                .child(lens(image, side, scale, theme))
                .child(
                    column()
                        .items_center()
                        .px(px(10.))
                        .py(px(5.))
                        .rounded(px(12.))
                        .bg(theme.popover)
                        .border_1()
                        .border_color(theme.line)
                        .shadow_md()
                        .text_size(px(12.))
                        .child(
                            row()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .size(px(11.))
                                        .rounded(px(3.))
                                        .bg(sample)
                                        .border_1()
                                        .border_color(theme.line_strong),
                                )
                                .child(div().font_weight(FontWeight::MEDIUM).child(hex(color)))
                                .children(key_caps("c").into_iter().map(|cap| key(cap, theme))),
                        )
                        .child(
                            div()
                                .text_color(theme.ink3)
                                .child(format!("{}, {}", spot.x as i32, spot.y as i32)),
                        ),
                )
                .into_any_element(),
        )
    }
}

/// A pane with round ends. The glass is what shines through it.
fn capsule(theme: Theme, height: f32, glass: Option<Arc<RenderImage>>) -> Div {
    let round = px(height / 2.);
    let glass = glass.map(|image| {
        canvas(|_, _, _| (), move |bounds, _, window, _| show(image, bounds, window))
            .absolute()
            .inset_0()
            .size_full()
    });
    row()
        .flex_none()
        .occlude()
        .h(px(height))
        .px(px(PADDING))
        .gap(px(GAP))
        .rounded(round)
        .shadow_lg()
        .children(glass)
        .child(div().absolute().inset_0().rounded(round).bg(theme.surface).border_1().border_color(theme.rim))
}

/// Draws a picture with ends as round as they can be.
fn show(image: Arc<RenderImage>, bounds: Bounds<gpui::Pixels>, window: &mut Window) {
    let round = Corners::all(bounds.size.width.min(bounds.size.height) / 2.);
    if let Err(error) = window.paint_image(bounds, bounds, round, image, 0, false) {
        log::error!("a picture could not be drawn: {error}");
    }
}

pub(super) fn label(theme: Theme) -> Div {
    row()
        .flex_none()
        .rounded(px(12.))
        .bg(theme.popover)
        .border_1()
        .border_color(theme.line)
        .shadow_md()
        .text_size(px(12.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.ink)
}

fn divider(theme: Theme) -> Div {
    row().flex_none().justify_center().w(px(DIVIDER)).child(div().w(px(1.)).h(px(18.)).bg(theme.line_strong))
}

/// A colour to choose. The chosen one has a ring with a gap around it.
fn swatch(color: Hsla, is_chosen: bool, theme: Theme) -> Div {
    let (side, ring) = if is_chosen { (14., theme.accent_ink) } else { (17., transparent_black()) };
    row().justify_center().size(px(22.)).rounded_full().border_2().border_color(ring).child(
        div().flex_none().size(px(side)).rounded_full().bg(color).border_1().border_color(theme.line_strong),
    )
}

fn key(name: SharedString, theme: Theme) -> Div {
    row()
        .justify_center()
        .min_w(px(16.))
        .h(px(16.))
        .px(px(4.))
        .rounded(px(4.))
        .bg(theme.field)
        .text_size(px(10.5))
        .text_color(theme.ink2)
        .child(name)
}

/// The round glass of the magnifier. A cross leads to the pixel below the pointer.
fn lens(image: Arc<RenderImage>, side: f32, scale: f32, theme: Theme) -> impl IntoElement {
    let cell = loupe::cell(scale) as f32 / scale;
    let middle = (loupe::CELLS / 2) as f32 * cell;
    let ring = |by: f32| div().absolute().inset(px(by)).rounded_full().border_1();
    let band = || div().absolute().bg(theme.accent.opacity(0.28));
    // From the rim to the middle pixel, which stays as it is.
    let bands = [(0., middle), (middle + cell, middle)].into_iter().flat_map(|(start, length)| {
        [
            band().left(px(start)).top(px(middle)).w(px(length)).h(px(cell)),
            band().top(px(start)).left(px(middle)).h(px(length)).w(px(cell)),
        ]
    });
    let mark = |by: f32, color: Hsla| {
        div()
            .absolute()
            .left(px(middle - by))
            .top(px(middle - by))
            .size(px(cell + 2. * by))
            .border_1()
            .border_color(color)
    };
    div()
        .relative()
        .flex_none()
        .size(px(side))
        .rounded_full()
        .shadow_lg()
        .child(
            canvas(|_, _, _| (), move |bounds, _, window, _: &mut App| show(image, bounds, window))
                .size_full(),
        )
        .children(bands)
        .child(mark(2., gpui::black().opacity(0.6)))
        .child(mark(1., gpui::white()))
        .child(ring(-1.).border_color(gpui::black().opacity(0.35)))
        .child(ring(0.).border_2().border_color(gpui::white()))
}
