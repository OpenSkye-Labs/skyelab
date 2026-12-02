//! #78: in a narrow Changes panel, two files whose names share a start (`name-one.ts`, `name-one.test.ts`) still
//! read differently: names and folders cut in the middle, so the start and the end (the extension, the last folder)
//! both stay.

use super::changes::ChangesView;
use super::changes_model::{ChangedFile, Changes, Row};
use super::shown_text;
use gpui::{AppContext as _, IntoElement as _, TestAppContext, point, px, size};
use skyelab_git::ChangeKind;
use std::path::PathBuf;

pub(super) fn narrow_changes<'a>(
    files: &[&str],
    cx: &'a mut TestAppContext,
) -> (tempfile::TempDir, gpui::Entity<ChangesView>, &'a mut gpui::VisualTestContext) {
    super::env_harness::setup(cx);
    let mut changes = Changes::default();
    for (i, p) in files.iter().enumerate() {
        changes.files.push(ChangedFile {
            path: PathBuf::from(p),
            old_path: None,
            kind: ChangeKind::Modified,
            binary: false,
            first_row: changes.rows.len(),
        });
        changes.rows.push(Row::File(i));
    }
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().to_path_buf();
    let cx = cx.add_empty_window();
    let view = cx.update(|window, cx| {
        cx.new(|cx| ChangesView::new(path, None, "app".into(), None, window, cx))
    });
    cx.run_until_parked();
    view.update(cx, |v, _| v.set_loaded(changes));
    shown_text::clear();
    // The tools panel's narrow width (#83): the list is stacked above the diff.
    cx.draw(point(px(0.), px(0.)), size(px(288.), px(600.)), |_, _| {
        view.clone().into_any_element()
    });
    (dir, view, cx)
}

/// The text drawn under `key` (a `shown_text::label`), checked to fit the label's own box: a label that only clips
/// its overflow would record the whole text and still pass a text check.
pub(super) fn shown_fitting(cx: &mut gpui::VisualTestContext, key: &str) -> String {
    let (text, width) = shown_text::shown(key)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("NOT_DRAWN: no label recorded for {key}"));
    let room = cx
        .debug_bounds(Box::leak(key.to_owned().into_boxed_str()))
        .unwrap_or_else(|| panic!("no bounds for {key}"));
    assert!(
        width <= room.size.width + px(0.5),
        "OVERFLOWS: {key} draws {text:?} {width:?} wide in {room:?}"
    );
    text
}

#[gpui::test]
fn names_that_share_a_start_stay_distinguishable(cx: &mut TestAppContext) {
    // Long enough to cut across the 288 px stacked list (side by side only starts at `STACK_BELOW`, #213).
    let dir = "src/deep/nested/more/levels/still/going/folder";
    let one = format!("{dir}/name-one-with-a-long-shared-start.ts");
    let test = format!("{dir}/name-one-with-a-long-shared-start.test.ts");
    let (_dir, _view, cx) = narrow_changes(&[&one, &test], cx);

    // A name draws in two pieces: the stem, then the extension chain.
    let name = |cx: &mut gpui::VisualTestContext, path: &str| {
        shown_fitting(cx, &format!("file-stem:{path}")) + &shown_fitting(cx, &format!("file:{path}"))
    };
    let a = name(cx, &one);
    let b = name(cx, &test);
    assert_ne!(a, b, "SAME_TEXT: both rows show {a:?}");
    assert!(a.ends_with(".ts") && b.ends_with(".test.ts"), "EXTENSION_CUT: {a:?} {b:?}");
    for s in [&a, &b] {
        assert!(s.starts_with('n'), "START_CUT: {s:?}");
    }
    // The longer name doesn't fit: its stem is cut in the middle.
    assert!(b.contains('…'), "precondition: {b:?} should be cut at this width");
    // A folder chain draws in two pieces: the folders before the last one, then the last one.
    let head = shown_fitting(cx, &format!("dir-head:{dir}"));
    let last = shown_fitting(cx, &format!("dir:{dir}"));
    assert!(head.contains('…'), "precondition: {head:?} should be cut at this width");
    assert_eq!(last, "folder", "LAST_FOLDER_CUT: {head:?} {last:?}");
    assert!(head.starts_with("src"), "FIRST_FOLDER_CUT: {head:?}");
}

/// Row keys and tooltips use git's `/` on every OS: a folder's path is built with `join`, `\` on Windows.
#[test]
fn a_folder_path_reads_with_slashes() {
    let built = std::path::Path::new("src").join("deep").join("folder");
    assert_eq!(super::changes_tree::slash_path(&built), "src/deep/folder");
}
