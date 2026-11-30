//! #71: a turn's divider shows the tokens the agent reported, and none when it reported none. Claude Code ends an
//! interrupted turn with every usage count at 0 (T3's recorded message_steering transcript), even after a long
//! streamed reply that cost money, so "0 in · 0 out" beside a cost is never real.

use skyelab_agent::Usage;
use skyelab_agent::timeline::cards::divider_text;

#[test]
fn zero_counts_are_left_out_beside_a_cost() {
    let zero = Some(Usage {
        input: 0,
        output: 0,
    });
    assert_eq!(
        divider_text("Stopped after", 20.0, zero, 0.0542),
        "Stopped after 20.0s · $0.0542",
        "BUG: 0 in · 0 out next to a real cost"
    );
    assert_eq!(
        divider_text("Stopped after", 0.1, zero, 0.0),
        "Stopped after 0.1s"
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
        "Worked for 4.2s · 12.3k in · 175 out · $0.0421"
    );
    // Output alone is still a report (a cached turn can bill no new input).
    let out_only = Some(Usage {
        input: 0,
        output: 80,
    });
    assert_eq!(
        divider_text("Worked for", 1.0, out_only, 0.0),
        "Worked for 1.0s · 0 in · 80 out"
    );
}
