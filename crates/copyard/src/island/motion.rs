//! How the island moves. Every value has a spring of its own, and [`Motion::pose`] says what
//! they add up to at any moment.

use std::time::{Duration, Instant};

use super::place::{Place, Shape};
use crate::ui::spring::{Feel, Spring, feel};

/// Drops out of the edge, goes a hair too far and sits.
const ARRIVE: Feel = feel(900., 0.77);
/// Faster than it came, and without a swing.
const LEAVE: Feel = feel(1700., 1.);
/// From one size to another.
const STRETCH: Feel = feel(720., 0.82);
/// One line takes the place of another.
const ROLL: Feel = feel(900., 0.88);
const APPEAR: Feel = feel(2000., 1.);
const VANISH: Feel = feel(5200., 1.);
/// The pocket gives way under a card and swings back.
const DIP: Feel = feel(1300., 0.4);
const DIP_SPEED: f32 = 150.;

/// The island widens a moment after it began to drop, so it is a drop first.
const WIDEN_AFTER: Duration = Duration::from_millis(14);
/// Leaving, it is up and away before it gets narrow, so the words are not squeezed.
const NARROW_AFTER: Duration = Duration::from_millis(36);
const WORDS_AFTER: Duration = Duration::from_millis(45);
/// A card starts to fall when its pocket can be seen.
const CARD_AFTER: Duration = Duration::from_millis(80);
const CARD_AFTER_ROLL: Duration = Duration::from_millis(30);
const FALL: Duration = Duration::from_millis(150);
/// The card before it sinks out of sight in this time.
const SINK: Duration = Duration::from_millis(110);
/// A card that lay deep in the pocket needs this long to look out again.
const RISE: Duration = Duration::from_millis(190);
/// And this long to be out of the pocket and out of sight.
const LEAP: Duration = Duration::from_millis(190);
/// The stitch needs this long around the seam.
const STITCH: Duration = Duration::from_millis(380);
/// How long the light of the last stitch needs to go.
const UNSTITCH: Duration = Duration::from_millis(140);

/// After this long nothing of a leaving island is left.
pub const GONE_AFTER: Duration = Duration::from_millis(190);

/// Width and height of the content.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug)]
pub struct Motion {
    /// Without movement, only fading, for people who asked for less of it.
    pub calm: bool,
    place: Place,
    /// From 0, behind the edge of the screen, to 1.
    shown: Spring,
    width: Spring,
    height: Spring,
    /// The width the words and the pocket are set for. They stand still while the island
    /// comes in and widens around them. Later they move along with it.
    seat: Spring,
    /// 0 with the pocket at the right end, 1 with it at the left.
    side: Spring,
    words: Spring,
    /// From the last line, 0, to this one, 1.
    roll: Spring,
    /// The second row.
    open: Spring,
    fade: Spring,
    /// How far the pocket is pushed down, in pixels.
    dip: Spring,
    /// From the last colour of the pocket, 0, to its new one, 1.
    dye: Spring,
    /// What the newest card does, and since when. `None` when it lies in the pocket.
    card: Option<(Act, Instant)>,
    /// When the card before it began to sink.
    sinks: Option<Instant>,
    /// When the stitch began to run. `None` when the seam is lit already.
    stitch: Option<Instant>,
    /// When the light of the stitch before it began to go.
    unstitch: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    /// Into the pocket, from above.
    Falls,
    /// It was in there already and looks out.
    Rises,
    /// Out of the pocket.
    Leaps,
}

impl Act {
    fn time(self) -> Duration {
        match self {
            Act::Falls => FALL,
            Act::Rises => RISE,
            Act::Leaps => LEAP,
        }
    }
}

/// The island at one moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub shape: Shape,
    pub opacity: f32,
    pub seat: f32,
    pub side: f32,
    pub words: f32,
    pub roll: f32,
    pub open: f32,
    pub pocket: Pocket,
}

