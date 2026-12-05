//! #71: a turn's divider shows the tokens the agent reported, and none when it reported none. Claude Code ends an
//! interrupted turn with every usage count at 0 (T3's recorded message_steering transcript), even after a long
//! streamed reply that cost money, so "0 in · 0 out" beside a cost is never real.

use skyelab_agent::Usage;
use skyelab_agent::timeline::cards::{divider_text, elapsed};

#[test]
fn zero_counts_are_left_out_beside_a_cost() {
    let zero = Some(Usage {
        input: 0,
        output: 0,
    });
    assert_eq!(
        divider_text("Stopped after", 20.0, zero, 0.0542),
        "Stopped after 20s · $0.0542",
        "BUG: 0 in · 0 out next to a real cost"
    );
    assert_eq!(
        divider_text("Stopped after", 0.1, zero, 0.0),
        "Stopped after 1s"
    );
}

#[test]
fn reported_counts_still_show() {
    let some = Some(Usage {
        input: 12_300,
        output: 175,
    });
    assert_eq!(
        divider_text("Worked for", 4.2, some, 0.0421),
        "Worked for 4s · 12.3k in · 175 out · $0.0421"
    );
    // Output alone is still a report (a cached turn can bill no new input).
    let out_only = Some(Usage {
        input: 0,
        output: 80,
    });
    assert_eq!(
        divider_text("Worked for", 1.0, out_only, 0.0),
        "Worked for 1s · 0 in · 80 out"
    );
}

/// #288: a long turn read "Worked for 193.8s"; it says minutes, as the live "Working for" timer does.
#[test]
fn a_long_turn_reads_in_minutes() {
    assert_eq!(
        divider_text("Worked for", 193.8, None, 0.0),
        "Worked for 3m 14s"
    );
    assert_eq!(
        divider_text("Worked for", 42.4, None, 0.0),
        "Worked for 42s"
    );
}

#[test]
fn elapsed_reads_in_minutes_past_a_minute() {
    assert_eq!(elapsed(-5), "0s");
    assert_eq!(elapsed(59_999), "59s");
    assert_eq!(elapsed(193_800), "3m 13s");
    assert_eq!(elapsed(3_600_000 + 5 * 60_000), "1h 05m");
}
