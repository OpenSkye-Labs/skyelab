//! #201 item 5 and #211: a Changes tab narrower than `STACK_BELOW` puts its file list above the diff, across the
//! tab, so a 20-letter name shows whole instead of two letters in a 160 px column. Stacked, the list scrolls in a
//! third of the tab, the file last jumped to scrolls into it, and its ticks still pick files. A diff line cut at the
//! pane's edge fades out there.

use super::changes_model::{ChangedFile, Changes, Row};
use super::changes::ChangesView;
use super::changes_names_fit_test::shown_fitting;
use super::shown_text;
use crate::ui::test_support::snapshots;
use gpui::{px, size};
use skyelab_git::ChangeKind;
use std::path::PathBuf;

const NAME: &str = "upload_retry_test.rs"; // 20 letters

/// A window showing a Changes tab with `files` listed, `w` wide: unlike `narrow_changes`' one-off draw, clicks reach it
/// and its frames can be read.
pub(super) fn changes_window<'a>(
    files: &[&str],
    w: f32,
    cx: &'a mut gpui::TestAppContext,
) -> (tempfile::TempDir, gpui::Entity<ChangesView>, &'a mut gpui::VisualTestContext) {
    super::env_harness::setup(cx);
    let mut changes = Changes::default();
    for (i, p) in files.iter().enumerate() {
        changes.files.push(file(p, changes.rows.len()));
        changes.rows.push(Row::File(i));
    }
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(dir.path().join(".git")).expect(".git");
    let root = dir.path().canonicalize().expect("root");
    let (view, cx) = cx.add_window_view(|window, cx| ChangesView::new(root, None, "app".into(), None, window, cx));
    view.update(cx, |v, _| v.set_loaded(changes));
    resize(cx, w);
    (dir, view, cx)
}

fn file(p: &str, first_row: usize) -> ChangedFile {
    ChangedFile {
        path: PathBuf::from(p),
        old_path: None,
        kind: ChangeKind::Modified,
        binary: false,
        first_row,
    }
}

/// Resizes and draws twice, so a reveal asked for in the first frame has drawn by the second.
pub(super) fn resize(cx: &mut gpui::VisualTestContext, w: f32) {
    cx.simulate_resize(size(px(w), px(600.)));
    for _ in 0..2 {
        shown_text::clear();
        cx.update(|window, cx| {
            window.refresh();
            window.simulate_next_frame(cx);
        });
        cx.run_until_parked();
    }
}

#[gpui::test]
fn a_narrow_tab_stacks_the_list_and_shows_whole_names(cx: &mut gpui::TestAppContext) {
    let paths: Vec<String> = (0..40).map(|i| format!("tests/{i:02}_{NAME}")).collect();
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    let (dir, view, cx) = changes_window(&refs, 288., cx);

    for w in [288., 560.] {
        resize(cx, w);
        assert!(cx.debug_bounds("changes-stacked").is_some(), "NOT_STACKED at {w}");
        let list = cx.debug_bounds("changed-files-tree").expect("the file list");
        assert!(list.size.width >= px(w - 1.), "NARROW_LIST at {w}: {list:?}");
        assert!(list.size.height <= px(600. * 0.34 + 1.), "TALL_LIST at {w}: {list:?}");
        let p = &paths[0];
        let shown = shown_fitting(cx, &format!("file-stem:{p}")) + &shown_fitting(cx, &format!("file:{p}"));
        assert_eq!(shown, format!("00_{NAME}"), "NAME_CUT at {w}");
    }

    // A wide tab keeps the list beside the diff.
    resize(cx, 900.);
    assert!(cx.debug_bounds("changes-side").is_some(), "NOT_SIDE at 900");
    resize(cx, 560.);

    // The file jumped to scrolls into the list.
    let last = paths.last().expect("a file");
    let root = dir.path().canonicalize().expect("root");
    assert!(view.update(cx, |v, cx| v.reveal(&root.join(last), cx)), "reveal");
    resize(cx, 560.);
    let row = cx
        .debug_bounds(Box::leak(format!("file-stem:{last}").into_boxed_str()))
        .expect("OUT_OF_VIEW: the revealed file's row isn't drawn");
    let list = cx.debug_bounds("changed-files-tree").expect("the file list");
    assert!(row.bottom() <= list.bottom() + px(0.5), "OUT_OF_VIEW: {row:?} below {list:?}");

    // Its tick still picks the file.
    let label = format!("Stage {:02}_{NAME}", 39);
    let tick = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.visible() && s.label() == Some(label.as_str()))
        .expect("the revealed row's tick");
    let was = view.read_with(cx, |v, _| v.selected.contains(&PathBuf::from(last)));
    cx.simulate_click(tick.bounds().center(), gpui::Modifiers::none());
    cx.run_until_parked();
    let now = view.read_with(cx, |v, _| v.selected.contains(&PathBuf::from(last)));
    assert_ne!(was, now, "TICK_DEAD: the stacked list's tick didn't change the pick");
}

