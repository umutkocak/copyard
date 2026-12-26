//! One frozen screen. Shows the picture, passes everything the user does on to the stage,
//! and places the bar, the labels and the magnifier around the selection.

use std::{rc::Rc, sync::Arc, time::Instant};

use copyard_platform::{
    ocr,
    screen::{AppWindow, Screen},
    window::Frame,
};
use gpui::{
    App, Context, CursorStyle, DispatchPhase, ElementInputHandler, Entity, EventEmitter, FocusHandle,
    Focusable, HitboxBehavior, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, ParentElement, Render, RenderImage, ScrollEvent, SharedString, Styled, Subscription,
    SvgRenderer, Window, canvas, div, point, px, rgba,
};

use super::{
    blur,
    drawing::Mark,
    flatten::Order,
    frozen::Frozen,
    geometry::{Area, Spot},
    glass, keys, loupe, marker, outline,
    paint::{Drawn, Scene},
    pictures::Pictures,
    reading::Reading,
    stage::{Outcome, Stage},
    stamp::{self, Stamp},
    style::{INKS, LastStyle, Size, Tool},
};
use crate::{
    model::Model,
    request::Purpose,
    theme::{ActiveTheme, Theme},
    ui::{FONT, motion::now},
};

/// How long the shade needs to appear, and the bright part to slide to another window.
const SHADE: f32 = 0.09;
const GLIDE: f32 = 0.12;

/// What the user wants with the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    Copy,
    Save,
    Words,
    /// It stays where it is, above all windows.
    Keep,
}

/// What an overlay tells the session it belongs to.
#[derive(Clone, Copy, Debug)]
pub enum Event {
    /// Something is chosen here, so nothing stays chosen on the other screens.
    Claimed,
    /// The pointer came to this screen, or moves on it while the keyboard is elsewhere.
    Entered,
    /// Another window has the keyboard now.
    Left,
    /// Done or given up.
    Closed,
}

pub struct Overlay {
    pub(super) model: Entity<Model>,
    pub(super) purpose: Purpose,
    pub(super) focus: FocusHandle,
    screen: Screen,
    pub(super) frozen: Option<Frozen>,
    windows: Vec<AppWindow>,
    pub(super) stage: Stage,
    /// Where the pointer is, unless it is on another screen or over the bar.
    pointer: Option<Spot>,
    /// Whether the other screens know that the pointer is here.
    has_pointer: bool,
    renderer: SvgRenderer,
    stamps: Pictures<StampKey>,
    blurred: Pictures<Area>,
    marked: Pictures<marker::Key>,
    glass: Pictures<(Area, bool)>,
    loupe: Option<((i32, i32), Arc<RenderImage>)>,
    shown_at: Option<Instant>,
    /// When the bar got its place.
    pub(super) bar_at: Option<Instant>,
    glide: Option<Glide>,
    pub(super) reading: Option<Reading>,
    pub(super) message: Option<SharedString>,
    /// The selection is on its way, and nothing more can happen here.
    pub(super) is_done: bool,
    last_place: Option<[f32; 4]>,
    _subscriptions: [Subscription; 2],
}

/// Everything that makes a difference for the picture of a text or a number.
#[derive(Clone, Debug, PartialEq)]
struct StampKey {
    tool: Tool,
    text: String,
    number: usize,
    ink: usize,
    size: Size,
}

/// The bright part on its way from one window to another.
struct Glide {
    from: [f32; 4],
    start: Instant,
}

impl EventEmitter<Event> for Overlay {}

impl Focusable for Overlay {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Overlay {
    pub fn new(
        model: Entity<Model>,
        purpose: Purpose,
        screen: Screen,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Overlay {
        let renderer = cx.svg_renderer();
        let stage = stage(&screen, Vec::new(), &renderer, cx);
        // Alt+F4 ends the screenshot on all screens, so one window never goes alone. It stays
        // until it has answered the system.
        let view = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            let view = view.clone();
            cx.spawn(async move |cx| view.update(cx, |_, cx| cx.emit(Event::Closed))).detach();
            false
        });
        Overlay {
            model,
            purpose,
            focus: cx.focus_handle(),
            screen,
            frozen: None,
            windows: Vec::new(),
            stage,
            pointer: None,
            has_pointer: false,
            renderer,
            stamps: Pictures::default(),
            blurred: Pictures::default(),
            marked: Pictures::default(),
            glass: Pictures::default(),
            loupe: None,
            shown_at: None,
            bar_at: None,
            glide: None,
            reading: None,
            message: None,
            is_done: false,
            last_place: None,
            _subscriptions: [
                // A button of the bar can go away while it has the keyboard.
                cx.on_focus_lost(window, |view, window, cx| window.focus(&view.focus, cx)),
                cx.observe_window_activation(window, |_, window, cx| {
                    if !window.is_window_active() {
                        cx.emit(Event::Left);
                    }
                }),
            ],
        }
    }

