//! #251 item 3: under the tab strip's "Changes" tab, the panel's header said "Changes" again, and the scope buttons
//! (Working tree, Since thread start, Rewind to before turn 1…) wrapped onto two or three rows. The header names the
//! folder alone (a PR's tab keeps its PR title), and the scope is one picker beside Rewind, one line at 400 px.

use super::changes::ChangesView;
use super::changes_model::{ChangedFile, Changes, Row, Scope};
use skyelab_git::ChangeKind;
use crate::ui::shown_text;
use crate::ui::test_support::snapshots;
use gpui::{AppContext as _, IntoElement as _, TestAppContext, point, px, size};
use std::path::PathBuf;

fn drawn(scope: Scope, width: f32, cx: &mut TestAppContext) -> (tempfile::TempDir, &mut gpui::VisualTestContext) {
    super::env_harness::setup(cx);
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("app");
    std::fs::create_dir(&path).expect("folder");
    let cx = cx.add_empty_window();
    let view = cx.update(|window, cx| cx.new(|cx| ChangesView::new(path, None, "app".into(), None, window, cx)));
    view.update(cx, |v, cx| v.set_scope(scope, cx));
    cx.run_until_parked();
    let changes = Changes {
        files: vec![ChangedFile {
            path: PathBuf::from("src/main.rs"),
            old_path: None,
            kind: ChangeKind::Modified,
            binary: false,
            first_row: 0,
        }],
        rows: vec![Row::File(0)],
        ..Default::default()
    };
    view.update(cx, |v, _| v.set_loaded(changes));
    shown_text::clear();
    cx.draw(point(px(0.), px(0.)), size(px(width), px(600.)), |_, _| view.clone().into_any_element());
    (dir, cx)
}

#[gpui::test]
fn the_header_does_not_repeat_the_tab_name(cx: &mut TestAppContext) {
    let (_dir, cx) = drawn(Scope::Working, 560., cx);
    let titles: Vec<String> = shown_text::shown("changes-title").into_iter().map(|(t, _)| t).collect();
    assert!(titles.is_empty(), "DUPLICATE: the header still draws {titles:?} under the Changes tab");
    let heading = cx.debug_bounds("changes-heading").expect("the header's heading");
    assert!(heading.size.width > px(0.), "the folder name keeps the header's left side");
    let snaps = cx.update(|window, _| snapshots(window));
    assert!(snaps.iter().any(|s| s.label() == Some("Refresh changes")), "Refresh stays");
}

#[gpui::test]
fn the_scope_row_is_one_line_at_400(cx: &mut TestAppContext) {
    let (_dir, cx) = drawn(Scope::Turn(1), 400., cx);
    let snaps = cx.update(|window, _| snapshots(window));
    let top = |name: &str| {
        snaps
            .iter()
            .find(|s| s.label() == Some(name))
            .unwrap_or_else(|| panic!("{name} is drawn"))
            .bounds()
            .top()
    };
    let row = top("Scope: Turn 1");
    assert_eq!(top("Rewind to before turn 1…"), row, "WRAPPED: Rewind is on another line than the scope picker");
}