#[gpui::test]
fn a_cut_diff_line_fades_at_the_edge(cx: &mut gpui::TestAppContext) {
    let (_dir, view, cx) = changes_window(&["src/a.rs"], 560., cx);
    let mut changes = Changes::default();
    changes.files.push(file("src/a.rs", 0));
    changes.rows.push(Row::File(0));
    let long = "let x = ".to_owned() + &"word ".repeat(60);
    changes.rows.push(Row::Line {
        old: None,
        new: Some(1),
        kind: super::changes_model::LineKind::Added,
        text: long,
    });
    changes.rows.push(Row::Line {
        old: Some(1),
        new: Some(2),
        kind: super::changes_model::LineKind::Context,
        text: "short".into(),
    });
    view.update(cx, |v, _| {
        // Clipped, not wrapped (wrap is T3's default).
        v.prefs.wrap = false;
        v.set_loaded(changes);
    });
    resize(cx, 560.);
    let fades = cx.update(|window, _| {
        window
            .painted_quads()
            .into_iter()
            .filter(|q| {
                q.background.as_solid().is_none()
                    && (q.bounds.size.width.0 - f32::from(crate::ui::edge_fade::EDGE_FADE) * window.scale_factor()).abs() < 1.
            })
            .count()
    });
    assert_eq!(fades, 1, "FADE: one cut line, one fade (the short line has none)");
}

#[gpui::test]
fn a_long_extension_chain_stays_in_the_side_column(cx: &mut gpui::TestAppContext) {
    // Side by side at 700, the column is 280 px; a deep file's stem keeps its floor and the chain still fits.
    let path = "src/features/dashboard/widgets/Widget.component.stories.tsx";
    let (_dir, _view, cx) = changes_window(&[path], 700., cx);
    assert!(cx.debug_bounds("changes-side").is_some(), "NOT_SIDE at 700");
    let list = cx.debug_bounds("changed-files-tree").expect("the file list");
    let tail = cx
        .debug_bounds(Box::leak(format!("file:{path}").into_boxed_str()))
        .expect("the extension chain");
    assert!(
        tail.right() <= list.right() + px(0.5),
        "OVERRUN: the chain {tail:?} passes the column {list:?}"
    );
    shown_fitting(cx, &format!("file:{path}"));
}

/// #213: the layout comes from the width known at layout time, so the very first frame that shows the list at 560 px
/// is already stacked; measuring at paint drew it beside the diff for that frame.
#[gpui::test]
fn the_first_frame_of_a_narrow_tab_is_already_stacked(cx: &mut gpui::TestAppContext) {
    super::env_harness::setup(cx);
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(dir.path().join(".git")).expect(".git");
    let root = dir.path().canonicalize().expect("root");
    let (view, cx) = cx.add_window_view(|window, cx| ChangesView::new(root, None, "app".into(), None, window, cx));
    cx.simulate_resize(size(px(560.), px(600.)));
    let mut changes = Changes::default();
    changes.files.push(file("src/a.rs", 0));
    changes.rows.push(Row::File(0));
    view.update(cx, |v, _| v.set_loaded(changes));
    cx.update(|window, cx| {
        window.refresh();
        window.simulate_next_frame(cx);
    });
    assert!(cx.debug_bounds("changes-side").is_none(), "SIDE_FIRST: the first frame drew the list beside the diff");
    assert!(cx.debug_bounds("changes-stacked").is_some(), "NOT_STACKED on the first frame");
}
