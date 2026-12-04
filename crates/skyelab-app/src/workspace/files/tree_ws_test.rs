//! Acceptance (#51): Open a surface → Files opens the Files tree on the shown thread's folder (not the Search tab),
//! the tree follows the thread on screen, and Search keeps its own row, shortcut and palette entry.

use super::super::add_project_rig::rig;
use super::super::threads_test::wait_until;
use super::super::*;
use crate::ui::test_support::snapshots;
use gpui::VisualTestContext;
use skyelab_core::Binding;
use std::path::{Path, PathBuf};

fn bind_api(home: &Path, c: &mut AccountsConfig) {
    c.add_binding(Binding::new(home.join("code/api"), "home".into()))
        .expect("bind ~/code/api");
}

/// Clicks the visible control named `name` in the right panel's Open a surface list.
fn pick_surface(name: &str, cx: &mut VisualTestContext) {
    let snaps = cx.update(|window, _| snapshots(window));
    let node = snaps
        .iter()
        .find(|s| {
            s.label() == Some(name)
                && s.visible()
                && s.path()
                    .iter()
                    .any(|id| id.to_string().contains("surfaces"))
        })
        .unwrap_or_else(|| {
            let names: Vec<_> = snaps.iter().filter_map(|s| s.label()).collect();
            panic!("no `{name}` in Open a surface; named: {names:?}")
        });
    cx.simulate_click(node.bounds().center(), gpui::Modifiers::none());
    cx.run_until_parked();
}

fn draft_in(ws: &Entity<Workspace>, dir: &Path, cx: &mut VisualTestContext) {
    ws.update(cx, |ws, cx| ws.add_project(dir.to_path_buf(), cx));
    wait_until(cx, "project listed", |cx| {
        ws.read_with(cx, |ws, _| ws.projects.iter().any(|p| p.path == dir))
    });
    let id = ws
        .read_with(cx, |ws, _| {
            ws.projects.iter().find(|p| p.path == dir).map(|p| p.id)
        })
        .expect("project");
    cx.dispatch_action(NewThreadIn { id });
    cx.run_until_parked();
}

