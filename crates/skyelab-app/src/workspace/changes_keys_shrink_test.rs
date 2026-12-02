//! A key that lands after the Changes tree shrank (a reload, a fold) and before the next frame.

use super::changes_keys_test::changes_open;
use super::changes_model::{ChangedFile, Changes, LineKind, Row};
use crate::ui::test_support::focused_node;
use gpui::TestAppContext;
use skyelab_git::ChangeKind;
use std::path::PathBuf;

fn many(n: usize) -> Changes {
    let mut rows = Vec::new();
    let mut files = Vec::new();
    for i in 0..n {
        files.push(ChangedFile { path: PathBuf::from(format!("f{i:03}.rs")), old_path: None, kind: ChangeKind::Modified, binary: false, first_row: rows.len() });
        rows.push(Row::File(i));
        rows.push(Row::Line { old: Some(1), new: Some(1), kind: LineKind::Context, text: "x".into() });
    }
    Changes { files, rows, ..Default::default() }
}

#[gpui::test]
fn a_key_after_the_tree_shrank_does_not_panic(cx: &mut TestAppContext) {
    let (view, cx) = changes_open(cx);
    view.update(cx, |v, cx| { v.set_loaded(many(150)); cx.notify(); });
    cx.run_until_parked();
    for _ in 0..80 {
        if cx.update(|w, _| focused_node(w)).is_some_and(|n| n.role() == Some(gpui::accesskit::Role::TreeItem)) { break; }
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
    }
    for _ in 0..120 { cx.simulate_keystrokes("down"); cx.run_until_parked(); }
    view.update(cx, |v, _| v.set_loaded(many(2)));
    cx.simulate_keystrokes("left");
    cx.run_until_parked();
}
