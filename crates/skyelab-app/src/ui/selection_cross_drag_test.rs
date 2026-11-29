//! Own UI kit, stage 8g-1, criterion 5 (skeptic's case): gpui-base starts a selection from any press and snaps it to
//! its nearest text, so a drag that starts on one engine's text and crosses the other's must still leave one
//! selection, and Cmd-C copies exactly it.

use super::selection_rig::{
    at, column, copy, drag, ours, ours_selected, theirs, theirs_selected, window,
};
use gpui::TestAppContext;

#[gpui::test]
fn a_drag_across_both_engines_leaves_one_selection(cx: &mut TestAppContext) {
    // Ours sits above theirs: down from our start, or up from inside their text (up from a start selects nothing; past a line end is blank space).
    for (from, fx, to, tx) in [("ours", 0.0, "theirs", 0.98), ("theirs", 0.4, "ours", 0.02)] {
        let vcx = window(cx, |_, _| {
            column(vec![
                ours("ours", "Our text on our engine"),
                theirs("theirs", "Their text on gpui-base"),
            ])
        });
        let (a, b) = (at(vcx, from, fx, 0.5), at(vcx, to, tx, 0.5));
        drag(vcx, a, b);
        let (o, t) = (ours_selected(vcx), theirs_selected(vcx));
        assert!(
            o.is_empty() != t.is_empty(),
            "{from} to {to}: exactly one engine holds the drag ({o:?}, {t:?})"
        );
        let held = if o.is_empty() { &t } else { &o };
        assert!(
            held.contains(if from == "ours" { "Our" } else { "Their" }),
            "{from} to {to}: the engine the drag started on holds it: {held:?}"
        );
        assert_eq!(
            copy(vcx),
            held.trim(),
            "{from} to {to}: cmd-c copies the highlight"
        );
    }
}