fn tree_root(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<PathBuf> {
    ws.read_with(cx, |ws, cx| {
        let tree = ws.files.tree.as_ref()?.upgrade()?;
        Some(tree.read(cx).root.clone())
    })
}

#[gpui::test]
fn files_opens_the_tree_on_the_shown_threads_folder_and_follows_it(cx: &mut gpui::TestAppContext) {
    let (rig, cx) = rig(cx, bind_api);
    cx.executor().allow_parking();
    let (api, bound) = (rig.home.join("code/api"), rig.home.join("bound"));
    std::fs::create_dir_all(api.join("sub")).expect("mkdir");
    std::fs::write(api.join("sub/in.rs"), "\n").expect("write");
    std::fs::write(api.join("api.rs"), "\n").expect("write");
    std::fs::write(bound.join("bound.rs"), "\n").expect("write");
    draft_in(&rig.ws, &api, cx);
    cx.dispatch_action(super::super::layout::ToggleRightPanel);
    cx.run_until_parked();

    pick_surface("Files", cx);
    wait_until(cx, "the Files tree on A", |cx| {
        tree_root(&rig.ws, cx).as_deref() == Some(api.as_path())
    });
    rig.ws.read_with(cx, |ws, _| {
        assert!(
            ws.files.search.as_ref().and_then(|s| s.upgrade()).is_none(),
            "Files is the tree, not the Search tab"
        )
    });
    let tree = rig
        .ws
        .read_with(cx, |ws, _| ws.files.tree.as_ref().and_then(|t| t.upgrade()))
        .expect("tree tab");
    wait_until(cx, "A's file listed", |cx| {
        tree.read_with(cx, |t, _| t.rows.iter().any(|r| r.path == "api.rs"))
    });
    tree.update(cx, |t, cx| t.toggle("sub", cx));
    wait_until(cx, "sub open", |cx| {
        tree.read_with(cx, |t, _| t.rows.iter().any(|r| r.path == "sub/in.rs"))
    });

    // Another thread on screen: the open tab follows its folder.
    draft_in(&rig.ws, &bound, cx);
    wait_until(cx, "the tree follows B", |cx| {
        tree_root(&rig.ws, cx).as_deref() == Some(bound.as_path())
    });
    wait_until(cx, "B's file listed, A's gone", |cx| {
        tree.read_with(cx, |t, _| {
            t.rows.iter().any(|r| r.path == "bound.rs")
                && !t.rows.iter().any(|r| r.path == "api.rs")
        })
    });
    assert!(
        tree.read_with(cx, |t, _| t.tree.open.is_empty() && t.selected.is_none()),
        "another folder starts closed"
    );
}

#[gpui::test]
fn the_tree_shows_a_worktree_threads_worktree(cx: &mut gpui::TestAppContext) {
    use super::super::worktree_thread_test::{fixture, open_thread, send};
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    cx.dispatch_action(super::super::thread_worktree::ToggleWorktree);
    send(cx);
    wait_until(cx, "the worktree", |cx| {
        thread.read_with(cx, |t, _| {
            t.thread.as_ref().is_some_and(|r| r.worktree_path.is_some())
        })
    });
    let wt = thread
        .read_with(cx, |t, _| {
            t.thread.as_ref().and_then(|r| r.worktree_path.clone())
        })
        .expect("worktree");
    cx.dispatch_action(super::OpenFileTree);
    wait_until(cx, "the tree on the worktree", |cx| {
        tree_root(&ws, cx).as_deref() == Some(wt.as_path())
    });
}

/// Another machine's thread: the tree is that machine's (1.12), never a folder of this disk. Without the browse scope
/// there it lists nothing.
#[gpui::test]
fn a_remote_thread_page_opens_that_machines_tree(cx: &mut gpui::TestAppContext) {
    use super::super::env_harness::*;
    let remote = remote_side(FakeTailnet::default());
    let (ws, _, cx) = local_workspace(std::sync::Arc::default(), None, remote.options(), cx);
    connect(&ws, &remote, cx);
    wait_until(cx, "the remote row", |cx| {
        raw_sidebar(&ws, cx)
            .iter()
            .any(|(_, r)| r.iter().any(|r| r == "fix the login bug"))
    });
    click_row(&ws, "fix the login bug", cx);
    assert!(
        ws.read_with(cx, |ws, _| ws.shows_remote_thread()),
        "showing the other machine's thread"
    );
    cx.dispatch_action(super::OpenFileTree);
    cx.run_until_parked();
    let tree = ws
        .read_with(cx, |ws, _| ws.files.tree.as_ref().and_then(|t| t.upgrade()))
        .expect("the tree");
    tree.read_with(cx, |t, _| {
        assert!(t.remote.is_some() && super::preview::is_remote(&t.root));
        assert!(
            t.rows.is_empty(),
            "nothing listed without the browse scope there"
        );
    });
}

/// The one key bound to `action` in the Open a surface list.
fn surface_key(action: &dyn gpui::Action, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| {
        let keymap = cx.key_bindings();
        let keymap = keymap.borrow();
        keymap
            .bindings_for_action(action)
            .filter(|b| {
                b.predicate()
                    .is_some_and(|p| p.to_string().contains("Surfaces"))
            })
            .map(|b| {
                b.keystrokes()
                    .iter()
                    .map(|k| k.key().to_owned())
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect()
    })
}

#[gpui::test]
fn search_keeps_its_own_row_shortcut_and_palette_entry(cx: &mut gpui::TestAppContext) {
    let (rig, cx) = rig(cx, bind_api);
    cx.executor().allow_parking();
    draft_in(&rig.ws, &rig.home.join("code/api"), cx);
    cx.dispatch_action(super::super::layout::ToggleRightPanel);
    cx.run_until_parked();

    pick_surface("Search", cx);
    let search = rig.ws.read_with(cx, |ws, _| {
        ws.files.search.as_ref().and_then(|s| s.upgrade())
    });
    assert!(search.is_some(), "the Search row opens the Search tab");
    assert!(
        rig.ws
            .read_with(cx, |ws, _| ws.files.tree.as_ref().and_then(|t| t.upgrade()))
            .is_none()
    );

    assert_eq!(surface_key(&super::OpenFileTree, cx), ["f"]);
    assert_eq!(surface_key(&super::SearchFiles, cx), ["/"]);
    // Close it, then the shortcut opens it again, and never the tree.
    let search = search.expect("search");
    rig.ws.update_in(cx, |ws, window, cx| {
        ws.dock
            .update(cx, |d, cx| d.remove_panel(search, window, cx))
    });
    cx.run_until_parked();
    rig.ws
        .update_in(cx, |ws, window, cx| window.focus(&ws.focus.clone(), cx));
    cx.simulate_keystrokes(super::super::keys::SEARCH_FILES_KEY);
    cx.run_until_parked();
    rig.ws.read_with(cx, |ws, _| {
        assert!(ws.files.search.as_ref().and_then(|s| s.upgrade()).is_some());
        assert!(ws.files.tree.is_none());
    });

    assert_eq!(crate::palette::humanize("skyelab::OpenFileTree"), "Files");
    assert_eq!(
        crate::palette::humanize("skyelab::SearchFiles"),
        "Search in files"
    );
    assert!(crate::palette::listed("skyelab::OpenFileTree"));
}

/// Security: a link row pointing outside the thread folder, opened through the tree, shows the preview's refusal;
/// the outside file is never read or shown, and the tree never lists through the link.
#[gpui::test]
fn opening_a_link_row_that_leaves_the_folder_is_refused(cx: &mut gpui::TestAppContext) {
    use super::super::worktree_thread_test::{fixture, open_thread};
    let f = fixture();
    let outside = f.project.parent().expect("parent").join("outside");
    std::fs::create_dir_all(&outside).expect("mkdir");
    std::fs::write(outside.join("secret.txt"), "TOKEN=outside\n").expect("write");
    std::os::unix::fs::symlink(outside.join("secret.txt"), f.project.join("out-file"))
        .expect("link");
    std::os::unix::fs::symlink(&outside, f.project.join("out-dir")).expect("link");
    let (ws, _thread, cx) = open_thread(&f, cx);
    cx.dispatch_action(super::OpenFileTree);
    let tree = ws
        .read_with(cx, |ws, _| ws.files.tree.as_ref().and_then(|t| t.upgrade()))
        .expect("tree tab");
    wait_until(cx, "the links listed", |cx| {
        tree.read_with(cx, |t, _| t.rows.iter().any(|r| r.path == "out-file"))
    });
    for link in ["out-dir", "out-file"] {
        tree.update(cx, |t, cx| t.activate(link, cx));
        cx.run_until_parked();
    }
    assert_eq!(
        tree.read_with(cx, |t, _| t.reads.clone()),
        [""],
        "nothing read through a link"
    );
    cx.run_until_parked(); // the preview beside the tree is made on the tab's next draw
    let preview = tree
        .read_with(cx, |t, _| t.preview.clone())
        .expect("the preview beside the tree opened");
    wait_until(cx, "the refusal", |cx| {
        preview.read_with(cx, |p, _| p.note().is_some())
    });
    preview.read_with(cx, |p, cx| {
        assert_eq!(p.note(), Some("Not a file in this thread's folder."));
        assert!(!p.editor.read(cx).value().contains("TOKEN"));
    });
}

#[gpui::test]
fn an_open_tree_empties_when_the_page_shows_another_machines_thread(cx: &mut gpui::TestAppContext) {
    use super::super::env_harness::*;
    let remote = remote_side(FakeTailnet::default());
    let (ws, _, cx) = local_workspace(std::sync::Arc::default(), None, remote.options(), cx);
    let dir = tempfile::tempdir().expect("tempdir");
    let project = dir.path().canonicalize().expect("canon");
    std::fs::write(project.join("local.rs"), "\n").expect("write");
    ws.update(cx, |ws, cx| ws.add_project(project.clone(), cx));
    wait_until(cx, "project stored", |cx| {
        ws.read_with(cx, |ws, _| ws.project.is_some())
    });
    cx.dispatch_action(super::OpenFileTree);
    let tree = ws
        .read_with(cx, |ws, _| ws.files.tree.as_ref().and_then(|t| t.upgrade()))
        .expect("the tree on the local project");
    wait_until(cx, "the local file listed", |cx| {
        tree.read_with(cx, |t, _| t.rows.iter().any(|r| r.path == "local.rs"))
    });
    connect(&ws, &remote, cx);
    wait_until(cx, "the remote row", |cx| {
        raw_sidebar(&ws, cx)
            .iter()
            .any(|(_, r)| r.iter().any(|r| r == "fix the login bug"))
    });
    click_row(&ws, "fix the login bug", cx);
    wait_until(cx, "the local files gone", |cx| {
        tree.read_with(cx, |t, _| {
            t.rows.is_empty() && super::preview::is_remote(&t.root)
        })
    });
}
