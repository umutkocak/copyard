//! The small surface at the top of the screen. It asks whether a copy belongs into a folder
//! and files it with one click, counts the stack, and says when something went wrong. If the
//! user likes, it also confirms every copy.
//!
//! [`Island`] decides what is shown and when it leaves. [`face`] has the words, [`motion`] the
//! movement, [`place`] the geometry, [`outline`] the black shape, and [`view`] draws it.

#[cfg(feature = "snapshots")]
pub mod demo;
mod face;
mod motion;
mod outline;
mod place;
mod pocket;
mod view;
mod window;

use std::{
    cmp::Ordering,
    time::{Duration, Instant},
};

use copyard_core::{
    ClipId, ClipRow, GroupColor,
    settings::{IslandLook, IslandMode},
    store::SkipReason,
};
use copyard_platform::{foreground, window::pointer_screen};
use gpui::{
    App, AppContext, AsyncApp, Context, Entity, EventEmitter, Hsla, IntoElement, Styled, Subscription, Task,
    WeakEntity,
};

use crate::{
    model::{
        Change, Model,
        stack::{Stack, Then},
    },
    request::Request,
    shot,
    ui::window_with_keys,
};
use face::{Choice, Face, Holds, Lead, Ruler, Steps, Subject};
pub use motion::Pocket as PocketPose;
use motion::{GONE_AFTER, Motion, Size};
pub use outline::outline;
use place::{Place, Shape};
use window::IslandWindow;

/// How long a receipt stays when nobody comes near it, and after the pointer left it.
const RECEIPT: Duration = Duration::from_millis(1800);
const RECEIPT_AFTER_POINTER: Duration = Duration::from_millis(700);
/// Long enough to read a question and to go there.
const QUESTION: Duration = Duration::from_millis(3400);
const NOT_KEPT: Duration = Duration::from_millis(3000);
const DONE: Duration = Duration::from_millis(1100);
const PROBLEM: Duration = Duration::from_millis(5000);
const PROBLEM_AFTER_POINTER: Duration = Duration::from_millis(1500);
/// How long a stack that fell asleep says so.
const PAUSED: Duration = Duration::from_millis(5000);
/// A pointer that only passes over the island does not open it.
const INTENT: Duration = Duration::from_millis(80);

pub struct Island {
    model: Entity<Model>,
    clock: Clock,
    motion: Motion,
    /// What it shows. Stays while the island leaves.
    face: Option<Face>,
    /// The line that rolls away.
    last: Option<Face>,
    /// The card in the pocket, and the one before it.
    cards: (Holds, Holds),
    /// The second row: the folders for a clip, or the way through a stack.
    choices: Vec<Choice>,
    steps: Option<Steps>,
    /// The width of the island with the second row.
    open_width: f32,
    is_open: bool,
    is_hovered: bool,
    /// The colour of the pocket, before and now. `None` is denim.
    cloth: (Option<GroupColor>, Option<GroupColor>),
    /// What happens next by itself: opening, leaving or hiding the window.
    timer: Option<Task<()>>,
    window: IslandWindow,
    _changes: Subscription,
    _pictures: Subscription,
    _screenshot: Subscription,
}

impl EventEmitter<Request> for Island {}

/// The pocket with this many cards in it, for a drawing of the island.
pub fn pocket(width: f32, cards: usize, pose: PocketPose, thread: Hsla) -> impl IntoElement + Styled {
    pocket::pocket(width, view::stacked(cards), pose, pocket::Cloth::denim(), thread)
}

/// The time the island lives in. Pictures of it are taken at a fixed moment.
#[derive(Clone, Copy)]
enum Clock {
    Running,
    #[cfg_attr(not(feature = "snapshots"), allow(dead_code))]
    Stopped(Instant),
}

impl Clock {
    fn now(self) -> Instant {
        match self {
            Clock::Running => Instant::now(),
            Clock::Stopped(moment) => moment,
        }
    }

    fn is_running(self) -> bool {
        matches!(self, Clock::Running)
    }
}

