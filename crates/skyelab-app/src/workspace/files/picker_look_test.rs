//! Issue #121 (.agent/plans/2026-11-30-palette-design.md), criterion 3: the file picker is the palette's shape, T3's:
//! a 576 px card (1 px border) whose list pads 8, so a row is 558 wide, and two-line file rows (name over its path), 48 tall.

use super::super::worktree_thread_test::fixture;
use super::picker_test::{open_in_root, open_picker};
use crate::ui::test_support::snapshots;
use gpui::{Bounds, Pixels, Role, VisualTestContext, px};
use std::cell::RefCell;
use std::rc::Rc;

fn row(cx: &mut VisualTestContext, label: &str) -> Option<Bounds<Pixels>> {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.role() == Some(Role::MenuItem) && s.label() == Some(label) && s.visible())
        .map(|s| s.bounds())
}

#[gpui::test]
fn picker_rows_are_two_lines_in_the_palettes_panel(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    std::fs::create_dir_all(f.project.join("src")).expect("mkdir");
    std::fs::write(f.project.join("src/new.rs"), "fn alpha() {}\n").expect("write");
    let (_ws, cx) = open_in_root(&f, cx);
    let picked = Rc::new(RefCell::new(Vec::new()));
    let _picker = open_picker(f.project.clone(), &picked, cx);
    cx.run_until_parked();

    // Like the palette, drawn and gone in one frame: no fade in or out.
    assert_eq!(
        cx.update(|window, cx| crate::ui::top_dialog_entrance(window, cx)),
        Some(crate::ui::DialogEntrance::None)
    );
    let b = row(cx, "src/new.rs").expect("the file's row, named by its path");
    assert_eq!(
        b.size.width,
        px(576. - 2. - 16.),
        "576 card (a 1 px border each side, as T3's border-box), list padding 8 a side"
    );
    assert_eq!(
        b.size.height,
        px(48.),
        "name over its path: 6 + 20 + 16 + 6"
    );
    assert!(
        cx.debug_bounds("command-heading").is_some(),
        "the rows sit under a heading (the folder's name)"
    );
}
