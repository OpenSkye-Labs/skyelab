//! Acceptance (#51): the Files tab: keys move and fold, every row is a named control, a click opens the preview,
//! and a change on disk refreshes the tree without losing what was open, selected or scrolled.

use super::super::changes_model_test::{git, repo};
use super::tree::{FileTreePanel, OpenFile, bind_keys};
use crate::test_wait::wait_until;
use crate::ui::test_support::snapshots;
use gpui::{Entity, Focusable as _, TestAppContext, VisualTestContext};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

pub(super) struct Open {
    pub(super) tree: Entity<FileTreePanel>,
    pub(super) opened: Rc<RefCell<Vec<PathBuf>>>,
    _sub: gpui::Subscription,
}

pub(super) fn open(root: PathBuf, cx: &mut TestAppContext) -> (Open, &mut VisualTestContext) {
    cx.update(|cx| {
        crate::ui::init(cx);
        bind_keys(cx);
    });
    let (tree, cx) = cx.add_window_view(|window, cx| FileTreePanel::new(root, window, cx));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let sink = opened.clone();
    let sub = cx.update(|_, cx| {
        cx.subscribe(&tree, move |_, e: &OpenFile, _| {
            sink.borrow_mut().push(e.path.clone())
        })
    });
    tree.update_in(cx, |t, window, cx| window.focus(&t.focus_handle(cx), cx));
    wait_until(cx, "the root listed", |cx| {
        tree.read_with(cx, |t, _| !t.rows.is_empty())
    });
    (
        Open {
            tree,
            opened,
            _sub: sub,
        },
        cx,
    )
}

pub(super) fn selected(o: &Open, cx: &mut VisualTestContext) -> Option<String> {
    o.tree.read_with(cx, |t, _| t.selected.clone())
}

pub(super) fn paths(o: &Open, cx: &mut VisualTestContext) -> Vec<String> {
    o.tree
        .read_with(cx, |t, _| t.rows.iter().map(|r| r.path.clone()).collect())
}

/// src/{lib/,main.rs}, docs/guide.md, README.md, rust.toml, with main.rs modified and an untracked new.txt.
pub(super) fn project() -> (tempfile::TempDir, PathBuf) {
    let (tmp, root) = repo(&[("README.md", b"# demo\n"), ("rust.toml", b"\n")]);
    std::fs::create_dir_all(root.join("src/lib")).expect("mkdir");
    std::fs::create_dir_all(root.join("docs")).expect("mkdir");
    std::fs::write(root.join("src/main.rs"), "fn main() {}\n").expect("write");
    std::fs::write(root.join("src/lib/mod.rs"), "\n").expect("write");
    std::fs::write(root.join("docs/guide.md"), "guide\n").expect("write");
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "files"]);
    std::fs::write(root.join("src/main.rs"), "fn main() { todo!() }\n").expect("modify");
    std::fs::write(root.join("new.txt"), "fresh\n").expect("untracked");
    (tmp, root)
}

