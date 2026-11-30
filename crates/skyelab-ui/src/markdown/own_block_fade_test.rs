//! Acceptance (.agent/plans/2026-11-30-t3-chat-feel.md), criterion 6: T3's stream fade. A block that starts fades in
//! over 600 ms as one piece, and text the stream adds to it while it fades joins that same fade (T3 fades the new
//! block's element, so text growing inside it is at the element's opacity). Text added to a block whose fade has
//! ended shows at once: there is no per-word fade. A finished reply or Reduce Motion shows at once.

use super::own::fade::Fade;
use super::own::stream_fade;
use std::ops::Range;
use std::time::{Duration, Instant};

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

/// The alpha `frame` gives the byte at `at`, 1.0 when no range covers it.
fn alpha(frame: &Option<Vec<(Range<usize>, f32)>>, at: usize) -> f32 {
    frame
        .as_ref()
        .and_then(|f| f.iter().find(|(r, _)| r.contains(&at)).map(|(_, a)| *a))
        .unwrap_or(1.0)
}

#[test]
fn a_reply_fades_in_over_600_ms() {
    assert_eq!(stream_fade(true).fade, ms(600));
    assert_eq!(stream_fade(false).fade, Duration::ZERO);
}

#[test]
fn a_new_block_fades_in_as_one_piece() {
    let t0 = Instant::now();
    let mut fade = Fade::new(stream_fade(true));
    fade.record("", "Hello brave new world", t0);
    let start = fade.frame(t0, false);
    for b in [0, 6, 12, 16] {
        assert!(
            alpha(&start, b) < 0.01,
            "every word starts transparent (byte {b})"
        );
    }
    let mid = fade.frame(t0 + ms(300), false);
    let a = alpha(&mid, 0);
    assert!(a > 0.05 && a < 0.95, "halfway through its fade: {a}");
    for b in [6, 12, 16] {
        assert!(
            (alpha(&mid, b) - a).abs() < 0.001,
            "one piece: byte {b} at the same alpha"
        );
    }
    assert!(
        fade.frame(t0 + ms(600), false).is_none(),
        "done after 600 ms"
    );
}

#[test]
fn text_added_while_a_block_fades_joins_its_fade() {
    let t0 = Instant::now();
    let mut fade = Fade::new(stream_fade(true));
    fade.record("", "Hello", t0);
    fade.record("Hello", "Hello brave", t0 + ms(300));
    let mid = fade.frame(t0 + ms(300), false);
    let a = alpha(&mid, 0);
    assert!(a > 0.05, "the block is partway in: {a}");
    assert!(
        (alpha(&mid, 7) - a).abs() < 0.001,
        "the added word takes the block's alpha, not a fade of its own: {} vs {a}",
        alpha(&mid, 7)
    );
    assert!(
        fade.frame(t0 + ms(600), false).is_none(),
        "the added text ends with the block's fade"
    );
}

#[test]
fn text_added_after_the_fade_shows_at_once() {
    let t0 = Instant::now();
    let mut fade = Fade::new(stream_fade(true));
    fade.record("", "Hello", t0);
    assert!(fade.frame(t0 + ms(700), false).is_none());
    fade.record("Hello", "Hello brave new world", t0 + ms(700));
    assert!(
        fade.frame(t0 + ms(700), false).is_none(),
        "no word fade: a growing paragraph shows its new words at once"
    );
}

#[test]
fn reduce_motion_and_a_finished_reply_show_at_once() {
    let t0 = Instant::now();
    let mut live = Fade::new(stream_fade(true));
    live.record("", "Hello", t0);
    assert!(live.frame(t0, true).is_none(), "Reduce Motion");
    let mut done = Fade::new(stream_fade(false));
    done.record("", "Hello", t0);
    assert!(done.frame(t0, false).is_none(), "a finished reply");
}

/// A block that starts after the one before has faded gets a fade of its own (the per-leaf state keeps each block's
/// fade), while the shown block stays solid.
#[test]
fn a_later_block_gets_its_own_fade() {
    let t0 = Instant::now();
    let mut first = Fade::new(stream_fade(true));
    first.record("", "Hello", t0);
    assert!(
        first.frame(t0 + ms(700), false).is_none(),
        "the first block is in"
    );
    first.record("Hello", "Hello again", t0 + ms(700));
    assert!(
        first.frame(t0 + ms(700), false).is_none(),
        "and stays solid as it grows"
    );
    let mut next = Fade::new(stream_fade(true));
    next.record("", "Next block", t0 + ms(700));
    assert!(
        alpha(&next.frame(t0 + ms(700), false), 0) < 0.01,
        "the next block starts transparent"
    );
    let mid = alpha(&next.frame(t0 + ms(1000), false), 0);
    assert!(
        mid > 0.05 && mid < 0.95,
        "and is halfway in 300 ms later: {mid}"
    );
}
