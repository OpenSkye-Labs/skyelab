//! Acceptance (#97): a row's right-click menu (also Shift+F10 on the selected row): Open in preview, Copy path, Copy
//! relative path, Reveal in Finder (Explorer, file manager), Add to prompt. A folder has no Open in preview; Add to
//! prompt is off while the window shows no thread.

use super::tree::{MentionFile, revealed_in_file_manager};
use super::tree_filter_test::click;
use super::tree_view_test::{open, paths, project};
use crate::test_wait::wait_until;
use crate::ui::test_support::{ElementSnapshot, snapshots};
use gpui::{
    Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext, VisualTestContext,
};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

const REVEAL: &str = if cfg!(target_os = "macos") {
    "Reveal in Finder"
} else if cfg!(windows) {
    "Reveal in File Explorer"
} else {
    "Reveal in file manager"
};

fn node(cx: &mut VisualTestContext, name: &str) -> Option<ElementSnapshot> {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(name) && s.visible())
}

fn right_click(cx: &mut VisualTestContext, row: &str) {
    let at = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label().is_some_and(|l| l.starts_with(row)) && s.visible())
        .unwrap_or_else(|| panic!("no row {row:?}"))
        .bounds()
        .center();
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Right,
        position: at,
        modifiers: Modifiers::none(),
        click_count: 1,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        button: MouseButton::Right,
        position: at,
        modifiers: Modifiers::none(),
        click_count: 1,
    });
    cx.run_until_parked();
}

fn menu_items(cx: &mut VisualTestContext) -> Vec<String> {
    let all = [
        "Open in preview",
        "Copy path",
        "Copy relative path",
        REVEAL,
        "Add to prompt",
    ];
    all.iter()
        .filter(|n| node(cx, n).is_some())
        .map(|n| n.to_string())
        .collect()
}

#[gpui::test]
fn a_file_rows_menu_copies_reveals_opens_and_mentions(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (_tmp, root) = project();
    let (o, cx) = open(root.clone(), cx);
    let mentioned = Rc::new(RefCell::new(Vec::<String>::new()));
    let sink = mentioned.clone();
    let _sub = cx.update(|_, cx| {
        cx.subscribe(&o.tree, move |_, e: &MentionFile, _| {
            sink.borrow_mut().push(e.path.clone())
        })
    });
    o.tree.update(cx, |t, cx| t.toggle("src", cx));
    wait_until(cx, "src listed", |cx| paths(&o, cx).len() == 7);
    o.tree.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();

    right_click(cx, "src/main.rs, modified");
    assert_eq!(
        menu_items(cx),
        [
            "Open in preview",
            "Copy path",
            "Copy relative path",
            REVEAL,
            "Add to prompt"
        ],
        "MENU_ITEMS"
    );
    assert_eq!(
        node(cx, "Add to prompt").and_then(|n| n.disabled()),
        Some(true),
        "MENTION_WITHOUT_THREAD: no thread on screen, so Add to prompt is off"
    );
    click(cx, "Copy path");
    let abs = root.join("src/main.rs").to_string_lossy().into_owned();
    assert_eq!(
        cx.read_from_clipboard().and_then(|c| c.text()),
        Some(abs.clone()),
        "COPY_PATH: the absolute path"
    );

    right_click(cx, "src/main.rs, modified");
    click(cx, "Copy relative path");
    assert_eq!(
        cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
        Some("src/main.rs"),
        "COPY_RELATIVE"
    );

    right_click(cx, "src/main.rs, modified");
    click(cx, REVEAL);
    assert_eq!(
        revealed_in_file_manager(),
        [root.join("src/main.rs")],
        "REVEAL_PATH"
    );

    right_click(cx, "src/main.rs, modified");
    click(cx, "Open in preview");
    assert_eq!(*o.opened.borrow(), [PathBuf::from("src/main.rs")], "OPEN");

    o.tree.update(cx, |t, cx| t.set_mention_ok(true, cx));
    right_click(cx, "src/main.rs, modified");
    click(cx, "Add to prompt");
    assert_eq!(*mentioned.borrow(), ["src/main.rs"], "MENTION");
}

#[gpui::test]
fn a_folder_has_no_open_and_shift_f10_opens_the_selected_rows_menu(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (_tmp, root) = project();
    let (_o, cx) = open(root, cx);
    cx.simulate_keystrokes("down"); // docs
    cx.simulate_keystrokes("shift-f10");
    cx.run_until_parked();
    assert_eq!(
        menu_items(cx),
        ["Copy path", "Copy relative path", REVEAL, "Add to prompt"],
        "FOLDER_MENU (opened from the keyboard)"
    );
}

/// The menu's Add to prompt reaches the shown thread's composer as `@path `.
#[cfg(unix)]
#[gpui::test]
fn add_to_prompt_mentions_the_file_in_the_composer(cx: &mut TestAppContext) {
    use super::super::worktree_thread_test::{fixture, open_thread_with};
    let f = fixture();
    std::fs::create_dir_all(f.project.join("src")).expect("mkdir");
    std::fs::write(f.project.join("src/main.rs"), "fn main() {}\n").expect("write");
    let (ws, thread, cx) = open_thread_with(&f, false, cx);
    thread.update_in(cx, |t, window, cx| {
        t.prompt
            .update(cx, |p, cx| p.set_value("look at", window, cx))
    });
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
    right_click(cx, "src/main.rs");
    click(cx, "Add to prompt");
    let text = thread.read_with(cx, |t, cx| t.prompt.read(cx).value().to_string());
    assert_eq!(text, "look at @src/main.rs ", "COMPOSER_MENTION");
}