/// Makes the island and, unless it is turned off, its hidden window.
pub fn start(model: &Entity<Model>, cx: &mut App) -> Entity<Island> {
    let island = cx.new(|cx| Island::new(model.clone(), Clock::Running, cx));
    island.update(cx, |island, cx| {
        if island.mode(cx) != IslandMode::Off {
            island.open_window(cx);
        }
    });
    island
}

impl Island {
    fn new(model: Entity<Model>, clock: Clock, cx: &mut Context<Self>) -> Island {
        let changes = cx.subscribe(&model, |this, _, change: &Change, cx| this.on_change(change, cx));
        // Icons and small pictures are there a moment later.
        let pictures = cx.observe(&model, |this, _, cx| {
            if this.face.is_some() {
                cx.notify();
            }
        });
        Island {
            model,
            clock,
            motion: Motion::new(Place::default()),
            face: None,
            last: None,
            cards: Default::default(),
            choices: Vec::new(),
            steps: None,
            open_width: 0.,
            is_open: false,
            is_hovered: false,
            cloth: (None, None),
            timer: None,
            window: IslandWindow::default(),
            _changes: changes,
            _pictures: pictures,
            _screenshot: cx.observe_global::<shot::Session>(Self::come_back),
        }
    }

    fn mode(&self, cx: &App) -> IslandMode {
        self.model.read(cx).settings().island.mode
    }

    fn look(&self, cx: &App) -> IslandLook {
        self.model.read(cx).settings().island.look
    }

    fn subject(&self) -> Option<Subject> {
        self.face.as_ref().filter(|_| self.motion.is_shown()).map(|face| face.subject)
    }

    // What happens

    fn on_change(&mut self, change: &Change, cx: &mut Context<Self>) {
        match change {
            Change::Copied { row, new } => self.on_copied(row, *new, cx),
            Change::Skipped(reason) => self.on_skipped(*reason, cx),
            Change::Clips => self.follow_clip(cx),
            Change::Stack => self.on_stack(cx),
            Change::Settings => self.on_settings(cx),
            _ => {}
        }
    }

    /// Whether something about a copy may be shown now.
    fn is_free(&self, cx: &mut App) -> bool {
        let model = self.model.read(cx);
        !(model.settings().capture.paused
            || model.stack_in_use().is_some()
            // Whoever is about to choose a folder must not lose the clip from under the pointer.
            || self.is_open
            || self.subject() == Some(Subject::Problem)
            // The user works in Copyard itself and sees what happens there.
            || (self.clock.is_running() && window_with_keys(cx).is_some()))
    }

    fn on_copied(&mut self, row: &ClipRow, new: bool, cx: &mut Context<Self>) {
        let is_question = new && row.group.is_none() && self.model.read(cx).suggestion(row.id).is_some();
        let wanted = match self.mode(cx) {
            IslandMode::Always => true,
            // Copyard filed it by itself, or asks whether it may.
            IslandMode::Helpful => new && row.group.is_some() || is_question,
            IslandMode::Stack | IslandMode::Off => false,
        };
        if !wanted || !self.is_free(cx) {
            return;
        }
        let model = self.model.read(cx);
        let face = Face::receipt(row, !new, model, &Ruler::new(cx));
        if !self.show(face, row.group.and_then(|group| Some(model.group(group)?.color)), cx) {
            return;
        }
        self.cards = (self.cards.1, self.face.as_ref().map(Face::holds).unwrap_or_default());
        let now = self.clock.now();
        if new {
            self.motion.drop_card(now)
        } else {
            self.motion.show_card(now)
        }
        self.leave_after(if is_question { QUESTION } else { RECEIPT }, cx);
    }

    /// Whoever copied it would look for it in the panel in vain.
    fn on_skipped(&mut self, reason: SkipReason, cx: &mut Context<Self>) {
        if !matches!(self.mode(cx), IslandMode::Helpful | IslandMode::Always) || !self.is_free(cx) {
            return;
        }
        let Some(face) = Face::not_kept(reason, &Ruler::new(cx)) else { return };
        if self.show(face, None, cx) {
            self.leave_after(NOT_KEPT, cx);
        }
    }

