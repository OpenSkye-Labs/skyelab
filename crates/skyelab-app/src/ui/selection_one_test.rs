//! Own UI kit, stage 8g-1, criterion 5: while the diff viewer and markdown still use gpui-base's selection, the window
//! has one selection: starting one on either engine clears the other, Cmd-C copies exactly the highlighted one, and
//! `ui::selection::clear` clears both.

use super::selection_rig::{
    at, click, column, copy, drag, ours, ours_selected, theirs, theirs_selected, window,
};
use gpui::{TestAppContext, VisualTestContext};

fn page(cx: &mut TestAppContext) -> &mut VisualTestContext {
    window(cx, |_, _| {
        column(vec![
            ours("ours", "Our text on our engine"),
            theirs("theirs", "Their text on gpui-base"),
        ])
    })
}

fn select(vcx: &mut VisualTestContext, id: &'static str) {
    let (from, to) = (at(vcx, id, 0.02, 0.5), at(vcx, id, 0.98, 0.5));
    drag(vcx, from, to);
}

#[gpui::test]
fn selecting_ours_clears_theirs_and_cmd_c_copies_ours(cx: &mut TestAppContext) {
    let vcx = page(cx);
    select(vcx, "theirs");
    assert!(theirs_selected(vcx).contains("gpui-base"));
    select(vcx, "ours");
    assert_eq!(theirs_selected(vcx), "", "theirs was cleared");
    assert!(ours_selected(vcx).contains("Our text"));
    assert_eq!(copy(vcx), ours_selected(vcx).trim());
}

#[gpui::test]
fn selecting_theirs_clears_ours_and_cmd_c_copies_theirs(cx: &mut TestAppContext) {
    let vcx = page(cx);
    select(vcx, "ours");
    select(vcx, "theirs");
    assert_eq!(ours_selected(vcx), "", "ours was cleared");
    assert!(theirs_selected(vcx).contains("gpui-base"));
    assert_eq!(copy(vcx), theirs_selected(vcx).trim());
}

#[gpui::test]
fn a_shift_click_on_the_other_engine_never_leaves_both(cx: &mut TestAppContext) {
    for (first, other) in [("ours", "theirs"), ("theirs", "ours")] {
        let vcx = page(cx);
        select(vcx, first);
        let p = at(vcx, other, 0.5, 0.5);
        click(vcx, p, 1, true);
        let (o, t) = (ours_selected(vcx), theirs_selected(vcx));
        assert!(
            o.is_empty() || t.is_empty(),
            "{first} then shift-click {other}: both selected ({o:?}, {t:?})"
        );
        let copied = copy(vcx);
        assert_eq!(
            copied,
            format!("{o}{t}").trim(),
            "cmd-c copies the one selection"
        );
    }
}

#[gpui::test]
fn clear_clears_both_engines(cx: &mut TestAppContext) {
    for id in ["ours", "theirs"] {
        let vcx = page(cx);
        select(vcx, id);
        assert!(vcx.update(super::selection::has_selection));
        vcx.update(super::selection::clear);
        assert!(
            !vcx.update(super::selection::has_selection),
            "{id}: clear left a selection"
        );
        assert_eq!(
            format!("{}{}", ours_selected(vcx), theirs_selected(vcx)),
            ""
        );
    }
}
