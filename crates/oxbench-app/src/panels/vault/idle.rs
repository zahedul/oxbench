//! How long the vault has gone unused, counting time the computer spent asleep. A monotonic
//! clock alone isn't enough: on macOS it stops during sleep, so a vault left open overnight
//! would wake up still unlocked.

use std::time::{Duration, Instant, SystemTime};

/// A wall-clock gap this much longer than the monotonic one means the computer slept.
const SLEEP_GAP: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Idle {
    pub elapsed: Duration,
    pub has_slept: bool,
}

pub struct IdleClock {
    since: Instant,
    since_wall: SystemTime,
}

impl IdleClock {
    pub fn new() -> Self {
        Self {
            since: Instant::now(),
            since_wall: SystemTime::now(),
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn idle(&self) -> Idle {
        self.idle_at(Instant::now(), SystemTime::now())
    }

    /// The longer of the two clocks. A wall clock set backwards counts as no time.
    fn idle_at(&self, now: Instant, now_wall: SystemTime) -> Idle {
        let monotonic = now.saturating_duration_since(self.since);
        let wall = now_wall.duration_since(self.since_wall).unwrap_or_default();
        Idle {
            elapsed: monotonic.max(wall),
            has_slept: wall.saturating_sub(monotonic) >= SLEEP_GAP,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock_at(since: Instant, since_wall: SystemTime) -> IdleClock {
        IdleClock { since, since_wall }
    }

    #[test]
    fn time_asleep_counts_as_idle() {
        let start = Instant::now();
        let wall = SystemTime::now();
        let clock = clock_at(start, wall);
        let awake = clock.idle_at(
            start + Duration::from_secs(60),
            wall + Duration::from_secs(61),
        );
        assert_eq!(awake.elapsed, Duration::from_secs(61));
        assert!(!awake.has_slept);

        let woke = clock.idle_at(
            start + Duration::from_secs(60),
            wall + Duration::from_hours(8),
        );
        assert_eq!(woke.elapsed, Duration::from_hours(8));
        assert!(woke.has_slept);
    }

    #[test]
    fn a_clock_set_backwards_falls_back_to_the_monotonic_time() {
        let start = Instant::now();
        let wall = SystemTime::now();
        let idle = clock_at(start, wall).idle_at(
            start + Duration::from_secs(90),
            wall - Duration::from_hours(1),
        );
        assert_eq!(idle.elapsed, Duration::from_secs(90));
        assert!(!idle.has_slept);
    }
}