    /// A rule can file the clip a moment after it was copied, and it can be deleted.
    fn follow_clip(&mut self, cx: &mut Context<Self>) {
        let Some(Subject::Receipt(clip)) = self.subject() else { return };
        let model = self.model.read(cx);
        let Some(detail) = model.detail(clip) else { return self.leave(cx) };
        let Some(group) = detail.row.group.and_then(|group| model.group(group)) else { return };
        if self.cloth.1 == Some(group.color) {
            return;
        }
        let color = group.color;
        self.face = Some(Face::receipt(&detail.row, false, model, &Ruler::new(cx)));
        self.stretch();
        let now = self.clock.now();
        self.motion.stitch(now);
        self.dye(Some(color), now);
        cx.notify();
    }

    fn on_stack(&mut self, cx: &mut Context<Self>) {
        if self.mode(cx) == IslandMode::Off || self.subject() == Some(Subject::Problem) {
            return;
        }
        let before = self.face.as_ref().filter(|face| face.subject == Subject::Stack).map(|face| face.cards);
        let before = before.unwrap_or(0);
        let model = self.model.read(cx);
        let Some(stack) = model.stack() else {
            if self.subject() == Some(Subject::Stack) {
                self.leave(cx);
            }
            return;
        };
        let (left, is_sleeping) = (stack.left(), stack.is_sleeping());
        let face = Face::stack(stack, model, &Ruler::new(cx));
        let stays = self.subject() == Some(Subject::Stack);
        let stays_open = stays && self.is_open;
        if !stays || self.face.as_ref().is_none_or(|before| !before.reads_like(&face)) {
            if !self.show(face, None, cx) {
                return;
            }
            let now = self.clock.now();
            match left.cmp(&before) {
                Ordering::Greater => self.motion.drop_card(now),
                Ordering::Less => self.motion.take_card(now),
                Ordering::Equal => self.motion.show_card(now),
            }
        }
        if stays_open {
            self.open(cx);
        }
        self.timer = None;
        match is_sleeping {
            true if !self.is_hovered => self.leave_after(PAUSED, cx),
            _ => self.follow_pointer(cx),
        }
    }

    fn on_settings(&mut self, cx: &mut Context<Self>) {
        let mode = self.mode(cx);
        if mode != IslandMode::Off {
            self.open_window(cx);
        }
        let allowed = match self.subject() {
            Some(Subject::Receipt(_) | Subject::Done) => {
                matches!(mode, IslandMode::Helpful | IslandMode::Always)
            }
            Some(Subject::Stack) => mode != IslandMode::Off,
            _ => true,
        };
        if !allowed {
            self.leave(cx);
        } else if mode != IslandMode::Off
            && self.subject().is_none()
            && self.model.read(cx).stack_in_use().is_some()
        {
            self.on_stack(cx);
        } else {
            self.follow_look(cx);
        }
    }

    /// Somebody chose another look while the island is there.
    fn follow_look(&mut self, cx: &mut Context<Self>) {
        let place = self.motion.place();
        if self.subject().is_some()
            && place != place.with_look(self.look(cx))
            && let Some(face) = self.face.take()
        {
            self.show(face, self.cloth.1, cx);
        }
    }

    /// Shows a message, long enough to read it.
    pub fn tell(&mut self, text: &str, cx: &mut Context<Self>) {
        let face = Face::problem(text, &Ruler::new(cx));
        if self.show(face, None, cx) {
            self.timer = None;
            self.message_seen(cx);
        }
    }

    /// The time for a message begins when it can be seen.
    fn message_seen(&mut self, cx: &mut Context<Self>) {
        if self.window.is_visible && self.subject() == Some(Subject::Problem) && self.timer.is_none() {
            self.leave_after(PROBLEM, cx);
        }
    }

    // Coming and going

