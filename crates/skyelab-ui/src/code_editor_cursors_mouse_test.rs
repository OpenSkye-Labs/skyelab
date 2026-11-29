//! Own UI kit, stage 6d-2b-1, criterion 3: the mouse adds cursors as gpui-component's code editor does: Alt-click
//! adds a caret (not on a caret or inside a selection), a drag on from it or from an Alt-Shift press makes a column
//! block (one selection per row, columns past short rows kept), and plain clicks collapse to one while Shift-click
//! extends the primary and keeps the rest.

use super::code_editor_cursor_steps::{Act, add_below, click, drag, keys, step};
use super::code_editor_cursors::{same, seen};
use super::code_editor_harness::Engine;
use super::code_editor_steps::{Step, spec};
use gpui::TestAppContext;

const TEXT: &str =
    "let alpha = 1;\nlet b = 22;\nx\nlet gamma = 333;\n\tlet é = \"ü\";\nlet last = 4;\n";

fn press(count: usize, right: bool, line: usize, col: usize) -> Act {
    Act::Press {
        mods: "",
        at: (line, col),
        to: None,
        count,
        right,
    }
}

#[gpui::test]
fn alt_click_adds_carets(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    same(
        cx,
        &s,
        &[
            click("", 0, 2),
            click("alt", 1, 4),
            click("alt", 3, 6),
            click("alt", 5, 1),
        ],
    );
    // On a caret already there and inside a selection: nothing added; at the selection's end a caret is (both
    // editors test "inside" as start <= at < end).
    same(
        cx,
        &s,
        &[
            click("", 0, 2),
            keys("shift-right shift-right shift-right"),
            click("alt", 0, 2),
            click("alt", 0, 3),
            click("alt", 3, 4),
            click("alt", 3, 4),
            click("alt", 0, 5),
        ],
    );
}

#[gpui::test]
fn column_drags_make_a_block(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    // Alt-Shift down and right, through the short line 2 and the tab line 4.
    same(
        cx,
        &s,
        &[click("", 5, 0), drag("alt-shift", (0, 4), (4, 9))],
    );
    // Up and left, from past a line's end.
    same(cx, &s, &[drag("alt-shift", (3, 14), (1, 2))]);
    // Wholly past the ends of the shorter lines.
    same(cx, &s, &[drag("alt-shift", (0, 12), (3, 15))]);
    // A drag on from an Alt-click replaces every cursor with the block.
    same(
        cx,
        &s,
        &[
            click("", 5, 3),
            click("alt", 4, 2),
            drag("alt", (0, 1), (3, 3)),
        ],
    );
    // Linux also takes Ctrl-Alt for the block; elsewhere it is an Alt-click with Ctrl held.
    same(cx, &s, &[click("", 5, 3), drag("ctrl-alt", (0, 1), (3, 3))]);
}

#[gpui::test]
fn clicks_collapse_and_shift_click_extends_the_primary(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    let three = || vec![click("", 0, 2), add_below(), add_below()];
    let then = |more: Act| {
        let mut v = three();
        v.push(more);
        v.push(keys("right"));
        v
    };
    same(cx, &s, &then(press(1, false, 3, 4)));
    same(cx, &s, &then(press(2, false, 3, 6)));
    same(cx, &s, &then(press(3, false, 3, 6)));
    same(cx, &s, &then(click("shift", 3, 8)));
    same(cx, &s, &then(click("shift", 0, 0)));
    // A right-click outside the primary moves it there and drops the rest. Our caret isn't drawn after our menu
    // (as with one caret), so their heads stand in for ours: everything else is compared. Escape closes both menus
    // first: gpui-base's keeps the focus on Linux, where its reading would type into the menu.
    let mut v = three();
    v.push(press(1, true, 5, 2));
    v.push(keys("escape"));
    let ours = seen(cx, &s, Engine::Ours, &v);
    let theirs = seen(cx, &s, Engine::Theirs, &v);
    crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"))
        .check("theirs", format!("{theirs:?}"));
    let (mut o, t) = (ours.reading, theirs.reading);
    o.heads.clone_from(&t.heads);
    assert_eq!(o, t);
    assert_eq!(ours.cursors, theirs.cursors);
}

#[gpui::test]
fn alt_click_and_drags_work_read_only(cx: &mut TestAppContext) {
    let mut s = spec("rs", TEXT);
    s.read_only = true;
    same(
        cx,
        &s,
        &[click("", 0, 1), click("alt", 3, 2), keys("right")],
    );
    same(
        cx,
        &s,
        &[
            drag("alt-shift", (0, 1), (3, 3)),
            step(Step::Keys("shift-right".into())),
        ],
    );
}
