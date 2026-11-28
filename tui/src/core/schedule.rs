//! When to ask the guard again.

use std::time::Duration;

/// Longest wait between tries while the guard keeps failing.
pub const MAX_BACKOFF: Duration = Duration::from_secs(30);

/// `every` after a success; doubling per failure in a row, capped at `MAX_BACKOFF`.
pub fn next_poll(every: Duration, failures: u32) -> Duration {
    every
        .saturating_mul(1 << failures.min(16))
        .min(MAX_BACKOFF.max(every))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doubles_per_failure_up_to_the_cap() {
        let s = Duration::from_secs;
        assert_eq!(next_poll(s(2), 0), s(2));
        assert_eq!(next_poll(s(2), 1), s(4));
        assert_eq!(next_poll(s(2), 3), s(16));
        assert_eq!(next_poll(s(2), 4), s(30));
        assert_eq!(next_poll(s(2), 40), s(30));
        assert_eq!(next_poll(s(60), 2), s(60));
    }
}