    /// Puts something on the island: it comes in, or what it shows rolls away. Returns
    /// `false` where it must not appear.
    fn show(&mut self, mut face: Face, color: Option<GroupColor>, cx: &mut Context<Self>) -> bool {
        let screen = if self.clock.is_running() { pointer_screen() } else { None };
        // The frozen screens of a screenshot are not a program that fills the screen.
        if self.clock.is_running() && !shot::is_open(cx) && foreground::is_full_screen() {
            self.leave(cx);
            return false;
        }
        let now = self.clock.now();
        let (look, before) = (self.look(cx), self.motion.place());
        let place = screen.as_ref().map_or(before.with_look(look), |screen| Place::on(screen, look));
        let moves = place != before || self.window.moves_to(screen.as_ref(), &place);
        self.motion.calm = cx.reduce_motion() || !self.model.read(cx).settings().appearance.animations;
        self.is_open = false;
        face.fit(&place, &Ruler::new(cx));
        let size = face.size(&place.layout());
        let size = Size { width: place.width(size.width), ..size };
        let side = if face.lead == Lead::Pocket { 1. } else { 0. };
        if !moves && !self.motion.is_gone(now) {
            self.last = self.face.take();
            self.motion.roll(size, side, now);
            self.dye(color, now);
        } else {
            self.last = None;
            self.motion.arrive(place, size, side, now);
            self.cloth = (color, color);
        }
        self.face = Some(face);
        self.appear(screen, cx);
        cx.notify();
        true
    }

    fn dye(&mut self, color: Option<GroupColor>, now: Instant) {
        self.cloth = (self.cloth.1, color);
        self.motion.dye(now);
    }

