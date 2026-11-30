//! Acceptance (#46): a preview with no unsaved edits follows its file on disk by itself (an agent's edit shows at
//! once, the caret where it was); only unsaved edits make it ask (Reload / Overwrite).

use super::*;
use crate::workspace::worktree_thread_test::{fixture, open_thread_with};
use gpui::VisualTestContext;

fn lines(n: usize, tag: &str) -> String {
    (1..=n).map(|i| format!("{tag} line {i}\n")).collect()
}

fn open<'a>(
    text: &str,
    cx: &'a mut gpui::TestAppContext,
) -> (
    crate::workspace::worktree_thread_test::Fixture,
    Entity<PreviewPanel>,
    &'a mut VisualTestContext,
) {
    let f = fixture();
    std::fs::write(f.project.join("notes.txt"), text).expect("write");
    let (ws, _thread, cx) = open_thread_with(&f, true, cx);
    let root = f.project.clone();
    ws.update_in(cx, |ws, window, cx| {
        ws.open_preview(root, "notes.txt".into(), None, window, cx)
    });
    cx.run_until_parked();
    let p = ws
        .read_with(cx, |ws, _| {
            ws.files.preview.as_ref().and_then(|p| p.upgrade())
        })
        .expect("the Preview tab");
    (f, p, cx)
}

fn text(p: &Entity<PreviewPanel>, cx: &mut VisualTestContext) -> String {
    p.read_with(cx, |p, cx| p.editor.read(cx).value().to_string())
}

/// The agent writes the file, and the folder watch reports it.
fn agent_writes(
    f: &crate::workspace::worktree_thread_test::Fixture,
    p: &Entity<PreviewPanel>,
    text: &str,
    cx: &mut VisualTestContext,
) {
    std::fs::write(f.project.join("notes.txt"), text).expect("write");
    p.update(cx, |p, cx| p.disk_changed(cx));
    cx.run_until_parked();
}

#[gpui::test]
fn a_clean_preview_follows_an_outside_edit(cx: &mut gpui::TestAppContext) {
    let (f, p, cx) = open(&lines(200, "old"), cx);
    p.update_in(cx, |p, window, cx| {
        p.editor
            .update(cx, |e, cx| e.set_cursor_position(119, 3, window, cx))
    });
    cx.run_until_parked();
    let new = lines(200, "new");
    agent_writes(&f, &p, &new, cx);
    assert_eq!(
        text(&p, cx),
        new,
        "NOT_FOLLOWED: the preview kept the old text"
    );
    p.read_with(cx, |p, cx| {
        assert!(
            p.edit.banner.is_none(),
            "BANNER: a clean preview asked to reload"
        );
        assert!(!p.unsaved(), "a reload is not an edit");
        assert_eq!(
            p.editor.read(cx).cursor_position(),
            (119, 3),
            "CARET_MOVED: the caret left its line"
        );
    });
}

#[gpui::test]
fn edit_mode_without_edits_follows_too_and_saves_over_the_new_text(cx: &mut gpui::TestAppContext) {
    let (f, p, cx) = open("hello\n", cx);
    p.update_in(cx, |p, window, cx| p.toggle_edit(window, cx));
    cx.run_until_parked();
    agent_writes(&f, &p, "agent\n", cx);
    assert_eq!(text(&p, cx), "agent\n", "NOT_FOLLOWED in Edit mode");
    assert!(p.read_with(cx, |p, _| p.edit.banner.is_none()));
    // The new text is the base now: an edit saves over it with no "changed on disk".
    p.update_in(cx, |p, window, cx| {
        p.editor.update(cx, |e, cx| {
            e.set_cursor_position(0, 0, window, cx);
            e.focus(window, cx)
        })
    });
    cx.simulate_keystrokes("x");
    let save = if cfg!(target_os = "macos") {
        "cmd-s"
    } else {
        "ctrl-s"
    };
    cx.simulate_keystrokes(save);
    cx.run_until_parked();
    assert_eq!(
        std::fs::read_to_string(f.project.join("notes.txt")).expect("read"),
        "xagent\n",
        "STALE_BASE: the save compared against the old text"
    );
}

#[gpui::test]
fn unsaved_edits_still_ask(cx: &mut gpui::TestAppContext) {
    let (f, p, cx) = open("hello\n", cx);
    p.update_in(cx, |p, window, cx| p.toggle_edit(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("x");
    cx.run_until_parked();
    agent_writes(&f, &p, "agent\n", cx);
    assert_eq!(
        text(&p, cx),
        "xhello\n",
        "LOST_EDITS: a reload dropped unsaved edits"
    );
    assert!(
        p.read_with(cx, |p, _| p.edit.banner == Some(edit::Banner::Changed)),
        "a real conflict still asks"
    );
}

/// #122: a preview whose file was deleted says so and offers Close, not "changed on disk" and Reload.
#[gpui::test]
fn a_deleted_file_says_it_is_gone(cx: &mut gpui::TestAppContext) {
    let (f, p, cx) = open(&lines(5, "old"), cx);
    std::fs::remove_file(f.project.join("notes.txt")).expect("delete");
    p.update(cx, |p, cx| p.disk_changed(cx));
    cx.run_until_parked();
    let names: Vec<String> = cx
        .update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    assert!(
        names.iter().any(|n| n == "This file was deleted."),
        "NOT_GONE: {names:?}"
    );
    assert!(
        names.iter().any(|n| n == "Close file"),
        "NO_CLOSE: {names:?}"
    );
    assert!(
        !names
            .iter()
            .any(|n| n == "Reload" || n.contains("changed on disk")),
        "STILL_CHANGED: {names:?}"
    );
    crate::workspace::files::tree_filter_test::click(cx, "Close file");
    assert!(
        cx.update(|window, _| crate::ui::test_support::snapshots(window))
            .iter()
            .all(|s| s.label() != Some("Close file")),
        "NOT_CLOSED: the deleted file's tab is still shown"
    );
}
