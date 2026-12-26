//! Values that move like something on a spring.
//!
//! Where a value is and how fast it moves comes straight from a formula, so nothing runs
//! between two frames and any moment can be drawn. A new target takes over from wherever the
//! value is, at the speed it has.

use std::time::{Duration, Instant};

use gpui::{SpringConfig, SpringState};

/// How a value moves. `stiffness` makes it fast. `damping` below 1 lets it go past its target
/// and come back, 1 takes it there without that.
pub const fn feel(stiffness: f32, damping: f32) -> Feel {
    Feel { stiffness, damping }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    stiffness: f32,
    damping: f32,
}

impl Feel {
    fn config(self) -> SpringConfig {
        SpringConfig::new(self.stiffness, self.damping * 2. * self.stiffness.sqrt(), 1.)
    }
}

/// A number that follows its target. Use one for every value that moves on its own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    feel: Feel,
    from: SpringState,
    target: f32,
    /// When it left `from`. `None` while it rests on its target.
    since: Option<Instant>,
}

/// Closer than this counts as there. In pixels nobody sees it, and as a share of one it is
/// less than one step of a colour.
const CLOSE: f32 = 0.004;

impl Spring {
    pub const fn at_rest(value: f32) -> Spring {
        Spring {
            feel: feel(1., 1.),
            from: SpringState { position: value, velocity: 0. },
            target: value,
            since: None,
        }
    }

    pub fn target(&self) -> f32 {
        self.target
    }

    fn state(&self, now: Instant) -> SpringState {
        match self.since {
            Some(since) => {
                let time = now.saturating_duration_since(since).as_secs_f32();
                self.feel.config().step(self.from, self.target, time)
            }
            None => SpringState { position: self.target, velocity: 0. },
        }
    }

    pub fn value(&self, now: Instant) -> f32 {
        self.state(now).position
    }

    /// The value as a share, for opacities and the like, which must not go past their ends.
    pub fn share(&self, now: Instant) -> f32 {
        self.value(now).clamp(0., 1.)
    }

    /// Change per second.
    #[cfg(test)]
    pub fn speed(&self, now: Instant) -> f32 {
        self.state(now).velocity
    }

    /// Whether nothing moves any more from this moment on.
    pub fn is_settled(&self, now: Instant) -> bool {
        self.since.is_none_or(|since| {
            now >= since && self.feel.config().is_settled(self.state(now), self.target, CLOSE)
        })
    }

    /// Starts towards a new target from where the value is now, without a jump in its speed.
    pub fn aim(&mut self, target: f32, feel: Feel, now: Instant) {
        self.aim_after(Duration::ZERO, target, feel, now);
    }

    /// Like [`Spring::aim`], but waits first.
    pub fn aim_after(&mut self, wait: Duration, target: f32, feel: Feel, now: Instant) {
        if self.is_settled(now) && self.target == target {
            return;
        }
        *self = Spring { feel, from: self.state(now), target, since: Some(now + wait) };
    }

    /// Hits the resting value at `when`, so it swings away and comes back.
    pub fn hit(&mut self, speed: f32, feel: Feel, when: Instant) {
        let from = SpringState { position: self.target, velocity: speed };
        *self = Spring { feel, from, target: self.target, since: Some(when) };
    }

    /// Is there at once.
    pub fn jump(&mut self, value: f32) {
        *self = Spring::at_rest(value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOFT: Feel = feel(900., 0.75);

    fn after(start: Instant, milliseconds: u64) -> Instant {
        start + Duration::from_millis(milliseconds)
    }

    #[test]
    fn it_arrives_and_rests() {
        let start = Instant::now();
        let mut spring = Spring::at_rest(0.);
        assert!(spring.is_settled(start));
        spring.aim(100., SOFT, start);
        assert_eq!(spring.value(start), 0.);
        assert!(!spring.is_settled(after(start, 60)));
        assert!((40. ..100.).contains(&spring.value(after(start, 60))));
        // Goes a little too far, then comes back.
        assert!(spring.value(after(start, 160)) > 100.);
        assert!(spring.is_settled(after(start, 900)));
        assert!((spring.value(after(start, 900)) - 100.).abs() < CLOSE);
    }

    #[test]
    fn a_new_target_keeps_place_and_speed() {
        let start = Instant::now();
        let mut spring = Spring::at_rest(0.);
        spring.aim(1., SOFT, start);
        let turn = after(start, 70);
        let (value, speed) = (spring.value(turn), spring.speed(turn));
        assert!(speed > 1.);
        spring.aim(0., feel(1600., 1.), turn);
        assert!((spring.value(turn) - value).abs() < 1e-5);
        assert!((spring.speed(turn) - speed).abs() < 1e-3);
        // It is still on its way out for a moment before it turns around.
        assert!(spring.value(after(turn, 4)) > value);
        assert!(spring.value(after(turn, 300)).abs() < CLOSE);
    }

    #[test]
    fn full_damping_never_passes_the_target() {
        let start = Instant::now();
        let mut spring = Spring::at_rest(1.);
        spring.aim(0., feel(1600., 1.), start);
        assert!((0..400).all(|time| spring.value(after(start, time)) >= 0.));
    }

    #[test]
    fn it_can_wait() {
        let start = Instant::now();
        let mut spring = Spring::at_rest(0.);
        spring.aim_after(Duration::from_millis(40), 1., SOFT, start);
        assert_eq!(spring.value(after(start, 40)), 0.);
        assert!(!spring.is_settled(after(start, 20)));
        assert!(spring.value(after(start, 80)) > 0.1);
    }

    #[test]
    fn a_hit_swings_back_to_rest() {
        let start = Instant::now();
        let mut spring = Spring::at_rest(0.);
        spring.hit(100., feel(1400., 0.4), after(start, 100));
        assert_eq!(spring.value(after(start, 100)), 0.);
        assert!(!spring.is_settled(start));
        assert!(spring.value(after(start, 130)) > 0.5);
        assert!((0..400).any(|time| spring.value(after(start, 100 + time)) < 0.));
        assert!(spring.is_settled(after(start, 900)));
    }

    #[test]
    fn aiming_at_where_it_rests_changes_nothing() {
        let mut spring = Spring::at_rest(5.);
        let before = spring;
        spring.aim(5., SOFT, Instant::now());
        assert_eq!(spring, before);
    }
}