    fn after(&mut self, time: Duration, next: fn(&mut Self, &mut Context<Self>), cx: &mut Context<Self>) {
        if !self.clock.is_running() {
            return;
        }
        self.timer = Some(cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            cx.background_executor().timer(time).await;
            let _ = this.update(cx, next);
        }));
    }

    fn leave_after(&mut self, time: Duration, cx: &mut Context<Self>) {
        self.after(time, Self::leave, cx);
    }

    /// Sends the island away, or back to the stack that waits behind a message.
    fn leave(&mut self, cx: &mut Context<Self>) {
        let was = self.subject();
        if was.is_none() {
            return;
        }
        if was == Some(Subject::Problem) && self.model.read(cx).stack_in_use().is_some() {
            self.motion.leave(self.clock.now());
            self.on_stack(cx);
            if self.motion.is_shown() {
                return;
            }
        }
        self.motion.leave(self.clock.now());
        self.is_hovered = false;
        self.let_go(cx);
        self.after(GONE_AFTER, Self::gone, cx);
        cx.notify();
    }

    fn gone(&mut self, cx: &mut Context<Self>) {
        self.timer = None;
        if self.motion.is_shown() {
            return;
        }
        (self.face, self.last, self.is_open) = (None, None, false);
        self.choices.clear();
        self.steps = None;
        self.disappear(cx);
        cx.notify();
    }

    // The pointer

    fn on_pointer(&mut self, inside: bool, cx: &mut Context<Self>) {
        if self.is_hovered == inside {
            return;
        }
        self.is_hovered = inside;
        self.follow_pointer(cx);
    }

    /// Opens, closes or leaves in a moment, depending on whether the pointer is there.
    fn follow_pointer(&mut self, cx: &mut Context<Self>) {
        let sleeps = self.model.read(cx).stack().is_some_and(Stack::is_sleeping);
        match (self.subject(), self.is_hovered) {
            (Some(Subject::Receipt(_) | Subject::Stack), true) if self.is_open => self.timer = None,
            (Some(Subject::Receipt(_) | Subject::Stack), true) => self.after(INTENT, Self::open, cx),
            (Some(Subject::Receipt(_)), false) => self.leave_after(RECEIPT_AFTER_POINTER, cx),
            (Some(Subject::Stack), false) if sleeps => self.leave_after(PROBLEM_AFTER_POINTER, cx),
            (Some(Subject::Stack), false) if self.is_open => {
                self.after(RECEIPT_AFTER_POINTER, Self::fold, cx);
            }
            (Some(Subject::Problem), true) => self.timer = None,
            (Some(Subject::Problem), false) => self.leave_after(PROBLEM_AFTER_POINTER, cx),
            _ => {}
        }
    }

    /// Opens the second row: the folders a clip can go to, or the way through a stack.
    fn open(&mut self, cx: &mut Context<Self>) {
        self.timer = None;
        let ruler = Ruler::new(cx);
        match self.subject() {
            Some(Subject::Receipt(clip)) => {
                self.steps = None;
                self.choices = self.model.update(cx, |model, cx| match model.detail(clip) {
                    Some(detail) => face::choices(&detail.row, model, &ruler, cx),
                    None => Vec::new(),
                });
            }
            Some(Subject::Stack) => {
                let model = self.model.read(cx);
                let Some(stack) = model.stack().filter(|stack| stack.left() > 0) else { return };
                self.steps = Some(Steps::of(stack, model, &ruler));
                self.choices.clear();
            }
            _ => return,
        }
        self.is_open = true;
        self.stretch();
        self.take_pointer(cx);
        cx.notify();
    }

    /// Closes the second row.
    fn fold(&mut self, cx: &mut Context<Self>) {
        self.timer = None;
        self.is_open = false;
        self.stretch();
        self.take_pointer(cx);
        cx.notify();
    }

    /// Takes the size that its content needs now.
    fn stretch(&mut self) {
        let Some(face) = &self.face else { return };
        let size = self.size_with(face);
        if self.is_open {
            self.open_width = size.width;
        }
        self.motion.stretch(size, self.is_open, self.clock.now());
    }

    /// The size for this face, with the second row when it is open.
    fn size_with(&self, face: &Face) -> Size {
        let place = self.motion.place();
        let (layout, size) = (place.layout(), face.size(&place.layout()));
        if !self.is_open {
            return Size { width: place.width(size.width), ..size };
        }
        let second = self.steps.as_ref().map_or_else(|| face::choices_width(&self.choices), Steps::width);
        let width = size.width.max(second);
        Size { width: place.width(width), height: layout.open }
    }

    /// The shape once every movement is over, while the island is there.
    fn rest_shape(&self) -> Option<Shape> {
        let face = self.face.as_ref().filter(|_| self.motion.is_shown())?;
        let size = self.size_with(face);
        Some(self.motion.place().shape(1., size.width, size.height))
    }

    // What can be clicked

    fn clip(&self) -> Option<ClipId> {
        self.face.as_ref().filter(|_| self.motion.is_shown()).and_then(Face::clip)
    }

    fn file(&mut self, choice: &Choice, cx: &mut Context<Self>) {
        let Some(clip) = self.clip() else { return };
        self.model.update(cx, |model, cx| model.file(vec![clip], Some(choice.group), cx));
        self.confirm(Face::filed(&choice.name, choice.color, &Ruler::new(cx)), Some(choice.color), cx);
    }

    fn pin(&mut self, cx: &mut Context<Self>) {
        let Some(clip) = self.clip() else { return };
        self.model.update(cx, |model, cx| model.set_pinned(vec![clip], true, cx));
        self.confirm(Face::pinned(&Ruler::new(cx)), None, cx);
    }

    fn confirm(&mut self, face: Face, color: Option<GroupColor>, cx: &mut Context<Self>) {
        if self.show(face, color, cx) {
            self.motion.stitch(self.clock.now());
            self.leave_after(DONE, cx);
        }
    }

    /// A click on the line opens the panel once the island is open. Before that, the click
    /// was meant for what is below, and the island gets out of the way.
    fn on_line_clicked(&mut self, cx: &mut Context<Self>) {
        if self.clip().is_some() && self.is_open {
            // The clip was copied last, so it is the first one there.
            cx.emit(Request::Open);
        }
        if self.subject() != Some(Subject::Stack) {
            self.leave(cx);
        } else if self.model.read(cx).stack().is_some_and(Stack::is_sleeping) {
            self.change_stack(|stack| stack.set_sleeping(false), cx);
        }
    }

    fn end_stack(&mut self, cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| model.set_stack(None, cx));
    }

    /// Whoever clicks in the second row is there, so a stack that fell asleep goes on.
    fn change_stack(&mut self, change: impl FnOnce(&mut Stack), cx: &mut Context<Self>) {
        self.model.update(cx, |model, cx| {
            model.with_stack(
                |stack| {
                    stack.set_sleeping(false);
                    change(stack);
                },
                cx,
            );
        });
    }

    /// Chooses the key after every paste, or none.
    fn choose_key(&mut self, then: Then, cx: &mut Context<Self>) {
        self.change_stack(
            |stack| stack.set_then(if stack.then() == then { Then::Nothing } else { then }),
            cx,
        );
    }
}