    /// Takes the picture of the screen and the windows on it, from front to back.
    pub fn freeze(
        &mut self,
        frozen: Frozen,
        windows: &[AppWindow],
        pointer: Option<(i32, i32)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let frame = self.screen.frame;
        let (windows, areas) = windows
            .iter()
            .filter_map(|window| Some((*window, Area::of_window(window.frame, frame)?)))
            .unzip::<_, _, Vec<_>, Vec<_>>();
        self.windows = windows;
        self.screen.scale = window.scale_factor();
        self.stage = stage(&self.screen, areas, &self.renderer, cx);
        self.pointer = pointer
            .map(|(x, y)| point((x - frame.x) as f32, (y - frame.y) as f32))
            .filter(|spot| frozen.area().contains(*spot));
        self.stage.hover(self.pointer);
        self.frozen = Some(frozen);
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Where a part of this screen is on the whole desktop.
    pub(super) fn on_desktop(&self, area: Area) -> Frame {
        let Frame { x, y, .. } = self.screen.frame;
        Frame { x: x + area.x, y: y + area.y, width: area.width, height: area.height }
    }

    /// The window that was taken exactly as it is.
    pub fn taken_window(&self) -> Option<AppWindow> {
        self.stage.taken().and_then(|index| self.windows.get(index)).copied()
    }

    /// Something was chosen on another screen.
    pub fn give_way(&mut self, cx: &mut Context<Self>) {
        while self.stage.selection().is_some() && self.stage.back() {}
        self.forget_pointer(cx);
        self.settle(cx);
    }

    /// The pointer went to another screen, which the system does not tell this window.
    pub fn forget_pointer(&mut self, cx: &mut Context<Self>) {
        self.has_pointer = false;
        let was_shown = self.pointer.take().is_some();
        if self.stage.hover(None) || was_shown {
            self.glide = None;
            self.settle(cx);
        }
    }

    /// Whether the user chose a part of this screen, or is about to.
    pub fn is_chosen(&self) -> bool {
        self.stage.selection().is_some() || self.stage.is_pressed()
    }

    /// Frees everything the graphics card holds for this screen.
    pub fn empty(&mut self, window: &mut Window) {
        self.reading = None;
        let mut images: Vec<Arc<RenderImage>> = Vec::new();
        images.extend(self.frozen.take().map(|frozen| frozen.image().clone()));
        images.extend(self.loupe.take().map(|(_, image)| image));
        // The first sweep starts to count, the second one hands everything out.
        for _ in 0..2 {
            images.extend(self.sweep());
        }
        drop_images(images, window);
    }

    /// Hands out all pictures that nothing on the screen needs any more.
    fn sweep(&mut self) -> Vec<Arc<RenderImage>> {
        let mut unused = self.stamps.sweep();
        unused.extend(self.blurred.sweep());
        unused.extend(self.marked.sweep());
        unused.extend(self.glass.sweep());
        unused
    }

    // The pointer

    fn spot(&self, position: gpui::Point<gpui::Pixels>, window: &Window) -> Spot {
        let scale = window.scale_factor();
        // Rounded, because a position in points does not always lead back to the exact pixel.
        point((f32::from(position.x) * scale).round(), (f32::from(position.y) * scale).round())
    }

    pub fn pointer_pressed(
        &mut self,
        spot: Spot,
        clicks: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.reading.is_some() {
            return;
        }
        window.focus(&self.focus, cx);
        if self.stage.selection().is_none() {
            cx.emit(Event::Claimed);
        }
        self.message = None;
        self.stage.press(spot, clicks);
        self.settle(cx);
    }

    /// `over` says whether the pointer is over the screen itself and not over the bar.
    pub fn pointer_moved(&mut self, spot: Spot, over: bool, straight: bool, cx: &mut Context<Self>) {
        let before = (self.pointer, self.stage.bright());
        self.pointer = Some(spot).filter(|spot| over && self.stage.screen.contains(*spot));
        if self.stage.is_pressed() {
            self.stage.pull(spot, straight);
        } else if self.stage.hover(self.pointer) {
            self.slide_from(before.1);
        }
        // With a selection the pointer changes nothing but its own shape.
        if self.stage.is_pressed() || self.stage.selection().is_none() || before.0 != self.pointer {
            self.settle(cx);
        }
    }

    pub fn pointer_released(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let outcome = self.stage.release();
        if outcome == Some(Outcome::Chosen) {
            self.chosen(window, cx);
        }
        self.settle(cx);
    }

    /// A part of the screen has just been chosen.
    fn chosen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(Event::Claimed);
        if self.purpose == Purpose::Words {
            self.deliver(Goal::Words, window, cx);
        }
    }

