//! Changes and git on another machine (R6, protocol 1.12): a remote thread's footer shows that machine's branch and
//! changed files, its Changes tab shows that machine's diff, and Commit and Push go there; a new thread there can
//! ask for its own worktree. Nothing of it reads or writes this machine's disk or store.

use super::super::changes::ChangesView;
use super::super::thread::{GitAction, ThreadViewEvent};
use super::*;
use skyelab_core::DeviceScope;
use skyelab_protocol::GitOp;

/// The remote thread's page, its machine letting this device read folders there.
fn opened(
    cx: &mut TestAppContext,
) -> (
    RemoteSide,
    tempfile::TempDir,
    Entity<Workspace>,
    SharedStore,
    Entity<ThreadView>,
    &mut VisualTestContext,
) {
    let folder = test_folder();
    let cwd = std::fs::canonicalize(folder.path()).expect("canon");
    std::fs::create_dir_all(cwd.join("src")).expect("src");
    std::fs::write(cwd.join("src/main.rs"), "fn main() {}\n").expect("file");
    std::fs::write(cwd.join(".env"), "SECRET=1\n").expect("hidden");
    // A git repo (the footer's count is git's) on a machine with an account (one with none shares no folders).
    let init = std::process::Command::new("git").args(["init", "-q"]).arg(&cwd).status().expect("git");
    assert!(init.success(), "git init");
    let accounts = cwd.join(".accounts.toml");
    let config_dir = cwd.join(".claude-work").display().to_string();
    let text = format!("[[account]]\nid = \"work\"\nlabel = \"Work\"\nconfig_dir = {config_dir:?}\n");
    std::fs::write(&accounts, text).expect("accounts.toml");
    let mut remote = RemoteSide::with(FakeTailnet::default(), cwd.to_str().expect("utf8"), ROW);
    remote.accounts = Some(accounts);
    remote.serve();
    let scopes = vec![DeviceScope::OperateThreads, DeviceScope::BrowseFolders];
    let approvals = skyelab_daemon::testing::approvals();
    remote.daemon.as_ref().expect("served").set_scopes(vec![(approvals[0].clone(), scopes)]);
    let (ws, local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    connect(&ws, &remote, cx);
    wait_until(cx, "the remote row", |cx| {
        raw_sidebar(&ws, cx).into_iter().flat_map(|(_, r)| r).any(|r| r == ROW)
    });
    click_row(&ws, ROW, cx);
    wait_until(cx, "the thread page", |cx| ws.read_with(cx, |ws, _| ws.remote_tabs().len()) == 1);
    let view = ws.read_with(cx, |ws, _| ws.remote_tabs()[0].clone());
    // That machine reads the folder for this device: a refusal fails here with its reason, never as a 60 s wait.
    let env = view.read_with(cx, |v, _| v.remote_env().cloned()).expect("the machine");
    let client = env.read_with(cx, |e, _| e.client());
    let at = skyelab_protocol::GitAt::Thread(remote.thread_id);
    match client.git(at, GitOp::Branch).recv_timeout(std::time::Duration::from_secs(20)) {
        Ok(skyelab_protocol::GitReply::Branch(_)) => {}
        other => panic!("that machine doesn't read the test folder for this device: {other:?}"),
    }
    (remote, folder, ws, local, view, cx)
}

/// A folder another device may reach. Windows keeps temp folders in `~\AppData\Local\Temp`, and `~\AppData` is one
/// another device never reaches (R5's denied list), so there it is made in the build's target folder.
fn test_folder() -> tempfile::TempDir {
    if cfg!(windows) {
        let target = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/remote-test");
        std::fs::create_dir_all(&target).expect("target dir");
        return tempfile::tempdir_in(target).expect("folder");
    }
    tempfile::tempdir().expect("folder")
}

fn ops(remote: &RemoteSide) -> Vec<GitOp> {
    remote.agents.git.lock().expect("git").iter().map(|(_, op)| op.clone()).collect()
}

#[gpui::test]
fn the_footer_and_changes_tab_show_that_machines_diff_and_commit_and_push_go_there(
    cx: &mut TestAppContext,
) {
    let (remote, _folder, ws, local, view, cx) = opened(cx);
    // The right dock's "Open a surface" offers that machine's Files and Diff; Search reads this disk, so not it.
    ws.update(cx, |ws, cx| ws.refresh_details(cx));
    let (files_and_diff, search) = ws.read_with(cx, |ws, cx| ws.surfaces.read(cx).offers());
    assert!(files_and_diff && !search, "Files and Diff from that machine, no Search here");
    wait_until(cx, "that machine's branch in the footer", |cx| {
        view.read_with(cx, |v, _| {
            v.composer.footer.branch.as_deref() == Some("main") && v.composer.footer.changes == Some(1)
        })
    });
    view.update(cx, |_, cx| cx.emit(ThreadViewEvent::OpenChanges));
    let tab: Entity<ChangesView> = {
        wait_until(cx, "the Changes tab", |cx| {
            ws.read_with(cx, |ws, _| ws.changes_views.iter().any(|c| c.upgrade().is_some()))
        });
        ws.read_with(cx, |ws, _| ws.changes_views[0].upgrade().expect("tab"))
    };
    wait_until(cx, "that machine's diff", |cx| {
        tab.read_with(cx, |c, _| c.changes.as_ref().is_some_and(|c| c.files.len() == 1))
    });
    tab.read_with(cx, |c, _| {
        let changes = c.changes.as_ref().expect("loaded");
        assert_eq!(changes.files[0].path, std::path::PathBuf::from("a.txt"));
        assert!(changes.rows.iter().any(|r| matches!(r, super::super::changes_model::Row::Line { text, .. } if text == "two")));
        assert!(c.error.is_none(), "{:?}", c.error);
        assert!(!c.commentable(), "no line comments on another machine's diff");
    });

    // Every file ticked: Commit takes every change, only while that machine's tree is the one shown.
    let ticked = tab.read_with(cx, |c, _| c.selected.contains(std::path::Path::new("a.txt")));
    if !ticked {
        tab.update(cx, |c, cx| c.toggle_tick("a.txt".into(), cx));
    }
    let message = tab.read_with(cx, |c, _| c.commit_message.clone());
    message.update_in(cx, |s, window, cx| s.set_value("edit a", window, cx));
    tab.update_in(cx, |c, window, cx| c.run_git(GitAction::CommitPush, window, cx));
    wait_until(cx, "commit, then push", |cx| {
        let error = tab.read_with(cx, |c, _| c.publish_error.clone());
        assert!(error.is_none(), "{error:?}");
        ops(&remote).contains(&GitOp::Push)
    });
    let commit = ops(&remote).into_iter().find(|op| matches!(op, GitOp::Commit { .. }));
    assert_eq!(
        commit,
        Some(GitOp::Commit {
            message: "edit a".into(),
            paths: vec!["a.txt".into()],
            tree: "a".repeat(40),
        })
    );
    wait_until(cx, "the push's note", |cx| {
        tab.read_with(cx, |c, _| c.publish_note.as_deref() == Some("ran \"push\""))
    });
    let threads = remote.agents.git.lock().expect("git").iter().all(|(t, _)| *t == Some(remote.thread_id));
    assert!(threads, "every call named the thread there");
    // Nothing of it here: no thread in this machine's store.
    assert!(local.lock().expect("local").list_all_threads().expect("threads").is_empty());
}

#[gpui::test]
fn a_new_thread_there_can_ask_for_its_own_worktree(cx: &mut TestAppContext) {
    let (remote, _folder, ws, _local, _view, cx) = opened(cx);
    let project_id = remote.project_id;
    ws.update_in(cx, |ws, window, cx| {
        ws.new_thread_on(
            &super::super::env_mode::NewThreadOn {
                host: NODE_NAME.into(),
                id: project_id,
            },
            window,
            cx,
        )
    });
    wait_until(cx, "the new thread's page", |cx| ws.read_with(cx, |ws, _| ws.remote_tabs().len()) == 2);
    let draft = ws.read_with(cx, |ws, cx| {
        ws.remote_tabs().into_iter().find(|t| t.read(cx).remote_thread_id().is_none()).expect("draft")
    });
    draft.update_in(cx, |v, window, cx| {
        v.wt.use_worktree = true;
        v.send_text("start there", window, cx);
    });
    wait_until(cx, "the start", |_| remote.ran().iter().any(|r| matches!(r, Ran::Start(_, p) if p == "start there")));
    let sent = remote.agents.options.lock().expect("options").clone();
    assert!(sent.iter().any(|o| o.worktree), "{sent:?}");
}

#[gpui::test]
fn the_files_tab_lists_and_previews_that_machines_files_read_only(cx: &mut TestAppContext) {
    let (_remote, _folder, ws, _local, _view, cx) = opened(cx);
    cx.dispatch_action(super::super::files::OpenFileTree);
    let tree = {
        wait_until(cx, "the tree", |cx| ws.read_with(cx, |ws, _| ws.files.tree.is_some()));
        ws.read_with(cx, |ws, _| ws.files.tree.as_ref().and_then(|t| t.upgrade()).expect("tree"))
    };
    wait_until(cx, "that machine's folder listed", |cx| {
        tree.read_with(cx, |t, _| t.rows.iter().any(|r| r.path == "src"))
    });
    tree.read_with(cx, |t, _| {
        assert!(!t.rows.iter().any(|r| r.path == ".env"), "no hidden file from another machine");
    });
    // Its change marks are that machine's (1.14): the untracked file there and the folder holding it.
    wait_until(cx, "that machine's marks", |cx| {
        tree.read_with(cx, |t, _| t.marks.dir_changed("src") && t.marks.file("src/main.rs").is_some())
    });
    tree.read_with(cx, |t, _| assert!(t.marks.file(".env").is_none(), "no mark for a hidden file"));
    tree.update(cx, |t, cx| t.toggle("src", cx));
    wait_until(cx, "its file listed", |cx| {
        tree.read_with(cx, |t, _| t.rows.iter().any(|r| r.path == "src/main.rs"))
    });
    tree.update(cx, |t, cx| t.activate("src/main.rs", cx));
    wait_until(cx, "the preview's text", |cx| {
        tree.read_with(cx, |t, cx| {
            t.preview.as_ref().is_some_and(|p| p.read(cx).editor.read(cx).value().contains("fn main"))
        })
    });
    let preview = tree.read_with(cx, |t, _| t.preview.clone().expect("preview"));
    preview.read_with(cx, |p, _| {
        assert!(!p.can_edit(), "read-only");
        assert!(p.root.to_string_lossy().starts_with("remote:"), "never a folder here");
    });
}

#[gpui::test]
fn the_changes_tab_follows_a_retry_onto_the_new_connection(cx: &mut TestAppContext) {
    let (mut remote, _folder, ws, _local, view, cx) = opened(cx);
    assert!(!view.read_with(cx, |v, _| v.footer_picks()), "a sent thread picks no checkout");
    view.update(cx, |_, cx| cx.emit(ThreadViewEvent::OpenChanges));
    wait_until(cx, "the Changes tab", |cx| {
        ws.read_with(cx, |ws, _| ws.changes_views.iter().any(|c| c.upgrade().is_some()))
    });
    let tab = ws.read_with(cx, |ws, _| ws.changes_views[0].upgrade().expect("tab"));
    remote.stop();
    ws.update_in(cx, |_, window, cx| {
        window.dispatch_action(
            Box::new(super::RetryEnvironment {
                host: NODE_NAME.into(),
            }),
            cx,
        )
    });
    remote.serve();
    let scopes = vec![DeviceScope::OperateThreads, DeviceScope::BrowseFolders];
    let approvals = skyelab_daemon::testing::approvals();
    remote.daemon.as_ref().expect("served").set_scopes(vec![(approvals[0].clone(), scopes)]);
    wait_until(cx, "connected again", |cx| state(&ws, cx) == "Connected");
    let env = view.read_with(cx, |v, _| v.remote_env().cloned().expect("env"));
    wait_until(cx, "the tab on the new connection", |cx| {
        tab.read_with(cx, |c, _| c.shows_remote(&env, remote.thread_id))
    });
    tab.update_in(cx, |c, window, cx| c.run_git(GitAction::Push, window, cx));
    wait_until(cx, "a push through it", |_| ops(&remote).contains(&GitOp::Push));
}

/// A local footer follows its folder's watch; a remote one follows that machine: read again every so often while
/// connected, and at once when the connection comes back, so files changed there between turns show.
#[gpui::test]
fn remote_footer_refresh_follows_changes_there_and_a_reconnect(cx: &mut TestAppContext) {
    let (mut remote, folder, _ws, _local, view, cx) = opened(cx);
    let count = |cx: &mut VisualTestContext| view.read_with(cx, |v, _| v.composer.footer.changes);
    wait_until(cx, "the first count", |cx| count(cx) == Some(1));
    let cwd = std::fs::canonicalize(folder.path()).expect("canon");
    std::fs::write(cwd.join("b.txt"), "b\n").expect("b");
    cx.executor().advance_clock(crate::workspace::thread::remote_link::REMOTE_FOOTER_POLL);
    wait_until(cx, "the count read again", |cx| count(cx) == Some(2));

    remote.stop();
    std::fs::write(cwd.join("c.txt"), "c\n").expect("c");
    remote.serve();
    // A new daemon: the scopes this device has there are set again, as that machine's settings would keep them.
    let scopes = vec![DeviceScope::OperateThreads, DeviceScope::BrowseFolders];
    let approvals = skyelab_daemon::testing::approvals();
    remote.daemon.as_ref().expect("served").set_scopes(vec![(approvals[0].clone(), scopes)]);
    wait_until(cx, "the count after the reconnect", |cx| count(cx) == Some(3));
}

/// `@` on another machine's thread (1.14) lists that machine's files by its Files rule, never this machine's and never
/// a hidden one; picking one mentions it as the agent there will read it.
#[gpui::test]
fn at_on_a_remote_thread_lists_that_machines_files(cx: &mut TestAppContext) {
    let (_remote, _folder, _ws, _local, view, cx) = opened(cx);
    view.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_keystrokes("@");
    wait_until(cx, "the @ menu to load", |cx| {
        view.read_with(cx, |t, _| t.composer.menu.as_ref().is_some_and(|m| m.items.is_some()))
    });
    let labels: Vec<String> = view.read_with(cx, |t, _| {
        let m = t.composer.menu.as_ref().expect("menu");
        m.rows.iter().map(|&i| m.items.as_ref().expect("items")[i].label.clone()).collect()
    });
    assert!(labels.contains(&"src/main.rs".to_owned()), "{labels:?}");
    assert!(!labels.iter().any(|l| l.starts_with('.')), "{labels:?}");
    cx.simulate_keystrokes("m a i n . r s");
    cx.run_until_parked();
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    view.read_with(cx, |t, cx| assert_eq!(t.prompt.read(cx).value().as_ref(), "@src/main.rs "));
    // `$`, `/` and `#` would list this machine's skills, commands and threads: none opens there.
    view.update_in(cx, |t, window, cx| t.set_prompt("", window, cx));
    cx.simulate_keystrokes("/");
    cx.run_until_parked();
    assert!(view.read_with(cx, |t, _| t.composer.menu.is_none()));
}

/// The details card's branch row on another machine's thread (1.14): that machine's branches, and a pick switches
/// there, never this machine's checkout.
#[gpui::test]
fn the_branch_picker_on_a_remote_thread_lists_and_switches_there(cx: &mut TestAppContext) {
    let (_remote_side, folder, _ws, _local, view, cx) = opened(cx);
    let cwd = std::fs::canonicalize(folder.path()).expect("canon");
    let git = |args: &[&str]| {
        let ok = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.test"])
            .args(args)
            .current_dir(&cwd)
            .status()
            .expect("git")
            .success();
        assert!(ok, "git {args:?}");
    };
    git(&["commit", "-q", "--allow-empty", "-m", "init"]);
    git(&["branch", "dev"]);
    cx.executor().advance_clock(crate::workspace::thread::remote_link::REMOTE_FOOTER_POLL);
    let picker = view.read_with(cx, |v, _| v.branch_picker.clone());
    wait_until(cx, "that machine's branches", |cx| {
        picker.read_with(cx, |p, _| p.branches.local.contains(&"dev".to_owned()))
    });
    picker.update(cx, |p, cx| p.pick("dev".into(), cx));
    wait_until(cx, "the switch sent there", |_| {
        ops(&_remote_side).contains(&GitOp::Switch { branch: "dev".into() })
    });
}

/// The details card's scripts on another machine's thread are that machine's project scripts, never this machine's
/// project that happens to share the id; Run runs it there, and nothing is added to this machine's store.
#[gpui::test]
fn a_remote_threads_scripts_are_that_machines_never_a_local_projects_with_its_id(
    cx: &mut TestAppContext,
) {
    let (mut remote, _folder, ws, local, view, cx) = opened(cx);
    // This machine's own project with the same id, and a script in it.
    let local_dir = tempfile::tempdir().expect("dir");
    {
        let s = local.lock().expect("store");
        while s.list_projects().expect("list").iter().all(|p| p.id < remote.project_id) {
            let n = s.list_projects().expect("list").len();
            s.create_project(&format!("p{n}"), &local_dir.path().join(n.to_string())).expect("project");
        }
        s.add_project_script(remote.project_id, "LOCAL", "echo local", false).expect("script");
    }
    let there = remote
        .store
        .lock()
        .expect("store")
        .add_project_script(remote.project_id, "There", "echo there", false)
        .expect("script")
        .id;
    // A fresh snapshot from that machine carries its project's scripts.
    remote.stop();
    remote.serve();
    let scopes = vec![DeviceScope::OperateThreads, DeviceScope::BrowseFolders];
    let approvals = skyelab_daemon::testing::approvals();
    remote.daemon.as_ref().expect("served").set_scopes(vec![(approvals[0].clone(), scopes)]);
    let scripts = view.read_with(cx, |v, _| v.scripts.clone());
    scripts.update(cx, |m, cx| m.set_open(true, cx));
    wait_until(cx, "that machine's scripts", |cx| {
        scripts.read_with(cx, |m, _| m.scripts.iter().any(|s| s.name == "There"))
    });
    scripts.read_with(cx, |m, _| {
        assert!(!m.scripts.iter().any(|s| s.name == "LOCAL"), "a local project's script leaked");
    });
    // Run sends it to that machine as the palette's Run script does: a tab whose shell runs there.
    let run = scripts.read_with(cx, |m, _| m.scripts.iter().find(|s| s.id == there).cloned());
    view.update(cx, |_, cx| cx.emit(ThreadViewEvent::RunScript(Box::new(run.expect("listed")))));
    wait_until(cx, "the script's tab", |cx| {
        ws.read_with(cx, |ws, cx| ws.terminals.iter().any(|p| p.read(cx).panes[0].remote.is_some()))
    });
    let local_scripts = local.lock().expect("store").project_scripts(remote.project_id).expect("read");
    assert_eq!(local_scripts.len(), 1, "nothing written here");
}
