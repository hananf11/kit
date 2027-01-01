//! Time that keeps counting while the machine sleeps. The idle timer needs it: `Instant` stops during
//! suspend, so a laptop shut for an hour would look as if it had been idle for a moment.

use std::time::Duration;

use smithay::reexports::rustix::time::{ClockId, clock_gettime};

/// Time since boot, asleep or not.
pub(crate) fn now() -> Duration {
    let t = clock_gettime(ClockId::Boottime);
    Duration::new(
        u64::try_from(t.tv_sec).unwrap_or(0),
        u32::try_from(t.tv_nsec).unwrap_or(0),
    )
}

/// How long since the last input, given two readings of `now`.
pub(crate) fn idle_for(now: Duration, last_input: Duration) -> Duration {
    now.saturating_sub(last_input)
}

/// Whether that is long enough to lock; `None` is never.
pub(crate) fn lock_due(limit: Option<Duration>, idle: Duration) -> bool {
    limit.is_some_and(|limit| idle >= limit)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    #[test]
    fn it_never_runs_behind_the_clock_that_stops_in_suspend() {
        let monotonic = clock_gettime(ClockId::Monotonic);
        let monotonic = Duration::new(
            u64::try_from(monotonic.tv_sec).unwrap_or(0),
            u32::try_from(monotonic.tv_nsec).unwrap_or(0),
        );
        assert!(now() >= monotonic);
    }

    #[test]
    fn an_hour_asleep_is_an_hour_idle() {
        let idle = idle_for(Duration::from_secs(3600 + 10), Duration::from_secs(10));
        assert!(lock_due(Some(5 * MINUTE), idle));
    }

    #[test]
    fn a_short_while_does_not_lock() {
        assert!(!lock_due(Some(5 * MINUTE), MINUTE));
    }

    #[test]
    fn never_means_never() {
        assert!(!lock_due(None, Duration::from_secs(u32::MAX.into())));
    }

    #[test]
    fn a_reading_from_before_the_last_input_is_not_idle() {
        assert_eq!(idle_for(MINUTE, 2 * MINUTE), Duration::ZERO);
    }
}