    /// Remembers where the bright part was, so it can slide from there.
    fn slide_from(&mut self, before: Option<Area>) {
        self.glide = before
            .zip(self.stage.bright())
            .filter(|(from, to)| from != to)
            .map(|(from, _)| Glide { from: self.last_place.unwrap_or_else(|| corners(from)), start: now() });
    }

    /// After every change: keeps the style for the next time and gives the bar a new start
    /// when it was away.
    pub(super) fn settle(&mut self, cx: &mut Context<Self>) {
        let style = self.stage.style();
        if cx.try_global::<LastStyle>().is_none_or(|last| last.0 != style) {
            cx.set_global(LastStyle(style));
        }
        match self.has_bar() {
            true => _ = self.bar_at.get_or_insert_with(now),
            false => self.bar_at = None,
        }
        cx.notify();
    }

    /// The bar is away while the selection changes, so it is never in the way.
    pub(super) fn has_bar(&self) -> bool {
        self.stage.selection().is_some() && !self.stage.is_moving() && self.reading.is_none()
    }

    // The keyboard

    fn back(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.message = None;
        if self.reading.take().is_none() && !self.stage.back() {
            cx.emit(Event::Closed);
            return;
        }
        self.stage.hover(self.pointer);
        self.settle(cx);
    }

    fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage.take_highlight() {
            self.chosen(window, cx);
            self.settle(cx);
        } else {
            let goal = if self.purpose == Purpose::Words { Goal::Words } else { Goal::Copy };
            self.deliver(goal, window, cx);
        }
    }

    fn take_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stage.take_all();
        self.chosen(window, cx);
        self.settle(cx);
    }

    fn step(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        if self.stage.selection().is_none() {
            let before = self.stage.bright();
            self.stage.next_window(by);
            self.slide_from(before);
            self.settle(cx);
        } else if by > 0 {
            window.focus_next(cx);
        } else {
            window.focus_prev(cx);
        }
    }

    /// Runs a step of the stage and shows what came of it.
    pub(super) fn change(&mut self, cx: &mut Context<Self>, change: impl FnOnce(&mut Stage)) {
        change(&mut self.stage);
        self.settle(cx);
    }

    fn resize_tool(&mut self, by: isize, cx: &mut Context<Self>) {
        let place = Size::ALL.iter().position(|size| *size == self.stage.style().size).unwrap_or(1);
        let place = place.saturating_add_signed(by).min(Size::ALL.len() - 1);
        self.change(cx, |stage| stage.pick_size(Size::ALL[place]));
    }

    fn scrolled(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let turned = f32::from(event.delta.pixel_delta(px(20.)).y);
        if self.stage.selection().is_some() && turned.abs() >= 1. {
            self.resize_tool(if turned > 0. { 1 } else { -1 }, cx);
        }
    }

    // The final picture

    /// Everything that is needed to make the picture of the selection.
    pub(super) fn order(&mut self) -> Option<Order> {
        self.stage.finish_typing();
        let (frozen, area) = (self.frozen.clone()?, self.stage.selection()?);
        let marks = self.stage.marks();
        let patches = self.patches_of(&frozen, area);
        Some(Order {
            frozen,
            area,
            scale: self.stage.scale,
            patches,
            marks: marks.into_iter().map(|shown| (shown.mark, shown.number)).collect(),
            renderer: self.renderer.clone(),
        })
    }

    /// What changes the pixels of the picture itself: first the blurred parts, then the ink of
    /// the markers on them. Everything else is drawn above.
    fn patches_of(&mut self, frozen: &Frozen, selection: Area) -> Vec<Stamp> {
        let scale = self.stage.scale;
        let shown = self.stage.marks();
        let of = |tool: Tool| {
            shown.iter().map(|shown| &shown.mark).filter(move |mark| mark.tool == tool && mark.is_visible())
        };
        let blurred = of(Tool::Blur).filter_map(|mark| {
            let area = mark.area(selection);
            self.blurred.get(area, || {
                let pixels = blur::unreadable(frozen, area, scale)?;
                let image = super::frozen::picture(area.width, area.height, pixels)?;
                Some(Stamp { area, image })
            })
        });
        let mut patches: Vec<Stamp> = blurred.collect();
        for mark in of(Tool::Marker) {
            let Some(area) = marker::covered(mark, scale).cut(selection) else { continue };
            let below = marker::below(area, &patches);
            let (key, renderer) = (marker::Key::new(mark, selection, &below), &self.renderer);
            let make = || marker::inked(frozen, &below, mark, selection, scale, renderer);
            patches.extend(self.marked.get(key, make));
        }
        patches
    }

    /// What shines through a part of the bar.
    pub(super) fn glass_behind(&mut self, pane: Area, dark: bool) -> Option<Arc<RenderImage>> {
        let (frozen, scale) = (self.frozen.as_ref()?, self.stage.scale);
        self.glass.get((pane, dark), || glass::behind(frozen, pane, scale, dark)).map(|stamp| stamp.image)
    }

    fn drawn(&mut self) -> Vec<Drawn> {
        let scale = self.stage.scale;
        let mut drawn = Vec::new();
        for shown in self.stage.marks() {
            let mark = &shown.mark;
            if mark.tool.is_stamp() {
                drawn.extend(self.stamp_of(mark, shown.number).map(Drawn::Stamp));
            } else if mark.tool != Tool::Marker {
                let color = INKS[mark.ink.min(INKS.len() - 1)].color().into();
                let paths = outline::outlines(mark, scale);
                drawn.extend(
                    paths.iter().filter_map(|outline| Some(Drawn::Path(outline.path(scale)?, color))),
                );
            }
        }
        drawn
    }

    fn stamp_of(&mut self, mark: &Mark, number: usize) -> Option<Stamp> {
        let Mark { tool, ink, size, .. } = *mark;
        // The number matters only where it is shown.
        let number = if tool == Tool::Number { number } else { 0 };
        let key = StampKey { tool, text: mark.text.clone(), number, ink, size };
        let start = mark.start();
        let (scale, renderer) = (self.stage.scale, &self.renderer);
        let stamp = self.stamps.get(key, || {
            // Made as if it was in the corner, so it can be used again wherever it goes.
            let mark = mark.moved(-start.x, -start.y);
            stamp::stamp(&mark, number, scale, renderer)
        })?;
        let area = Area { x: stamp.area.x + start.x as i32, y: stamp.area.y + start.y as i32, ..stamp.area };
        Some(Stamp { area, ..stamp })
    }

    // Drawing

    fn scene(&mut self, theme: Theme, window: &mut Window, cx: &App) -> Option<Scene> {
        let frozen = self.frozen.clone()?;
        let moves = !cx.reduce_motion();
        let shown_at = *self.shown_at.get_or_insert_with(now);
        let shade = if moves { progress(shown_at, SHADE) } else { 1. };
        let bright = self.stage.bright().map(corners).map(|to| match &self.glide {
            Some(glide) if moves => {
                let part = progress(glide.start, GLIDE);
                [0, 1, 2, 3].map(|side| glide.from[side] + (to[side] - glide.from[side]) * part)
            }
            _ => to,
        });
        let is_gliding = moves && self.glide.as_ref().is_some_and(|glide| progress(glide.start, GLIDE) < 1.);
        if !is_gliding {
            self.glide = None;
        }
        if shade < 1. || is_gliding {
            window.request_animation_frame();
        }
        self.last_place = bright;
        let selection = self.stage.selection();
        let patches = selection.map(|area| self.patches_of(&frozen, area)).unwrap_or_default();
        let drawn = if selection.is_some() { self.drawn() } else { Vec::new() };
        drop_images(self.sweep(), window);
        Some(Scene {
            picture: frozen.image().clone(),
            screen: frozen.area(),
            scale: self.stage.scale,
            patches,
            drawn,
            bright,
            selection,
            shade,
            handles: selection.is_some() && !self.stage.is_drawing() && self.reading.is_none(),
            chosen: self.stage.chosen_place(),
            caret: self.caret(),
            theme,
        })
    }

    /// Where the next letter goes: its upper end and its height.
    pub(super) fn caret(&self) -> Option<(Spot, f32)> {
        let typing = self.stage.typing()?;
        let scale = self.stage.scale;
        let (line, before) = typing.caret_line();
        let height = stamp::line_height(&typing.mark, scale);
        let width = stamp::text_width(before, &typing.mark, scale, &self.renderer);
        let start = typing.mark.start();
        let top = point((start.x + width).round(), start.y + line as f32 * height + height * 0.1);
        Some((top, height * 0.8))
    }

    /// The enlarged pixels below the pointer. The picture is kept while the pointer rests.
    pub(super) fn magnified(&mut self, window: &mut Window) -> Option<(Spot, Arc<RenderImage>)> {
        let wants = self.stage.selection().is_none() || self.stage.is_sizing();
        let spot = self.pointer.filter(|_| wants);
        let frozen = self.frozen.as_ref()?;
        let Some(spot) = spot else {
            drop_images(self.loupe.take().map(|(_, image)| image), window);
            return None;
        };
        let pixel = (spot.x.floor() as i32, spot.y.floor() as i32);
        if self.loupe.as_ref().is_none_or(|(at, _)| *at != pixel) {
            let image = loupe::enlarged(frozen, spot, self.stage.scale)?;
            drop_images(self.loupe.replace((pixel, image)).map(|(_, image)| image), window);
        }
        self.loupe.as_ref().map(|(_, image)| (spot, image.clone()))
    }

    /// The colour below the pointer, the way people write it.
    pub(super) fn pointed_color(&self) -> Option<String> {
        let (spot, frozen) = (self.pointer?, self.frozen.as_ref()?);
        Some(super::frozen::hex(frozen.color(spot.x as i32, spot.y as i32)))
    }

    pub(super) fn cursor(&self) -> CursorStyle {
        match self.pointer {
            _ if self.reading.is_some() => CursorStyle::Arrow,
            Some(spot) => self.stage.cursor(spot),
            None => CursorStyle::Arrow,
        }
    }

    /// The picture with everything on it, and the listeners for the pointer.
    fn surface(
        &mut self,
        theme: Theme,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let scene = self.scene(theme, window, cx);
        let (view, focus, cursor) = (cx.entity(), self.focus.clone(), self.cursor());
        let is_writing = self.stage.typing().is_some();
        canvas(
            |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds, hitbox, window, cx| {
                if let Some(scene) = scene {
                    scene.paint(window);
                }
                window.set_cursor_style(cursor, &hitbox);
                if is_writing {
                    window.handle_input(&focus, ElementInputHandler::new(bounds, view.clone()), cx);
                }
                let (pressed, moved, released) = (view.clone(), view.clone(), view);
                let below = hitbox.clone();
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble || !below.is_hovered(window) {
                        return;
                    }
                    pressed.update(cx, |view, cx| match event.button {
                        MouseButton::Left => {
                            let spot = view.spot(event.position, window);
                            view.pointer_pressed(spot, event.click_count, window, cx);
                        }
                        MouseButton::Right => view.back(window, cx),
                        _ => {}
                    });
                });
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble {
                        let over = hitbox.is_hovered(window);
                        moved.update(cx, |view, cx| {
                            // The button was let go of where no window of Copyard could notice.
                            if view.stage.is_pressed() && !event.dragging() {
                                view.pointer_released(window, cx);
                            }
                            let spot = view.spot(event.position, window);
                            view.pointer_moved(spot, over, event.modifiers.shift, cx);
                            if !std::mem::replace(&mut view.has_pointer, true) || !window.is_window_active() {
                                cx.emit(Event::Entered);
                            }
                        });
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && event.button == MouseButton::Left {
                        released.update(cx, |view, cx| view.pointer_released(window, cx));
                    }
                });
            },
        )
        .size_full()
        .absolute()
    }

    fn with_keys(&self, root: gpui::Div, cx: &mut Context<Self>) -> gpui::Div {
        let context = if self.stage.typing().is_some() { keys::WRITING } else { keys::STAGE };
        root.key_context(context)
            .on_action(cx.listener(|this, _: &keys::Back, window, cx| this.back(window, cx)))
            .on_action(cx.listener(|this, _: &keys::Finish, window, cx| this.finish(window, cx)))
            .on_action(
                cx.listener(|this, _: &keys::SaveFile, window, cx| this.deliver(Goal::Save, window, cx)),
            )
            .on_action(cx.listener(|this, _: &keys::CopyWords, window, cx| {
                if ocr::is_available() {
                    this.deliver(Goal::Words, window, cx);
                }
            }))
            .on_action(
                cx.listener(|this, _: &keys::KeepPicture, window, cx| this.deliver(Goal::Keep, window, cx)),
            )
            .on_action(cx.listener(|this, _: &keys::CopyColor, _, cx| this.copy_color(cx)))
            .on_action(cx.listener(|this, _: &keys::TakeAll, window, cx| this.take_all(window, cx)))
            .on_action(cx.listener(|this, _: &keys::Next, window, cx| this.step(1, window, cx)))
            .on_action(cx.listener(|this, _: &keys::Previous, window, cx| this.step(-1, window, cx)))
            .on_action(
                cx.listener(|this, _: &keys::Move, _, cx| this.change(cx, |stage| stage.pick_tool(None))),
            )
            .on_action(cx.listener(|this, keys::UseTool(tool): &keys::UseTool, _, cx| {
                let tool = *tool;
                this.change(cx, |stage| stage.pick_tool(Some(tool)));
            }))
            .on_action(cx.listener(|this, keys::UseInk(ink): &keys::UseInk, _, cx| {
                let ink = *ink;
                this.change(cx, |stage| stage.pick_ink(ink));
            }))
            .on_action(cx.listener(|this, keys::Nudge(x, y): &keys::Nudge, _, cx| {
                let (x, y) = (*x, *y);
                this.change(cx, |stage| stage.nudge(x, y));
            }))
            .on_action(cx.listener(|this, keys::Stretch(x, y): &keys::Stretch, _, cx| {
                let (x, y) = (*x, *y);
                this.change(cx, |stage| stage.stretch(x, y));
            }))
            .on_action(cx.listener(|this, _: &keys::Undo, _, cx| this.change(cx, Stage::undo)))
            .on_action(cx.listener(|this, _: &keys::Redo, _, cx| this.change(cx, Stage::redo)))
            .on_action(cx.listener(|this, _: &keys::DeleteMark, _, cx| this.change(cx, Stage::delete_chosen)))
            .on_action(cx.listener(|this, _: &keys::Smaller, _, cx| this.resize_tool(-1, cx)))
            .on_action(cx.listener(|this, _: &keys::Larger, _, cx| this.resize_tool(1, cx)))
    }
}