/// The pocket and the newest card in it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pocket {
    pub dip: f32,
    /// Where the newest card is: 0 in its place, 1 out of sight above the pocket, -1 out of
    /// sight in it.
    pub raised: f32,
    /// Whether that card is on its way out, or gone.
    pub leaps: bool,
    /// From 0 to 1 while the card before it sinks out of sight.
    pub sunk: f32,
    /// How far the stitch came around the seam, from 0 to 1, and how bright the rest of the
    /// seam still is.
    pub stitch: f32,
    pub rest: f32,
    /// How much of its new colour it has.
    pub dye: f32,
}

impl Motion {
    pub fn new(place: Place) -> Motion {
        let still = Spring::at_rest(0.);
        Motion {
            calm: false,
            place,
            shown: still,
            width: Spring::at_rest(place.tucked_width()),
            height: Spring::at_rest(place.layout().row),
            seat: still,
            side: still,
            words: still,
            roll: Spring::at_rest(1.),
            open: still,
            fade: still,
            dip: still,
            dye: Spring::at_rest(1.),
            card: None,
            sinks: None,
            stitch: None,
            unstitch: None,
        }
    }

    pub fn place(&self) -> Place {
        self.place
    }

    /// Is gone at once, and comes back at another place.
    pub fn hide_at(&mut self, place: Place) {
        *self = Motion { calm: self.calm, ..Motion::new(place) };
    }

    /// Whether it is on its way in, or there.
    pub fn is_shown(&self) -> bool {
        self.shown.target() == 1.
    }

    /// Whether nothing of it can be seen.
    pub fn is_gone(&self, now: Instant) -> bool {
        let hidden = if self.calm { self.fade.share(now) } else { self.shown.share(now) };
        !self.is_shown() && hidden < 0.02
    }

    /// Whether every later moment looks like this one.
    pub fn is_settled(&self, now: Instant) -> bool {
        let springs = [
            &self.shown,
            &self.width,
            &self.height,
            &self.seat,
            &self.side,
            &self.words,
            &self.roll,
            &self.open,
            &self.fade,
            &self.dip,
            &self.dye,
        ];
        let over = |since: Option<Instant>, time| since.is_none_or(|since| now >= since + time);
        springs.iter().all(|spring| spring.is_settled(now))
            && self.card.is_none_or(|(act, since)| now >= since + act.time())
            && over(self.stitch, STITCH)
    }

    /// Comes in with content of this size, on this place.
    pub fn arrive(&mut self, place: Place, size: Size, side: f32, now: Instant) {
        self.hide_at(place);
        self.seat.jump(size.width);
        self.side.jump(side);
        self.go(|motion| &mut motion.shown, 1., ARRIVE, Duration::ZERO, now);
        self.go(|motion| &mut motion.height, size.height, ARRIVE, Duration::ZERO, now);
        self.go(|motion| &mut motion.width, size.width, ARRIVE, WIDEN_AFTER, now);
        self.go(|motion| &mut motion.words, 1., APPEAR, WORDS_AFTER, now);
        self.fade.aim(1., APPEAR, now);
        if !self.calm {
            self.fade.jump(1.);
        }
    }

    /// Something else takes the place of what it shows. While it is leaving, it turns around
    /// where it is.
    pub fn roll(&mut self, size: Size, side: f32, now: Instant) {
        self.roll.jump(0.);
        self.go(|motion| &mut motion.roll, 1., ROLL, Duration::ZERO, now);
        self.go(|motion| &mut motion.side, side, STRETCH, Duration::ZERO, now);
        self.stretch(size, false, now);
        if !self.is_shown() {
            self.go(|motion| &mut motion.shown, 1., ARRIVE, Duration::ZERO, now);
            self.go(|motion| &mut motion.words, 1., APPEAR, Duration::ZERO, now);
            self.fade.aim(1., APPEAR, now);
        }
    }

    /// Changes its size and opens or closes the second row, all in one movement.
    pub fn stretch(&mut self, size: Size, open: bool, now: Instant) {
        let share = if open { 1. } else { 0. };
        self.go(|motion| &mut motion.width, size.width, STRETCH, Duration::ZERO, now);
        self.go(|motion| &mut motion.height, size.height, STRETCH, Duration::ZERO, now);
        self.go(|motion| &mut motion.seat, size.width, STRETCH, Duration::ZERO, now);
        self.go(|motion| &mut motion.open, share, STRETCH, Duration::ZERO, now);
    }

