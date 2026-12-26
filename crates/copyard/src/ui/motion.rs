//! Motion on springs. Every value is a function of the time, so it can turn around on its way
//! without a jump and be drawn for any moment.

use std::{
    cell::RefCell,
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
    time::Instant,
};

use gpui::{
    App, Bounds, BoxShadow, Corners, Hsla, IntoElement, Pixels, Point, Styled, Window, black, canvas, fill,
    point, px, size,
};

/// The moment that is drawn. Always this one while a frame is drawn, so all parts of a
/// movement agree. Pictures of the interface can stop the clock.
pub fn now() -> Instant {
    #[cfg(feature = "snapshots")]
    if let Some(moment) = STOPPED.get() {
        return moment;
    }
    Instant::now()
}

#[cfg(feature = "snapshots")]
thread_local! {
    static STOPPED: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
}

/// Lets the time stand still, to look at one moment of a movement.
#[cfg(feature = "snapshots")]
pub fn stop_clock(at: Option<Instant>) {
    STOPPED.set(at);
}

/// A value that follows its target like something on a spring, without swinging past it.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    target: f32,
    /// Distance to the target and speed at `since`.
    away: f32,
    speed: f32,
    since: Option<Instant>,
    /// Nine tenths of the way take about `4 / pace` seconds.
    pace: f32,
}

impl Spring {
    pub const fn new(value: f32, pace: f32) -> Spring {
        Spring { target: value, away: 0., speed: 0., since: None, pace }
    }

    /// Goes to `target`, from the place and with the speed it has.
    pub fn send(&mut self, target: f32, now: Instant) {
        let (value, speed) = self.at(now);
        *self = Spring { target, away: value - target, speed, since: Some(now), pace: self.pace };
    }

    /// Goes from one place to another and is fastest in the beginning, for things that appear.
    pub fn throw(&mut self, from: f32, target: f32, now: Instant) {
        let away = from - target;
        *self = Spring { target, away, speed: -self.pace * away, since: Some(now), pace: self.pace };
    }

    /// Is at `value` without a movement.
    pub fn jump(&mut self, value: f32) {
        *self = Spring::new(value, self.pace);
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    pub fn value(&self, now: Instant) -> f32 {
        self.at(now).0
    }

    pub fn moves(&self, now: Instant) -> bool {
        // By then less than a hundredth of the way is left.
        self.since.is_some_and(|since| seconds(since, now) * self.pace < 7.)
    }

    /// Place and speed.
    fn at(&self, now: Instant) -> (f32, f32) {
        let Some(since) = self.since.filter(|_| self.moves(now)) else { return (self.target, 0.) };
        let time = seconds(since, now);
        let (pull, left) = (self.speed + self.pace * self.away, (-self.pace * time).exp());
        let away = self.away + pull * time;
        (self.target + away * left, (pull - self.pace * away) * left)
    }
}

pub fn seconds(since: Instant, now: Instant) -> f32 {
    now.saturating_duration_since(since).as_secs_f32()
}

/// How much is left of a push after this many seconds. It swings past the rest once.
pub fn swing(time: f32) -> f32 {
    (-13. * time).exp() * (24. * time).cos()
}

/// Part of the way a critically damped spring has gone after this many seconds.
fn gone(time: f32, pace: f32) -> f32 {
    1. - (1. + pace * time) * (-pace * time).exp()
}

/// The highlight behind the chosen one of several elements. It moves over to the next one
/// instead of jumping, and stretches a little on the way.
#[derive(Clone, Default)]
pub struct Glide(Rc<RefCell<Track>>);

#[derive(Default)]
struct Track {
    /// The chosen element, as it reported itself while this frame was laid out.
    chosen: Option<(u64, Bounds<Pixels>)>,
    /// What the highlight belongs to and where it was drawn last. Places are relative to
    /// the container, so scrolling and moving the container change nothing.
    key: Option<u64>,
    shown: Bounds<Pixels>,
    from: Bounds<Pixels>,
    since: Option<Instant>,
}

/// How fast the edges of a highlight move that lead and that follow.
const LEADING: f32 = 46.;
const FOLLOWING: f32 = 30.;

impl Glide {
    /// The highlight. Goes in front of the other children of a `relative` container. While
    /// the container is cut off at its sides, the highlight keeps this margin there.
    pub fn highlight(&self, radius: f32, color: Hsla, margin: f32) -> impl IntoElement {
        let (start, track) = (self.0.clone(), self.0.clone());
        canvas(
            move |_, _, _| start.borrow_mut().chosen = None,
            move |container, _, window, cx| {
                let drawn = track.borrow_mut().step(container.origin, now(), !cx.reduce_motion());
                if let Some((bounds, moves)) = drawn {
                    let visible = window.content_mask().bounds;
                    let left = bounds.left().max(visible.left() + px(margin));
                    let right = bounds.right().min(visible.right() - px(margin));
                    let shown =
                        Bounds::from_corners(point(left, bounds.top()), point(right, bounds.bottom()));
                    if right > left {
                        paint(shown, radius, color, window);
                    }
                    if moves {
                        window.request_animation_frame();
                    }
                }
            },
        )
        .absolute()
        .inset_0()
    }

