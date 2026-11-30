//! Review proof (#97): Expand all after Collapse all opens every level again, though the folders are already listed.

use super::tree_view_test::{open, paths, project};
use crate::test_wait::wait_until;

#[gpui::test]
fn expand_all_after_collapse_all_opens_every_level(cx: &mut gpui::TestAppContext) {
    cx.executor().allow_parking();
    let (_tmp, root) = project();
    let (o, cx) = open(root, cx);
    o.tree.update(cx, |t, cx| t.expand_all(cx));
    wait_until(cx, "first expand", |cx| {
        paths(&o, cx).contains(&"src/lib/mod.rs".to_string())
    });
    o.tree.update(cx, |t, cx| t.collapse_all(cx));
    o.tree.update(cx, |t, cx| t.expand_all(cx));
    for _ in 0..20 {
        cx.run_until_parked();
    }
    let p = paths(&o, cx);
    assert!(
        p.contains(&"src/lib/mod.rs".to_string()),
        "SECOND_EXPAND_ONE_LEVEL: {p:?}"
    );
}

#[gpui::test]
fn expand_all_leaves_a_folder_already_listed_as_cut_closed(cx: &mut gpui::TestAppContext) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().canonicalize().expect("canon");
    std::fs::create_dir_all(root.join("big/inner")).expect("mkdir");
    for i in 0..(super::tree::MAX_ENTRIES + 5) {
        std::fs::write(root.join(format!("big/f{i:05}.txt")), "").expect("write");
    }
    std::fs::create_dir_all(root.join("small")).expect("mkdir");
    let (o, cx) = open(root, cx);
    // Opened and closed by hand: its cut listing stays known.
    o.tree.update(cx, |t, cx| t.toggle("big", cx));
    cx.run_until_parked();
    o.tree.update(cx, |t, cx| t.toggle("big", cx));
    o.tree.update(cx, |t, cx| t.expand_all(cx));
    cx.run_until_parked();
    let open = o.tree.read_with(cx, |t, _| t.tree.open.clone());
    assert!(open.contains("small"), "{open:?}");
    assert!(!open.contains("big"), "CUT_REOPENED: {open:?}");
}
