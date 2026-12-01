//! A folder that can't be read under the filter is read once, not again on every flush.
use super::tree_view_test::{open, paths, project};
use crate::test_wait::wait_until;

#[gpui::test]
fn a_gone_folder_under_the_filter_is_not_read_forever(cx: &mut gpui::TestAppContext) {
    cx.executor().allow_parking();
    let (_tmp, root) = project();
    let (o, cx) = open(root.clone(), cx);
    o.tree.update(cx, |t, cx| t.set_filter("docs", cx));
    wait_until(cx, "docs matched", |cx| paths(&o, cx) == ["docs"]);
    std::fs::remove_dir_all(root.join("docs")).expect("rm");
    let before = o.tree.read_with(cx, |t, _| t.reads.len());
    o.tree.update(cx, |t, cx| t.toggle("docs", cx));
    for _ in 0..500 {
        if !cx.executor().tick() {
            break;
        }
    }
    let reads = o.tree.read_with(cx, |t, _| t.reads.len()) - before;
    assert!(reads <= 2, "READ_LOOP: {reads} reads of a missing folder");
}
