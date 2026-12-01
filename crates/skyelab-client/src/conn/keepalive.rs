//! Pings, and when a silent server counts as gone.

use std::time::Duration;

use tokio::time::{Instant, Interval, MissedTickBehavior};

/// The ping timer. Ticks missed while this loop was paused (a busy machine, a laptop asleep) collapse into one: the
/// resume sends one ping and the server has one interval to answer it. Burst, tokio's default, ran every overdue tick
/// at once, and they judged the server silent before it could answer.
pub(super) fn pinger(every: Duration) -> Interval {
    let mut ping = tokio::time::interval_at(Instant::now() + every, every);
    ping.set_missed_tick_behavior(MissedTickBehavior::Delay);
    ping
}

/// Whether the server counts as gone at a tick due at `due`: nothing heard for two intervals.
pub(super) fn gone(due: Instant, heard_at: Instant, every: Duration) -> bool {
    due.duration_since(heard_at) > every.saturating_mul(2)
}

#[cfg(test)]
#[path = "keepalive_test.rs"]
mod tests;
