//! Acceptance (#97): the Files tab's filter narrows the tree by path, off the UI thread, from the picker's file list
//! (never by listing folders), at most 5,000 files, and clearing it brings back the tree as it was.

use super::tree_model::{self, RowKind};
use super::tree_view_test::{open, paths, project, selected};
use crate::test_wait::wait_until;
use crate::ui::test_support::snapshots;
use gpui::{TestAppContext, VisualTestContext};

/// Clicks the control named `name` (the filter field, a header button).
pub(super) fn click(cx: &mut VisualTestContext, name: &str) {
    let node = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(name) || s.placeholder() == Some(name))
        .unwrap_or_else(|| panic!("NO_CONTROL: nothing named {name:?}"));
    cx.simulate_click(node.bounds().center(), gpui::Modifiers::none());
    cx.run_until_parked();
}

/// The names of the tree's status notes (a note row is a `Status` named by its text).
pub(super) fn notes(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.role() == Some(gpui::accesskit::Role::Status))
        .filter_map(|s| s.label().map(str::to_owned))
        .collect()
}

#[test]
fn every_term_must_appear_in_the_path_ignoring_case() {
    let files: Vec<String> = ["src/main.rs", "src/lib/a.rs", "docs/Main.md", "README.md"]
        .map(String::from)
        .into();
    let names = |hits: Vec<(String, skyelab_core::files::EntryKind)>| -> Vec<String> {
        hits.into_iter().map(|(p, _)| p).collect()
    };
    let (hits, cut) = tree_model::filter_paths(&files, "main", 10);
    assert_eq!(names(hits), ["src/main.rs", "docs/Main.md"], "MATCH_CASE");
    assert!(!cut);
    let (hits, _) = tree_model::filter_paths(&files, "src  .rs", 10);
    assert_eq!(names(hits), ["src/main.rs", "src/lib/a.rs"], "MATCH_TERMS");
    let (hits, cut) = tree_model::filter_paths(&files, "s", 2);
    assert_eq!((hits.len(), cut), (2, true), "MATCH_CAP");
}

#[test]
fn a_filtered_tree_opens_every_folder_on_the_way() {
    use skyelab_core::files::EntryKind::{Dir, File};
    let tree = tree_model::filtered(&[
        ("src/lib/a.rs".into(), File),
        ("src/main.rs".into(), File),
        ("top".into(), Dir),
    ]);
    let rows: Vec<_> = tree.rows().into_iter().map(|r| r.path).collect();
    assert_eq!(
        rows,
        ["src", "src/lib", "src/lib/a.rs", "src/main.rs", "top"],
        "FILTERED_ROWS: folders first, every folder open"
    );
}

#[gpui::test]
fn typing_narrows_the_tree_off_the_ui_thread_and_clearing_restores_it(cx: &mut TestAppContext) {
    cx.executor().allow_parking(); // git runs as a real process
    let (_tmp, root) = project();
    let (o, cx) = open(root, cx);
    o.tree.update(cx, |t, cx| t.toggle("docs", cx));
    wait_until(cx, "docs listed", |cx| paths(&o, cx).len() == 6);
    cx.simulate_keystrokes("down");
    let before = (paths(&o, cx), selected(&o, cx));
    let reads = o.tree.read_with(cx, |t, _| t.reads.clone());

    click(cx, "Filter files");
    cx.simulate_input("main");
    wait_until(cx, "the filter's rows", |cx| {
        paths(&o, cx) == ["src", "src/main.rs"]
    });
    assert_eq!(
        o.tree.read_with(cx, |t, _| t.reads.clone()),
        reads,
        "FILTER_LISTED: the filter read no folder"
    );
    // GPUI's test scheduler runs background tasks on this same thread, so ask it which kind of task matched.
    assert_eq!(
        super::tree::filter_ran_on_main(),
        Some(false),
        "UI_THREAD: the match ran as a UI-thread task (or never)"
    );

    o.tree.update(cx, |t, cx| t.set_filter("", cx));
    wait_until(cx, "the tree back", |cx| paths(&o, cx) == before.0);
    assert_eq!(selected(&o, cx), before.1, "SELECTION_LOST");
}

#[gpui::test]
fn a_deleted_file_stops_matching_after_a_change_on_disk(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    cx.update(crate::workspace::folder_watch::init);
    let (_tmp, root) = project();
    let (o, cx) = open(root.clone(), cx);
    wait_until(cx, "watch ready", |cx| {
        cx.update(|_, cx| crate::workspace::folder_watch::FolderWatches::ready(&root, cx))
    });
    o.tree.update(cx, |t, cx| t.set_filter("guide", cx));
    wait_until(cx, "guide found", |cx| {
        paths(&o, cx) == ["docs", "docs/guide.md"]
    });
    std::fs::remove_file(root.join("docs/guide.md")).expect("rm");
    wait_until(cx, "STALE_MATCH: the deleted file goes", |cx| {
        !paths(&o, cx).contains(&"docs/guide.md".to_string())
    });
}