#[cfg(all(test, feature = "snapshots"))]
mod tests {
    use gpui::TestAppContext;

    use super::*;

    fn island(clock: Clock, cx: &mut TestAppContext) -> (Entity<Model>, Entity<Island>) {
        let model = cx.update(Model::empty);
        (model.clone(), cx.new(|cx| Island::new(model, clock, cx)))
    }

    /// What can be seen on it.
    fn seen(island: &Entity<Island>, cx: &mut TestAppContext) -> Option<Subject> {
        island.read_with(cx, |island, _| island.subject().filter(|_| island.window.is_visible))
    }

    /// Without a picture of the screen.
    fn begin_screenshot(island: &Entity<Island>, cx: &mut TestAppContext) -> bool {
        let was_visible = island.update(cx, |island, cx| island.make_way(cx));
        cx.update(shot::begin);
        was_visible
    }

    fn end_screenshot(cx: &mut TestAppContext) {
        cx.update(|cx| drop(cx.remove_global::<shot::Session>()));
    }

    #[gpui::test]
    fn a_stack_is_out_of_the_way_during_a_screenshot(cx: &mut TestAppContext) {
        // It would ask what is on the real screen while its clock is running.
        let (model, island) = island(Clock::Stopped(Instant::now()), cx);
        assert!(!begin_screenshot(&island, cx), "nothing has to be waited for");
        end_screenshot(cx);
        assert_eq!(seen(&island, cx), None);

        model.update(cx, |model, cx| model.toggle_stack(cx));
        assert_eq!(seen(&island, cx), Some(Subject::Stack));
        assert!(begin_screenshot(&island, cx));
        assert_eq!(seen(&island, cx), None);
        // Not even when something happens to it.
        model.update(cx, |_, cx| cx.emit(Change::Stack));
        assert_eq!(seen(&island, cx), None);
        end_screenshot(cx);
        assert_eq!(seen(&island, cx), Some(Subject::Stack));

        begin_screenshot(&island, cx);
        model.update(cx, |model, cx| model.toggle_stack(cx));
        end_screenshot(cx);
        assert_eq!(seen(&island, cx), None);
    }

    #[gpui::test]
    fn another_look_is_there_at_once(cx: &mut TestAppContext) {
        let (model, island) = island(Clock::Stopped(Instant::now()), cx);
        let hangs = |cx: &mut TestAppContext| island.read_with(cx, |island, _| island.motion.place().hangs());
        model.update(cx, |model, cx| model.toggle_stack(cx));
        assert!(hangs(cx));
        for look in [IslandLook::Floating, IslandLook::Notch] {
            model.update(cx, |model, cx| {
                model.update_settings(|settings| settings.island.look = look, cx);
            });
            assert_eq!(hangs(cx), look == IslandLook::Notch);
            assert_eq!(seen(&island, cx), Some(Subject::Stack), "what it says stays the same");
        }
    }

    #[gpui::test]
    fn a_message_waits_for_the_end_of_a_screenshot(cx: &mut TestAppContext) {
        let (_, island) = island(Clock::Running, cx);
        begin_screenshot(&island, cx);
        island.update(cx, |island, cx| island.tell("Settings could not be saved", cx));
        cx.executor().advance_clock(PROBLEM);
        cx.run_until_parked();
        assert_eq!(seen(&island, cx), None);
        end_screenshot(cx);
        assert_eq!(seen(&island, cx), Some(Subject::Problem));
        cx.executor().advance_clock(PROBLEM);
        cx.run_until_parked();
        assert_eq!(seen(&island, cx), None);
    }
}