    pub fn leave(&mut self, now: Instant) {
        if self.calm {
            self.shown = Spring::at_rest(0.);
            self.fade.aim(0., APPEAR, now);
            return;
        }
        self.shown.aim(0., LEAVE, now);
        self.width.aim_after(NARROW_AFTER, self.place.tucked_width(), LEAVE, now);
        self.words.aim(0., VANISH, now);
    }

    /// A card falls into the pocket: it gives way, and the stitch runs around the seam.
    pub fn drop_card(&mut self, now: Instant) {
        let rolls = !self.roll.is_settled(now);
        let falls = now + if rolls { CARD_AFTER_ROLL } else { CARD_AFTER };
        self.act(Act::Falls, falls, rolls, now);
        if !self.calm {
            self.dip.hit(DIP_SPEED, DIP, falls + FALL);
            self.stitch = Some(falls + FALL);
            self.unstitch = rolls.then_some(now);
        }
    }

    /// The pocket has this card already: it looks out for a moment.
    pub fn show_card(&mut self, now: Instant) {
        let rolls = !self.roll.is_settled(now);
        let rises = now + if rolls { CARD_AFTER_ROLL } else { CARD_AFTER };
        self.act(Act::Rises, rises, rolls, now);
        if !self.calm {
            self.dip.hit(DIP_SPEED * -0.45, DIP, rises);
        }
    }

    /// The next card of a stack leaves the pocket, and pulls at it a little.
    pub fn take_card(&mut self, now: Instant) {
        self.act(Act::Leaps, now, false, now);
        if !self.calm {
            self.dip.hit(DIP_SPEED * -0.45, DIP, now);
        }
    }

    fn act(&mut self, act: Act, since: Instant, sinks: bool, now: Instant) {
        self.card = (!self.calm).then_some((act, since));
        self.sinks = (sinks && !self.calm).then_some(now);
        (self.stitch, self.unstitch) = (None, None);
    }

    /// Only the stitch runs, as for a clip that found its folder.
    pub fn stitch(&mut self, now: Instant) {
        if self.calm {
            return;
        }
        // Not before the card is in the pocket.
        let lands = self.card.map_or(now, |(act, since)| now.max(since + act.time()));
        self.stitch = Some(lands);
        self.unstitch = Some(now);
        self.dip.hit(DIP_SPEED * 0.6, DIP, lands);
    }

    /// The pocket changes its colour.
    pub fn dye(&mut self, now: Instant) {
        self.dye.jump(0.);
        self.go(|motion| &mut motion.dye, 1., STRETCH, Duration::ZERO, now);
    }

    fn go(
        &mut self,
        spring: fn(&mut Motion) -> &mut Spring,
        to: f32,
        feel: Feel,
        wait: Duration,
        now: Instant,
    ) {
        let calm = self.calm;
        let spring = spring(self);
        if calm { spring.jump(to) } else { spring.aim_after(wait, to, feel, now) }
    }