    /// Goes into the element that is chosen. `key` tells it apart from the others.
    pub fn here<K: Hash>(&self, key: K) -> impl IntoElement + use<K> {
        let (track, mut hasher) = (self.0.clone(), DefaultHasher::new());
        key.hash(&mut hasher);
        let key = hasher.finish();
        canvas(move |bounds, _, _: &mut App| track.borrow_mut().chosen = Some((key, bounds)), |_, _, _, _| {})
            .absolute()
            .inset_0()
    }

    /// The next highlight appears where it belongs, whatever was chosen before.
    pub fn forget(&self) {
        *self.0.borrow_mut() = Track::default();
    }
}

impl Track {
    /// Where the highlight is now, and whether it is still on its way.
    fn step(
        &mut self,
        container: Point<Pixels>,
        now: Instant,
        animated: bool,
    ) -> Option<(Bounds<Pixels>, bool)> {
        let Some((key, bounds)) = self.chosen else {
            self.key = None;
            return None;
        };
        let target = bounds - container;
        if self.key != Some(key) {
            (self.from, self.since) = (self.shown, (animated && self.key.is_some()).then_some(now));
            self.key = Some(key);
        }
        let time = self.since.map(|since| seconds(since, now)).filter(|time| time * FOLLOWING < 7.);
        self.shown = time.map_or(target, |time| between(self.from, target, time));
        if time.is_none() {
            self.since = None;
        }
        Some((self.shown + container, time.is_some()))
    }
}

fn between(from: Bounds<Pixels>, to: Bounds<Pixels>, time: f32) -> Bounds<Pixels> {
    let edges = |(start, end): (Pixels, Pixels), (to_start, to_end): (Pixels, Pixels)| {
        let ahead = to_start > start;
        let edge = |from: Pixels, to: Pixels, leads: bool| {
            from + (to - from) * gone(time, if leads { LEADING } else { FOLLOWING })
        };
        (edge(start, to_start, !ahead), edge(end, to_end, ahead))
    };
    let (left, right) = edges((from.left(), from.right()), (to.left(), to.right()));
    let (top, bottom) = edges((from.top(), from.bottom()), (to.top(), to.bottom()));
    Bounds::new(point(left, top), size(right - left, bottom - top))
}

fn paint(bounds: Bounds<Pixels>, radius: f32, color: Hsla, window: &mut Window) {
    let corners = Corners::all(px(radius));
    let shade = black().opacity(0.1);
    let shadows = [
        BoxShadow::new(px(0.), px(1.), shade).blur_radius(px(3.)),
        BoxShadow::new(px(0.), px(1.), shade).blur_radius(px(2.)).spread_radius(px(-1.)),
    ];
    window.paint_drop_shadows(bounds, corners, &shadows);
    window.paint_quad(fill(bounds, color).corner_radii(corners));
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn after(start: Instant, millis: u64) -> Instant {
        start + Duration::from_millis(millis)
    }

    #[test]
    fn a_spring_arrives_without_swinging_past_its_target() {
        let start = Instant::now();
        let mut spring = Spring::new(0., 40.);
        spring.send(1., start);
        let values: Vec<f32> = (0..=20).map(|step| spring.value(after(start, step * 10))).collect();
        assert_eq!(values[0], 0.);
        assert!(values.is_sorted(), "{values:?}");
        assert_eq!((values[20], spring.moves(after(start, 200))), (1., false));
        assert!(values[10] > 0.9);
    }

    #[test]
    fn a_thrown_spring_is_fastest_in_the_beginning() {
        let start = Instant::now();
        let mut spring = Spring::new(0., 40.);
        spring.throw(0.4, 1., start);
        let value = |millis| spring.value(after(start, millis));
        assert!((value(0) - 0.4).abs() < 1e-5);
        assert!(value(10) - value(0) > value(20) - value(10));
        assert!(value(60) > 0.94);
    }

    #[test]
    fn turning_around_keeps_place_and_speed() {
        let start = Instant::now();
        let mut spring = Spring::new(0., 40.);
        spring.send(1., start);
        let turn = after(start, 30);
        let (value, speed) = spring.at(turn);
        spring.send(0., turn);
        assert!((spring.at(turn).0 - value).abs() < 1e-5 && (spring.at(turn).1 - speed).abs() < 1e-3);
        // It still moves on for a moment before it comes back.
        assert!(spring.value(after(start, 35)) > value);
        assert_eq!(spring.value(after(start, 300)), 0.);
    }

    #[test]
    fn a_jump_does_not_move() {
        let start = Instant::now();
        let mut spring = Spring::new(0., 40.);
        spring.send(1., start);
        spring.jump(0.5);
        assert_eq!((spring.value(after(start, 5)), spring.moves(after(start, 5))), (0.5, false));
    }

    fn tab(left: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(left), px(4.)), size(px(50.), px(30.)))
    }

    #[test]
    fn a_highlight_glides_and_stretches() {
        let (start, origin) = (Instant::now(), Point::default());
        let mut track = Track { chosen: Some((1, tab(0.))), ..Track::default() };
        assert_eq!(track.step(origin, start, true), Some((tab(0.), false)));
        track.chosen = Some((2, tab(100.)));
        assert_eq!(track.step(origin, start, true), Some((tab(0.), true)));
        let (bounds, moves) = track.step(origin, after(start, 40), true).unwrap();
        assert!(moves && bounds.left() > px(0.) && bounds.right() < px(150.));
        assert!(bounds.size.width > px(60.), "{bounds:?}");
        assert_eq!(track.step(origin, after(start, 300), true), Some((tab(100.), false)));
    }

    #[test]
    fn a_highlight_follows_its_container_at_once() {
        let start = Instant::now();
        let mut track = Track { chosen: Some((1, tab(0.))), ..Track::default() };
        track.step(Point::default(), start, true);
        let moved = point(px(30.), px(-12.));
        track.chosen = Some((1, tab(0.) + moved));
        assert_eq!(track.step(moved, start, true), Some((tab(0.) + moved, false)));
    }

    #[test]
    fn without_animations_a_highlight_jumps() {
        let start = Instant::now();
        let mut track = Track { chosen: Some((1, tab(0.))), ..Track::default() };
        track.step(Point::default(), start, false);
        track.chosen = Some((2, tab(100.)));
        assert_eq!(track.step(Point::default(), start, false), Some((tab(100.), false)));
    }
}
