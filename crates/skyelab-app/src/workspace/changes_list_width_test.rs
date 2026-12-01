//! #122, the part its fix left out: at the reporter's window (about 1,940 × 1,290 pt, sidebar and tools panel open)
//! the Changes panel's file list was about 110 pt, so a 20-character test file's name kept only its ends. The fix
//! PRs checked the Files split at their own window size and closed the issue with this part undone.

use super::changes_model_test::git;
use super::layout::ToggleRightPanel;
use super::shown_text;
use super::thread_worktree::OpenChanges;
use super::*;
use crate::ui::dock::DockPlacement;
use gpui::{px, size};

const NAME: &str = "upload_retry_test.rs"; // 20 characters

#[gpui::test]
fn a_twenty_character_file_name_shows_whole_at_the_default_window(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    git(&f.project_dir, &["init", "-q", "-b", "main"]);
    let file = f.project_dir.join("tests").join(NAME);
    std::fs::create_dir_all(file.parent().expect("parent")).expect("folder");
    std::fs::write(&file, "one\n").expect("file");
    git(&f.project_dir, &["add", "-A"]);
    git(&f.project_dir, &["commit", "-q", "-m", "init"]);
    std::fs::write(&file, "two\n").expect("edit");

    let (ws, cx) = open_workspace(&f, cx);
    let _thread = project_thread(&f, &ws, cx);
    cx.simulate_resize(size(px(1940.), px(1290.)));
    cx.dispatch_action(OpenChanges);
    cx.run_until_parked();
    if !ws.read_with(cx, |ws, cx| {
        ws.dock.read(cx).is_dock_open(DockPlacement::Right)
    }) {
        cx.dispatch_action(ToggleRightPanel);
        cx.run_until_parked();
    }
    shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();

    let path = format!("tests/{NAME}");
    let stem = super::changes_names_fit_test::shown_fitting(cx, &format!("file-stem:{path}"));
    let ext = super::changes_names_fit_test::shown_fitting(cx, &format!("file:{path}"));
    assert_eq!(
        format!("{stem}{ext}"),
        NAME,
        "NAME_CUT: the Changes list at the default window shows {stem:?}{ext:?}"
    );
}