    pub fn pose(&self, now: Instant) -> Pose {
        let shown = if self.calm { 1. } else { self.shown.value(now) };
        let passed = |since: Option<Instant>, time: Duration| {
            since.map_or(1., |since| {
                (now.saturating_duration_since(since).as_secs_f32() / time.as_secs_f32()).min(1.)
            })
        };
        let run = passed(self.stitch, STITCH);
        let (act, share) =
            self.card.map_or((None, 1.), |(act, since)| (Some(act), passed(Some(since), act.time())));
        let raised = match act {
            // Falls faster and faster.
            Some(Act::Falls) => 1. - share.powi(2),
            Some(Act::Rises) => -(1. - share).powi(2),
            Some(Act::Leaps) => share.powi(2),
            None => 0.,
        };
        Pose {
            shape: self.place.shape(shown, self.width.value(now), self.height.value(now)),
            opacity: if self.calm { self.fade.share(now) } else { 1. },
            seat: self.seat.value(now),
            side: self.side.value(now),
            words: self.words.share(now),
            roll: self.roll.value(now),
            open: self.open.value(now),
            pocket: Pocket {
                dip: self.dip.value(now),
                raised,
                leaps: act == Some(Act::Leaps),
                sunk: passed(self.sinks, SINK).powi(2),
                // Starts quickly and comes to its end slowly.
                stitch: 1. - (1. - run).powi(2),
                rest: self.unstitch.map_or(0., |_| 1. - passed(self.unstitch, UNSTITCH)),
                dye: self.dye.share(now),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use copyard_core::settings::IslandLook;

    use super::{super::place::ROW, *};

    const SIZE: Size = Size { width: 320., height: ROW };

    fn after(start: Instant, milliseconds: u64) -> Instant {
        start + Duration::from_millis(milliseconds)
    }

    /// A pill, which comes from behind the edge.
    fn floating() -> Place {
        Place::default().with_look(IslandLook::Floating)
    }

    fn arrived(start: Instant) -> Motion {
        arrived_at(floating(), start)
    }

    fn arrived_at(place: Place, start: Instant) -> Motion {
        let mut motion = Motion::new(place);
        motion.arrive(place, SIZE, 0., start);
        motion.drop_card(start);
        motion
    }

    /// The first millisecond at which `done` holds and keeps holding.
    fn time_until(motion: &Motion, start: Instant, done: impl Fn(Pose) -> bool) -> u64 {
        (0..2000).rev().find(|time| !done(motion.pose(after(start, *time)))).map_or(0, |time| time + 1)
    }

    #[test]
    fn everything_is_readable_in_a_fifth_of_a_second() {
        let start = Instant::now();
        let motion = arrived(start);
        let readable = |pose: Pose| pose.words > 0.9 && (pose.shape.width - SIZE.width).abs() < 8.;
        let time = time_until(&motion, start, readable);
        assert!(time < 200, "{time} ms");
        assert!(motion.is_settled(after(start, 1200)));
    }

    #[test]
    fn leaving_is_faster_than_arriving() {
        let start = Instant::now();
        let mut motion = arrived(start);
        let arriving = time_until(&motion, start, |pose| (pose.shape.top - 8.).abs() < 3.);
        let turn = after(start, 1800);
        motion.leave(turn);
        let leaving = time_until(&motion, turn, |pose| pose.shape.bottom() < 3.);
        assert!(leaving < arriving, "{leaving} ms against {arriving} ms");
        assert!(motion.is_gone(turn + GONE_AFTER));
        assert!(motion.pose(turn + GONE_AFTER).shape.bottom() < 0.);
        assert!(motion.is_settled(after(turn, 900)));
    }

    #[test]
    fn it_grows_out_of_the_edge_and_back() {
        let start = Instant::now();
        let mut motion = arrived_at(Place::default(), start);
        assert_eq!(motion.pose(start).shape.bottom(), 0.);
        assert!((0..1200).all(|time| motion.pose(after(start, time)).shape.top == 0.), "it never lets go");
        let arriving = time_until(&motion, start, |pose| (pose.shape.bottom() - ROW).abs() < 3.);
        let turn = after(start, 1800);
        motion.leave(turn);
        let leaving = time_until(&motion, turn, |pose| pose.shape.bottom() < 3.);
        assert!(leaving < arriving, "{leaving} ms against {arriving} ms");
        // Less than one pixel, on every screen there is.
        assert!(motion.pose(turn + GONE_AFTER).shape.bottom() < 0.2);
    }

    #[test]
    fn a_copy_turns_it_around_where_it_is() {
        let start = Instant::now();
        let mut motion = arrived(start);
        let leaves = after(start, 1800);
        motion.leave(leaves);
        let turn = after(leaves, 40);
        let before = motion.pose(turn).shape;
        assert!(before.top < 8. && before.bottom() > 0.);
        motion.roll(Size { width: 200., height: ROW }, 0., turn);
        let now = motion.pose(turn).shape;
        assert!((now.top - before.top).abs() < 0.01 && (now.width - before.width).abs() < 0.01);
        let end = motion.pose(after(turn, 800));
        assert!((end.shape.width - 200.).abs() < 0.1 && (end.shape.top - 8.).abs() < 0.1);
        assert!(motion.is_shown() && end.words > 0.99);
    }

    #[test]
    fn a_second_copy_rolls_in_without_a_jump_of_the_shape() {
        let start = Instant::now();
        let mut motion = arrived(start);
        let next = after(start, 70);
        let before = motion.pose(next);
        motion.roll(Size { width: 180., height: ROW }, 0., next);
        motion.drop_card(next);
        let now = motion.pose(next);
        assert!((now.shape.width - before.shape.width).abs() < 0.01);
        assert!((now.seat - before.seat).abs() < 0.01);
        assert_eq!((now.roll, now.pocket.raised, now.pocket.sunk), (0., 1., 0.));
        assert_eq!(motion.pose(after(next, 120)).pocket.sunk, 1.);
    }

    #[test]
    fn a_card_falls_then_the_pocket_gives_way_then_the_stitch_runs() {
        let start = Instant::now();
        let motion = arrived(start);
        let lands = CARD_AFTER.as_millis() as u64 + FALL.as_millis() as u64;
        assert_eq!(motion.pose(after(start, 60)).pocket.raised, 1.);
        let landing = motion.pose(after(start, lands)).pocket;
        assert_eq!((landing.raised, landing.dip, landing.stitch), (0., 0., 0.));
        assert!(motion.pose(after(start, lands + 30)).pocket.dip > 1.);
        assert!(motion.pose(after(start, lands + 150)).pocket.stitch > 0.3);
        let end = motion.pose(after(start, 1200)).pocket;
        assert_eq!((end.raised, end.stitch), (0., 1.));
        assert!(end.dip.abs() < 0.01);
    }

    #[test]
    fn a_card_looks_out_or_leaves() {
        let start = Instant::now();
        let mut motion = arrived(start);
        let again = after(start, 900);
        motion.show_card(again);
        assert_eq!(motion.pose(again).pocket.raised, -1.);
        assert_eq!(motion.pose(after(again, 400)).pocket.raised, 0.);
        let taken = after(again, 900);
        motion.take_card(taken);
        assert_eq!(motion.pose(taken).pocket.raised, 0.);
        let gone = motion.pose(after(taken, 400)).pocket;
        assert_eq!((gone.raised, gone.leaps), (1., true));
        assert!(motion.is_settled(after(taken, 900)));
    }

    #[test]
    fn opening_is_one_movement() {
        let start = Instant::now();
        let mut motion = arrived(start);
        let opens = after(start, 700);
        motion.stretch(Size { width: 400., height: 2. * ROW }, true, opens);
        for time in [0, 30, 60, 90, 120, 200, 400] {
            let pose = motion.pose(after(opens, time));
            let (by_width, by_height) = ((pose.shape.width - 320.) / 80., (pose.shape.height - ROW) / ROW);
            assert!((by_width - by_height).abs() < 0.02, "{time} ms: {by_width} and {by_height}");
            assert!((by_height - pose.open).abs() < 0.02);
            assert!((pose.seat - pose.shape.width).abs() < 0.5);
        }
    }

    #[test]
    fn less_motion_means_none() {
        let start = Instant::now();
        let mut motion = Motion { calm: true, ..Motion::new(floating()) };
        motion.arrive(floating(), SIZE, 0., start);
        motion.drop_card(start);
        let first = motion.pose(start);
        let last = motion.pose(after(start, 900));
        assert_eq!((first.shape, first.pocket, first.words), (last.shape, last.pocket, last.words));
        assert_eq!((first.opacity, last.opacity), (0., 1.));
        motion.leave(after(start, 900));
        assert_eq!(motion.pose(after(start, 950)).shape, last.shape);
        assert!(motion.is_gone(after(start, 900) + GONE_AFTER));
    }
}
