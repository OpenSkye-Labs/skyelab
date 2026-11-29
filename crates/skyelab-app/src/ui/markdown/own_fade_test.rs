//! Own UI kit, stage 7d-1 (.agent/plans/2026-11-29-own-ui-kit-markdown-drawing.md), criterion 5: our stream fade.
//! Characters an update adds start transparent and reach full color over 280 ms, ease-out (cubic-bezier 0, 0, 0.58,
//! 1), one unit after another 10 ms apart (a word with the white space after it, or one CJK character); an update
//! with too many units to light up within one fade fades as one chunk; a finished reply or reduce motion shows at once.

use super::own::fade::{Fade, units};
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
fn units_are_words_with_their_space_or_cjk_characters() {
    assert_eq!(units("brave new world"), vec![0..6, 6..10, 10..15]);
    let cjk = "中文 ab";
    let u = units(cjk);
    assert_eq!(&cjk[u[0].clone()], "中");
    assert_eq!(&cjk[u[1].clone()], "文 ");
    assert_eq!(&cjk[u[2].clone()], "ab");
    assert_eq!(
        units("ab中"),
        vec![0..2, 2..5],
        "a script change starts a unit"
    );
}

#[test]
fn added_words_fade_in_one_after_another() {
    let t0 = Instant::now();
    let mut fade = Fade::new(stream_fade(true));
    fade.record("Hello", "Hello brave new world", t0);
    let mut at = |t| fade.frame(t0 + ms(t), false);
    let start = at(0);
    assert!(close(alpha(&start, 0), 1.0), "old text stays as it was");
    for b in [6, 12, 16] {
        assert!(
            close(alpha(&start, b), 0.0),
            "new text starts transparent (byte {b})"
        );
    }
    let mid = at(140);
    assert!(
        close(alpha(&mid, 6), 0.6846),
        "brave at half its fade: {}",
        alpha(&mid, 6)
    );
    assert!(
        close(alpha(&mid, 12), 0.6455),
        "new starts 10 ms later: {}",
        alpha(&mid, 12)
    );
    assert!(
        close(alpha(&mid, 16), 0.6046),
        "world 20 ms later: {}",
        alpha(&mid, 16)
    );
    assert!(at(299).is_some(), "the last word is still fading");
    assert!(
        at(301).is_none(),
        "after the last word's fade nothing fades"
    );
}

#[test]
fn a_large_update_fades_as_one_chunk() {
    let t0 = Instant::now();
    let mut fade = Fade::new(stream_fade(true));
    let words = "w ".repeat(40); // 39 gaps of 10 ms outlast one 280 ms fade
    fade.record("", &words, t0);
    let mid = fade.frame(t0 + ms(140), false);
    assert!(close(alpha(&mid, 0), 0.6846));
    assert!(
        close(alpha(&mid, 78), 0.6846),
        "the last word fades with the first"
    );
    assert!(fade.frame(t0 + ms(281), false).is_none());
}

#[test]
fn finished_replies_and_reduce_motion_show_at_once() {
    let t0 = Instant::now();
    let mut done = Fade::new(stream_fade(false));
    done.record("Hello", "Hello world", t0);
    assert!(
        done.frame(t0, false).is_none(),
        "a finished reply doesn't fade"
    );
    let mut live = Fade::new(stream_fade(true));
    live.record("Hello", "Hello world", t0);
    assert!(
        live.frame(t0, true).is_none(),
        "reduce motion shows at once"
    );
}

#[test]
fn a_change_fades_only_the_changed_glyphs() {
    let t0 = Instant::now();
    let mut fade = Fade::new(stream_fade(true));
    // `**bo` completing into bold `bold`: the rendered text gains "ld", the rest is unchanged.
    fade.record("**bo", "bold", t0);
    let f = fade.frame(t0, false);
    assert!(close(alpha(&f, 3), 0.0), "the new glyphs fade");
    fade.record("bold", "bold and more", t0 + ms(400));
    let later = fade.frame(t0 + ms(400), false);
    assert!(
        close(alpha(&later, 0), 1.0),
        "text that was there doesn't fade again"
    );
    assert!(close(alpha(&later, 6), 0.0));
}