#[gpui::test]
fn arrows_move_open_and_close_and_enter_opens_a_file(cx: &mut TestAppContext) {
    cx.executor().allow_parking(); // git status runs as a real process
    let (_tmp, root) = project();
    let (o, cx) = open(root, cx);
    assert_eq!(
        paths(&o, cx),
        ["docs", "src", "new.txt", "README.md", "rust.toml"]
    );

    cx.simulate_keystrokes("down");
    assert_eq!(selected(&o, cx).as_deref(), Some("docs"));
    cx.simulate_keystrokes("down");
    assert_eq!(selected(&o, cx).as_deref(), Some("src"));
    cx.simulate_keystrokes("right");
    wait_until(cx, "src listed", |cx| paths(&o, cx).len() == 7);
    assert_eq!(
        paths(&o, cx),
        [
            "docs",
            "src",
            "src/lib",
            "src/main.rs",
            "new.txt",
            "README.md",
            "rust.toml"
        ]
    );
    assert_eq!(
        selected(&o, cx).as_deref(),
        Some("src"),
        "Right opens first"
    );
    cx.simulate_keystrokes("right");
    assert_eq!(
        selected(&o, cx).as_deref(),
        Some("src/lib"),
        "then steps in"
    );
    cx.simulate_keystrokes("down");
    assert_eq!(selected(&o, cx).as_deref(), Some("src/main.rs"));
    cx.simulate_keystrokes("enter");
    assert_eq!(*o.opened.borrow(), [PathBuf::from("src/main.rs")]);
    cx.simulate_keystrokes("left");
    assert_eq!(
        selected(&o, cx).as_deref(),
        Some("src"),
        "Left goes to the parent"
    );
    cx.simulate_keystrokes("left");
    assert_eq!(
        paths(&o, cx),
        ["docs", "src", "new.txt", "README.md", "rust.toml"]
    );
    cx.simulate_keystrokes("up");
    assert_eq!(selected(&o, cx).as_deref(), Some("docs"));
    cx.simulate_keystrokes("enter");
    wait_until(cx, "docs listed", |cx| paths(&o, cx).len() == 6);
    assert_eq!(
        o.opened.borrow().len(),
        1,
        "Enter on a folder only toggles it"
    );
    // Only the folders opened were ever read: never src/lib, never a walk.
    assert_eq!(
        o.tree.read_with(cx, |t, _| t.reads.clone()),
        ["", "src", "docs"]
    );

    // Type-to-find: the typed letters together pick the next row starting with them (case-insensitive).
    cx.simulate_keystrokes("r u");
    assert_eq!(
        selected(&o, cx).as_deref(),
        Some("rust.toml"),
        "\"ru\", not just \"r\""
    );
    // After a pause, "r" starts over: the next row starting with r, wrapping around.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1100));
    cx.simulate_keystrokes("r");
    assert_eq!(selected(&o, cx).as_deref(), Some("README.md"));
    // Within the pause, letters add up: "rea" from README.md stays there.
    cx.simulate_keystrokes("e a");
    assert_eq!(selected(&o, cx).as_deref(), Some("README.md"));
}

#[cfg(unix)]
#[gpui::test]
fn a_link_row_opens_as_a_file_and_never_expands(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let base = tmp.path().canonicalize().expect("canon");
    let (root, outside) = (base.join("app"), base.join("outside"));
    std::fs::create_dir_all(&root).expect("mkdir");
    std::fs::create_dir_all(&outside).expect("mkdir");
    std::fs::write(outside.join("secret.txt"), "TOKEN").expect("write");
    std::os::unix::fs::symlink(&outside, root.join("out")).expect("link");
    let (o, cx) = open(root, cx);
    assert_eq!(paths(&o, cx), ["out"]);
    cx.simulate_keystrokes("down right enter");
    cx.run_until_parked();
    assert_eq!(paths(&o, cx), ["out"], "a link never expands");
    assert_eq!(o.tree.read_with(cx, |t, _| t.reads.clone()), [""]);
    // The preview resolves it and refuses what lies outside (skyelab_core::files::read_preview).
    assert_eq!(*o.opened.borrow(), [PathBuf::from("out")]);
}

#[gpui::test]
fn every_row_is_a_named_control_and_its_click_does_what_a_click_does(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (_tmp, root) = project();
    let (o, cx) = open(root, cx);
    wait_until(cx, "git marks", |cx| {
        o.tree.read_with(cx, |t, _| t.marks.dir_changed("src"))
    });
    o.tree.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let snaps = cx.update(|window, _| snapshots(window));
    let rows: Vec<_> = snaps
        .iter()
        .filter(|s| s.role() == Some(gpui::accesskit::Role::Button))
        // The header's buttons are buttons too; the rows are the rest.
        .filter(|s| !matches!(s.label(), Some("Refresh files" | "Expand all folders")))
        .collect();
    let mut names: Vec<_> = rows.iter().filter_map(|s| s.label()).collect();
    names.sort();
    assert_eq!(
        names,
        [
            "README.md",
            "docs",
            "new.txt, untracked",
            "rust.toml",
            "src, has changes"
        ]
    );
    let src = rows
        .iter()
        .find(|s| s.label() == Some("src, has changes"))
        .expect("src row");
    assert_eq!(src.expanded(), Some(false));
    assert!(
        snaps
            .iter()
            .any(|s| s.role() == Some(gpui::accesskit::Role::List) && s.label() == Some("Files")),
        "the rows sit in a list named Files"
    );

    cx.simulate_click(src.bounds().center(), gpui::Modifiers::none());
    wait_until(cx, "src opened", |cx| paths(&o, cx).len() == 7);
    o.tree.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let snaps = cx.update(|window, _| snapshots(window));
    let main = snaps
        .iter()
        .find(|s| s.label() == Some("src/main.rs, modified"))
        .expect("main.rs row, named by its path and state");
    assert_eq!(main.role(), Some(gpui::accesskit::Role::Button));
    cx.simulate_click(main.bounds().center(), gpui::Modifiers::none());
    assert_eq!(*o.opened.borrow(), [PathBuf::from("src/main.rs")]);
    let main = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some("src/main.rs, modified"))
        .expect("main.rs row");
    assert_eq!(main.selected(), Some(true), "a click selects the row");
}

