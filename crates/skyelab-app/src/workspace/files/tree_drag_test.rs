//! Acceptance (#97): dragging a Files row onto the composer mentions the file there, as `@path `.

use super::mention_text;
use std::path::Path;

#[test]
fn a_mention_is_relative_to_the_threads_folder_else_absolute() {
    let cwd = Path::new("/w/app");
    assert_eq!(
        mention_text(cwd, Path::new("/w/app"), "src/main.rs"),
        "@src/main.rs ",
        "INSIDE"
    );
    assert_eq!(
        mention_text(cwd, Path::new("/w/app/src"), "lib/a.rs"),
        "@src/lib/a.rs ",
        "SUBFOLDER_TREE"
    );
    assert_eq!(
        mention_text(cwd, Path::new("/w/other"), "b.rs"),
        "@/w/other/b.rs ",
        "OUTSIDE: absolute"
    );
}

#[cfg(unix)]
#[gpui::test]
fn dropping_a_row_on_the_composer_mentions_it(cx: &mut gpui::TestAppContext) {
    use super::super::worktree_thread_test::{fixture, open_thread_with};
    use crate::test_wait::wait_until;
    use crate::ui::test_support::snapshots;
    use gpui::{Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, point, px};

    let f = fixture();
    std::fs::create_dir_all(f.project.join("src")).expect("mkdir");
    std::fs::write(f.project.join("src/main.rs"), "fn main() {}\n").expect("write");
    let (ws, thread, cx) = open_thread_with(&f, false, cx);
    cx.dispatch_action(super::OpenFileTree);
    let t = ws
        .read_with(cx, |ws, _| ws.files.tree.as_ref().and_then(|t| t.upgrade()))
        .expect("Files tab");
    t.update(cx, |t, cx| t.toggle("src", cx));
    wait_until(cx, "src listed", |cx| {
        t.read_with(cx, |t, _| t.rows.iter().any(|r| r.path == "src/main.rs"))
    });
    t.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let snaps = cx.update(|window, _| snapshots(window));
    let from = snaps
        .iter()
        .find(|s| s.label().is_some_and(|l| l.starts_with("src/main.rs")) && s.visible())
        .expect("main.rs row")
        .bounds()
        .center();
    let to = snaps
        .iter()
        .find(|s| s.label() == Some("Message prompt"))
        .expect("the composer's prompt")
        .bounds()
        .center();

    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: from,
        modifiers: Modifiers::none(),
        click_count: 1,
        first_mouse: false,
    });
    // The first move only starts the drag; the next ones carry it.
    for at in [from + point(px(8.), px(0.)), to, to] {
        cx.simulate_event(MouseMoveEvent {
            position: at,
            pressed_button: Some(MouseButton::Left),
            modifiers: Modifiers::none(),
        });
    }
    cx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position: to,
        modifiers: Modifiers::none(),
        click_count: 1,
    });
    cx.run_until_parked();
    let text = thread.read_with(cx, |t, cx| t.prompt.read(cx).value().to_string());
    assert_eq!(text, "@src/main.rs ", "DROP_MENTION");
    assert!(
        t.read_with(cx, |t, _| t.preview.is_none()),
        "a drag is not a click: nothing opened"
    );
}