fn stage(screen: &Screen, windows: Vec<Area>, renderer: &SvgRenderer, cx: &App) -> Stage {
    let style = cx.try_global::<LastStyle>().map(|last| last.0).unwrap_or_default();
    let (scale, renderer) = (screen.scale, renderer.clone());
    let measure = move |mark: &Mark| {
        let width = |line| stamp::text_width(line, mark, scale, &renderer);
        let lines = mark.text.split('\n');
        (
            lines.map(width).fold(0., f32::max),
            mark.text.split('\n').count() as f32 * stamp::line_height(mark, scale),
        )
    };
    Stage::new(Area::whole(screen.frame), scale, windows, style, Rc::new(measure))
}

fn corners(area: Area) -> [f32; 4] {
    [area.x as f32, area.y as f32, area.right() as f32, area.bottom() as f32]
}

fn drop_images(images: impl IntoIterator<Item = Arc<RenderImage>>, window: &mut Window) {
    for image in images {
        if let Err(error) = window.drop_image(image) {
            log::warn!("a picture could not be given back: {error}");
        }
    }
}

/// From 0 to 1 in this many seconds, fast at first and soft at the end.
pub fn progress(since: Instant, seconds: f32) -> f32 {
    let part = (now().saturating_duration_since(since).as_secs_f32() / seconds).min(1.);
    1. - (1. - part).powi(3)
}

impl Render for Overlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.stage.scale = window.scale_factor();
        let appearance = &self.model.read(cx).settings().appearance;
        let of = |glass| Theme::new(cx.theme().dark, appearance.accent, glass);
        // Only the bar has glass, which is not the one of the system.
        let (theme, glass) = (of(false), of(appearance.glass));
        let root = div()
            .size_full()
            .relative()
            .bg(rgba(0x0A0E1AFF))
            .font_family(FONT)
            .text_color(theme.ink)
            .track_focus(&self.focus);
        self.with_keys(self.with_text_keys(root, cx), cx)
            .on_scroll(cx.listener(|this, event: &ScrollEvent, _, cx| this.scrolled(event, cx)))
            .child(self.surface(theme, window, cx))
            .children(self.size_label(theme))
            .children(self.magnifier(theme, window))
            .children(self.bar(glass, window, cx))
            .children(self.note(theme, window, cx))
    }
}
