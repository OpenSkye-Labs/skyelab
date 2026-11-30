//! Own UI kit, stage 6d-2c (6d-1 review F13, owed before the swap): a file of CJK, accented letters and emoji opens,
//! scrolls and types no slower than in the old kit's code editor on the real text system (macOS). Lines outside
//! printable ASCII are measured by shaping; this pins that the cost stays within theirs (the best of five, runs
//! alternating, 25% and 2 ms of slack), as `code_editor_real_text_test` does for ASCII.

use super::code_editor_real_text_test::{best_times, grows_within, no_slower};

/// `n` lines that are mostly not ASCII, each holding its own number so no two are alike, short enough not to wrap in
/// the harness's box (a wrapped line would make the 200-line scroll land short of line 200 in both editors).
fn wide_lines(n: usize) -> String {
    (0..n)
        .map(|i| match i % 4 {
            0 => format!("fn 関数{i}() {{ // 注释"),
            1 => format!("    \"日本語 {i} café\";"),
            2 => format!("    // 你好 🙂 {i} ü"),
            _ => format!("}} // 終わり {i}"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn ten_thousand_wide_lines_are_no_slower_than_theirs() {
    no_slower(&wide_lines(10_000));
}

/// `keystrokes_and_scrolls_do_not_grow_with_the_file` for wide text, where every line is measured by shaping: the
/// same load, five-wheel scroll and keystroke on about 10 KB and 1 MB of `wide_lines`, best of ten, sizes alternating.
/// Each bound sits halfway on a log scale between what our editor does and the bug it guards against (#73: the
/// load's measuring shapes kept in the window's frame cache, dropped by the first scroll), on a dev Mac:
/// - a scroll: ours 1.3-1.8x, with the bug 15.6-22.4x; bound 5x;
/// - loading: linear (ours 108-143x for 100x the text, shaping every line; the bug's 97x, its drop moved to the
///   scroll), once 246x on a loaded machine; bound 300x, against quadratic;
/// - a keystroke: ours about 2.5-3x (one shaped line), as for ASCII; bound 5x.
#[test]
fn wide_keystrokes_and_scrolls_do_not_grow_with_the_file() {
    let sized = |bytes: usize| {
        let mut text = wide_lines(bytes / 20);
        text.truncate(text.floor_char_boundary(bytes));
        text
    };
    let (small, big) = (sized(10 << 10), sized(1 << 20));
    let [s, b] = best_times([(&small, 300), (&big, 5_000)]);
    grows_within(s, b, [300., 5., 5.]);
}