#[gpui::test]
fn too_many_matches_are_cut_and_none_says_so(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().canonicalize().expect("canon");
    std::fs::create_dir_all(root.join("many")).expect("mkdir");
    for i in 0..(super::tree::MAX_ENTRIES + 10) {
        std::fs::write(root.join(format!("many/f{i:05}.txt")), "").expect("write");
    }
    let (o, cx) = open(root, cx);
    o.tree.update(cx, |t, cx| t.set_filter("txt", cx));
    wait_until(cx, "matches", |cx| paths(&o, cx).len() > 1);
    let rows = o.tree.read_with(cx, |t, _| t.rows.clone());
    let files = rows.iter().filter(|r| r.kind == RowKind::File).count();
    assert_eq!(files, super::tree::MAX_ENTRIES, "FILTER_CAP");
    // The note is the last row: draw it.
    o.tree.update(cx, |t, cx| {
        t.scroll
            .scroll_to_item(t.rows.len() - 1, gpui::ScrollStrategy::Top);
        cx.notify()
    });
    cx.run_until_parked();
    let texts = notes(cx);
    assert!(
        texts
            .iter()
            .any(|t| t == "More matches. Refine the filter."),
        "CUT_NOTE: {texts:?}"
    );

    o.tree.update(cx, |t, cx| t.set_filter("zzz-nothing", cx));
    wait_until(cx, "no rows", |cx| paths(&o, cx).is_empty());
    o.tree.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let texts = notes(cx);
    assert!(
        texts.iter().any(|t| t == "No matching files."),
        "NONE_NOTE: {texts:?}"
    );
}

/// #127: only rows whose own name matches show, plus the folders above them (T3's hide-non-matches). A folder that
/// matches by name is a row of its own, closed, and lists none of its unmatched files; files whose name matches rank
/// above folders, so a cut list keeps them.
#[test]
fn a_matching_folder_lists_no_unmatched_files() {
    use skyelab_core::files::EntryKind::{Dir, File};
    let files: Vec<String> = [
        "skills/new-test/evals/case1/case.yaml",
        "skills/new-test/evals/case1/prompt.md",
        "skills/new-test/evals/case2/grader.md",
        "src/a.test.ts",
        "src/b.ts",
        "README.md",
    ]
    .map(String::from)
    .into();
    let terms = tree_model::terms("test");
    let (hits, cut) = tree_model::filter_paths(&files, "test", 10);
    assert!(!cut);
    assert_eq!(
        hits,
        [
            ("src/a.test.ts".to_owned(), File),
            ("skills/new-test".to_owned(), Dir)
        ],
        "NAME_HITS_ONLY: files by name first, then matching folders, no file under a folder by path alone"
    );
    let paths: Vec<String> = hits.iter().map(|(p, _)| p.clone()).collect();
    let mut tree = tree_model::filtered(&hits);
    tree.open = tree_model::filter_open(&paths, &terms);
    let rows: Vec<_> = tree.rows().into_iter().map(|r| (r.path, r.kind)).collect();
    assert_eq!(
        rows,
        [
            ("skills".into(), RowKind::Dir { open: true }),
            ("skills/new-test".into(), RowKind::Dir { open: false }),
            ("src".into(), RowKind::Dir { open: true }),
            ("src/a.test.ts".into(), RowKind::File),
        ],
        "MATCHED_FOLDER_ROWS: no case.yaml, prompt.md or evals"
    );
    let (hits, cut) = tree_model::filter_paths(&files, "test", 1);
    assert_eq!(
        (hits, cut),
        (vec![("src/a.test.ts".to_owned(), File)], true),
        "CUT_KEEPS_FILES"
    );
}

/// #127: a hit's matched letters, as byte ranges of its name, ignoring case.
#[test]
fn a_rows_matched_letters_are_marked() {
    let terms = tree_model::terms("CHECK .ts");
    assert_eq!(
        tree_model::name_matches("check-names.ts", &terms),
        [0..5, 11..14]
    );
    assert_eq!(
        tree_model::name_matches("Re-Check", &terms),
        vec![std::ops::Range { start: 3, end: 8 }]
    );
    assert!(tree_model::name_matches("build.rs", &terms).is_empty());
}

/// A folder the filter left closed and the user opened stays open when the folder changes on disk and the filter
/// matches again.
#[gpui::test]
fn a_folder_opened_under_the_filter_stays_open_after_a_refresh(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (_tmp, root) = project();
    let (o, cx) = open(root, cx);
    o.tree.update(cx, |t, cx| t.set_filter("lib", cx));
    wait_until(cx, "the matched folder, closed", |cx| {
        paths(&o, cx) == ["src", "src/lib"]
    });
    o.tree.update(cx, |t, cx| t.toggle("src/lib", cx));
    wait_until(cx, "opened", |cx| paths(&o, cx).len() == 3);
    o.tree.update(cx, |t, cx| t.refresh_now(cx));
    cx.run_until_parked();
    assert_eq!(
        paths(&o, cx),
        ["src", "src/lib", "src/lib/mod.rs"],
        "REFILTER_CLOSED: the refresh closed the folder the user opened"
    );
}
