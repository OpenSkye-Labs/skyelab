//! Own UI kit, stage 7d-1, criterion 5, as changed by .agent/plans/2026-11-30-t3-chat-feel.md (criterion 6): our stream
//! fade is T3's. A leaf that starts fades in as one piece over 600 ms, ease-out (cubic-bezier 0, 0, 0.58, 1); what the
//! stream adds while it fades is at the same alpha; a leaf already shown doesn't fade again when text is added to it
//! or replaced (only an emptied leaf that fills again starts over); a finished reply or reduce motion shows at once.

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

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

#[test]
fn a_new_leaf_follows_the_ease_out_curve() {
    let t0 = Instant::now();
    let mut fade = Fade::new(stream_fade(true));
    fade.record("", "Hello brave new world", t0);
    let mut at = |t| fade.frame(t0 + ms(t), false);
    assert!(close(alpha(&at(0), 0), 0.0), "it starts transparent");
    let mid = at(300);
    assert!(
        close(alpha(&mid, 0), 0.6846),
        "half its time, CSS ease-out: {}",
        alpha(&mid, 0)
    );
    assert!(
        close(alpha(&mid, 20), 0.6846),
        "the last byte with the first"
    );
    assert!(at(599).is_some(), "still fading at 599 ms");
    assert!(at(600).is_none(), "done at 600 ms");
}

#[test]
fn a_large_leaf_fades_as_one_piece() {
    let t0 = Instant::now();
    let mut fade = Fade::new(stream_fade(true));
    let words = "w ".repeat(400);
    fade.record("", &words, t0);
    let mid = fade.frame(t0 + ms(300), false);
    assert!(close(alpha(&mid, 0), 0.6846));
    assert!(
        close(alpha(&mid, 798), 0.6846),
        "the last word fades with the first"
    );
    assert!(fade.frame(t0 + ms(600), false).is_none());
}

#[test]
fn finished_replies_and_reduce_motion_show_at_once() {
    let t0 = Instant::now();
    let mut done = Fade::new(stream_fade(false));
    done.record("", "Hello world", t0);
    assert!(
        done.frame(t0, false).is_none(),
        "a finished reply doesn't fade"
    );
    let mut live = Fade::new(stream_fade(true));
    live.record("", "Hello world", t0);
    assert!(
        live.frame(t0, true).is_none(),
        "reduce motion shows at once"
    );
    assert!(
        live.frame(t0 + ms(10), false).is_none(),
        "and a fade reduce motion ended doesn't come back"
    );
}

#[test]
fn a_change_inside_a_fading_leaf_takes_its_alpha() {
    let t0 = Instant::now();
    let mut fade = Fade::new(stream_fade(true));
    fade.record("", "**bo", t0);
    // `**bo` completing into bold `bold`: the rendered text is replaced, not appended to.
    fade.record("**bo", "bold", t0 + ms(300));
    let f = fade.frame(t0 + ms(300), false);
    for b in 0..4 {
        assert!(
            close(alpha(&f, b), 0.6846),
            "byte {b} at the leaf's alpha: {}",
            alpha(&f, b)
        );
    }
}

#[test]
fn a_shown_leaf_never_fades_again() {
    let t0 = Instant::now();
    let mut fade = Fade::new(stream_fade(true));
    fade.record("", "bold", t0);
    assert!(fade.frame(t0 + ms(600), false).is_none());
    fade.record("bold", "bold and more", t0 + ms(700));
    assert!(
        fade.frame(t0 + ms(700), false).is_none(),
        "added text shows at once"
    );
    fade.record("bold and more", "bald", t0 + ms(800));
    assert!(
        fade.frame(t0 + ms(800), false).is_none(),
        "replaced text shows at once"
    );
}

#[test]
fn an_empty_leaf_that_fills_starts_its_fade() {
    let t0 = Instant::now();
    let mut fade = Fade::new(stream_fade(true));
    fade.record("x", "", t0);
    fade.record("", "back", t0 + ms(10));
    assert!(
        fade.frame(t0 + ms(10), false).is_some(),
        "an empty leaf that fills starts its fade"
    );
}
