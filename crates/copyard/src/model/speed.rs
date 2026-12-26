//! How long the panel takes to open on this computer. The settings show it, and it goes nowhere
//! else, not even to the disk.

use std::{collections::VecDeque, time::Duration};

/// How many openings are remembered.
const LAST: usize = 30;

/// How long the last openings of the panel took, the newest at the end.
#[derive(Default)]
pub struct Openings(VecDeque<Duration>);

impl Openings {
    pub fn add(&mut self, took: Duration) {
        self.0.push_back(took);
        if self.0.len() > LAST {
            self.0.pop_front();
        }
    }

    /// The one in the middle, so that one that was slow or quick by chance does not count.
    pub fn usual(&self) -> Option<Duration> {
        let mut sorted: Vec<Duration> = self.0.iter().copied().collect();
        sorted.sort_unstable();
        sorted.get(sorted.len() / 2).copied()
    }

    /// The newest ones that fit into `time` one after the other, or only the newest.
    pub fn within(&self, time: Duration) -> impl Iterator<Item = Duration> {
        let mut left = time;
        let fits = |took: &&Duration| {
            let rest = left.checked_sub(**took);
            left = rest.unwrap_or_default();
            rest.is_some()
        };
        let count = self.0.iter().rev().take_while(fits).count().max(1);
        self.0.range(self.0.len().saturating_sub(count)..).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn openings(milliseconds: impl IntoIterator<Item = u64>) -> Openings {
        let mut openings = Openings::default();
        milliseconds.into_iter().for_each(|took| openings.add(Duration::from_millis(took)));
        openings
    }

    fn within(openings: &Openings, time: u64) -> Vec<u128> {
        openings.within(Duration::from_millis(time)).map(|took| took.as_millis()).collect()
    }

    #[test]
    fn the_usual_time_does_not_follow_a_slow_one() {
        assert_eq!(Openings::default().usual(), None);
        assert_eq!(openings([9]).usual(), Some(Duration::from_millis(9)));
        assert_eq!(openings([700, 9, 11, 10, 12]).usual(), Some(Duration::from_millis(11)));
    }

    #[test]
    fn the_newest_ones_that_fit_are_shown() {
        assert!(within(&Openings::default(), 1000).is_empty());
        assert_eq!(within(&openings([500, 300, 400, 200]), 1000), [300, 400, 200]);
        assert_eq!(within(&openings([10, 1200]), 1000), [1200], "it did not even fit alone");
        assert_eq!(within(&openings([500, 500]), 1000), [500, 500]);
        assert_eq!(within(&openings(0..50), 100_000).len(), LAST);
    }
}
