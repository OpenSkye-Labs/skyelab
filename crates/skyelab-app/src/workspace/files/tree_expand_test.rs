//! Acceptance (#97): Expand all opens folders as they are read (lazily, skipping cut folders, at most 500), Collapse
//! all closes them, rows are rebuilt per batch of reads, and Refresh reads the shown folders again.

use super::tree_filter_test::click;
use super::tree_view_test::{open, paths, project, selected};
use crate::test_wait::wait_until;
use crate::ui::test_support::snapshots;
use gpui::{TestAppContext, VisualTestContext};

fn named(cx: &mut VisualTestContext, name: &str) -> bool {
    cx.update(|window, _| snapshots(window))
        .iter()
        .any(|s| s.label() == Some(name))
}

#[gpui::test]
fn expand_all_reads_each_folder_once_and_collapse_all_closes_them(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (_tmp, root) = project();
    let (o, cx) = open(root, cx);
    assert!(named(cx, "Expand all folders"), "NO_EXPAND_BUTTON");

    click(cx, "Expand all folders");
    wait_until(cx, "everything open", |cx| {
        paths(&o, cx).contains(&"src/lib/mod.rs".to_string())
    });
    let mut reads = o.tree.read_with(cx, |t, _| t.reads.clone());
    reads.sort();
    assert_eq!(reads, ["", "docs", "src", "src/lib"], "EXPAND_READS");
    o.tree.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(named(cx, "Collapse all folders"), "TOGGLE_NAME");

    click(cx, "Collapse all folders");
    assert_eq!(
        paths(&o, cx),
        ["docs", "src", "new.txt", "README.md", "rust.toml"],
        "COLLAPSE_ALL"
    );
    assert!(named(cx, "Expand all folders"));
}

#[gpui::test]
fn expand_all_skips_a_cut_folder_and_rebuilds_per_batch(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().canonicalize().expect("canon");
    // A folder cut at the cap, holding a folder: expand all must not open what's inside it.
    std::fs::create_dir_all(root.join("big/inner")).expect("mkdir");
    for i in 0..(super::tree::MAX_ENTRIES + 5) {
        std::fs::write(root.join(format!("big/f{i:05}.txt")), "").expect("write");
    }
    for i in 0..20 {
        std::fs::create_dir_all(root.join(format!("d{i:02}"))).expect("mkdir");
        std::fs::write(root.join(format!("d{i:02}/x.txt")), "").expect("write");
    }
    let (o, cx) = open(root, cx);
    let before = o.tree.read_with(cx, |t, _| t.rebuilds);
    o.tree.update(cx, |t, cx| t.expand_all(cx));
    cx.run_until_parked();
    let open_dirs: Vec<String> = o.tree.read_with(cx, |t, _| {
        let mut o: Vec<_> = t.tree.open.iter().cloned().collect();
        o.sort();
        o
    });
    assert!(open_dirs.contains(&"d19".to_string()), "{open_dirs:?}");
    assert!(
        !open_dirs.contains(&"big".to_string()),
        "CUT_OPENED: a folder cut at the cap stays closed"
    );
    let rebuilt = o.tree.read_with(cx, |t, _| t.rebuilds) - before;
    assert!(
        rebuilt < 20,
        "PER_READ_REBUILD: 21 reads landed together but rows were rebuilt {rebuilt} times"
    );
}

#[gpui::test]
fn expand_all_stops_at_500_folders(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().canonicalize().expect("canon");
    for i in 0..600 {
        std::fs::create_dir_all(root.join(format!("d{i:03}/sub"))).expect("mkdir");
    }
    let (o, cx) = open(root, cx);
    o.tree.update(cx, |t, cx| t.expand_all(cx));
    cx.run_until_parked();
    let opened = o.tree.read_with(cx, |t, _| t.tree.open.len());
    assert_eq!(opened, 500, "EXPAND_BOUND");
}

#[gpui::test]
fn refresh_reads_the_shown_folders_again_and_keeps_state(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (_tmp, root) = project();
    let (o, cx) = open(root.clone(), cx);
    cx.simulate_keystrokes("down down right");
    wait_until(cx, "src listed", |cx| paths(&o, cx).len() == 7);
    let reads = o.tree.read_with(cx, |t, _| t.reads.len());
    // No folder watch runs in this test: only the button can show the new file.
    std::fs::write(root.join("src/added.rs"), "\n").expect("write");

    click(cx, "Refresh files");
    wait_until(cx, "the new row", |cx| {
        paths(&o, cx).contains(&"src/added.rs".to_string())
    });
    let mut again: Vec<String> = o.tree.read_with(cx, |t, _| t.reads[reads..].to_vec());
    again.sort();
    assert_eq!(again, ["", "src"], "REFRESH_READS");
    assert_eq!(selected(&o, cx).as_deref(), Some("src"), "SELECTION_LOST");
}
