//! #187: a table in a narrow panel (the tools panel's ~291 px) wraps its cells only between words. A column is never
//! narrower than its widest word, so a code link or a code word never breaks inside itself; the table scrolls
//! sideways instead (markdown_table_scroll_test).

use super::markdown_draw_test::{frame, mark, rendered, window};
use gpui::{Entity, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point, px};

pub(super) const WIDE: &str = "| Where | Line | Code |\n|---|---|---|\n\
    | [`scripts/check-intents.ts:13`](https://example.com/a) | 13 | `if (process.argv[2] === '--hash')` |\n\
    | [`scripts/sites-matrix.ts:4`](https://example.com/b) | 4 | `const all = process.argv.slice(2)` |\n";

/// How many row boxes a find mark over the first `word` paints: one per line (and per flow piece) it covers.
fn boxes(view: &Entity<super::markdown_draw_test::Pair>, word: &str, cx: &mut VisualTestContext) -> usize {
    let text = rendered(view, cx);
    let at = text.find(word).expect("the word is in the text");
    let plain = frame(cx);
    mark(view, std::slice::from_ref(&(at..at + word.len())), |_| gpui::green(), cx);
    let marked = frame(cx);
    mark(view, &[], |_| gpui::green(), cx);
    marked.0.iter().filter(|q| !plain.0.contains(q)).count()
}

#[gpui::test]
fn a_cell_never_breaks_inside_a_word_at_the_panel_width(cx: &mut TestAppContext) {
    let (view, cx) = window(cx, WIDE, false, 291.);
    for word in ["scripts/check-intents.ts:13", "scripts/sites-matrix.ts:4"] {
        assert_eq!(boxes(&view, word, cx), 1, "{word} sits on one line");
    }
    // The code column is past the panel's edge: scroll the table to its end to see it.
    frame(cx);
    let table = cx.debug_bounds("own-table").expect("the table is drawn");
    cx.simulate_event(ScrollEvent {
        position: table.center(),
        delta: ScrollDelta::Pixels(point(px(-5000.), px(0.))),
        ..Default::default()
    });
    for word in ["(process.argv[2]", "process.argv.slice(2)"] {
        assert_eq!(boxes(&view, word, cx), 1, "{word} sits on one line");
    }
}