#[gpui::test]
fn a_cut_folder_says_so(cx: &mut TestAppContext) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().canonicalize().expect("canon");
    for i in 0..(super::tree::MAX_ENTRIES + 5) {
        std::fs::write(root.join(format!("f{i:05}.txt")), "").expect("write");
    }
    let (o, cx) = open(root, cx);
    let last = o
        .tree
        .read_with(cx, |t, _| t.rows.last().cloned())
        .expect("rows");
    assert!(
        matches!(last.kind, super::tree_model::RowKind::More(n) if n == super::tree::MAX_ENTRIES),
        "{last:?}"
    );
    // Left on a top-level row has no folder to go to: the note row (path "") is never selected.
    cx.simulate_keystrokes("down left");
    assert_eq!(selected(&o, cx).as_deref(), Some("f00000.txt"));
}

#[gpui::test]
fn a_change_on_disk_keeps_open_folders_selection_and_scroll(cx: &mut TestAppContext) {
    cx.executor().allow_parking(); // a real folder watch
    cx.update(crate::workspace::folder_watch::init);
    let (_tmp, root) = project();
    for i in 0..300 {
        std::fs::write(root.join(format!("z{i:03}.txt")), "").expect("write");
    }
    let (o, cx) = open(root.clone(), cx);
    cx.simulate_keystrokes("down down right");
    wait_until(cx, "src listed", |cx| {
        paths(&o, cx).contains(&"src/main.rs".to_string())
    });
    o.tree.update(cx, |t, cx| {
        t.scroll.scroll_to_item(150, gpui::ScrollStrategy::Top);
        cx.notify(); // the scroll applies when the list draws
    });
    cx.run_until_parked();
    let offset = o
        .tree
        .read_with(cx, |t, _| t.scroll.0.borrow().base_handle.offset());
    assert!(offset.y < gpui::px(0.), "scrolled down: {offset:?}");
    wait_until(cx, "watch ready", |cx| {
        cx.update(|_, cx| crate::workspace::folder_watch::FolderWatches::ready(&root, cx))
    });

    std::fs::write(root.join("src/added.rs"), "\n").expect("write");
    std::fs::write(root.join("README.md"), "# changed\n").expect("write");
    wait_until(cx, "the new file shows", |cx| {
        paths(&o, cx).contains(&"src/added.rs".to_string())
    });
    wait_until(cx, "and is marked untracked", |cx| {
        o.tree.read_with(cx, |t, _| {
            t.marks.file("src/added.rs") == Some(super::tree_model::Mark::Untracked)
        })
    });
    wait_until(cx, "README.md marked modified", |cx| {
        o.tree.read_with(cx, |t, _| {
            t.marks.file("README.md") == Some(super::tree_model::Mark::Modified)
        })
    });
    assert_eq!(selected(&o, cx).as_deref(), Some("src"));
    assert!(
        paths(&o, cx).contains(&"src/main.rs".to_string()),
        "src stays open"
    );
    assert_eq!(
        o.tree
            .read_with(cx, |t, _| t.scroll.0.borrow().base_handle.offset()),
        offset
    );
}
