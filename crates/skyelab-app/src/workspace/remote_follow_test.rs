//! QA's remote gaps on a second thread: what the right dock and the window show follows the shown remote thread, as it
//! follows the shown local one.

use super::super::changes::ChangesView;
use super::super::thread::ThreadViewEvent;
use super::changes::opened;
use super::*;

/// A second thread there in the same folder: the Changes tab opened on the first follows the shown one.
#[gpui::test]
fn the_changes_tab_follows_the_shown_remote_thread(cx: &mut TestAppContext) {
    let (remote, folder, ws, _local, first, cx) = opened(cx);
    first.update(cx, |_, cx| cx.emit(ThreadViewEvent::OpenChanges));
    let tab: Entity<ChangesView> = {
        wait_until(cx, "the Changes tab", |cx| {
            ws.read_with(cx, |ws, _| ws.changes_views.iter().any(|c| c.upgrade().is_some()))
        });
        ws.read_with(cx, |ws, _| ws.changes_views[0].upgrade().expect("tab"))
    };
    let cwd = std::fs::canonicalize(folder.path()).expect("canon");
    let second = {
        let s = remote.store.lock().expect("store");
        let row = skyelab_store::NewThread {
            project_id: remote.project_id,
            title: "the second thread",
            cwd: &cwd,
            account_id: "work",
            status: "idle",
        };
        s.create_thread(&row).expect("thread").id
    };
    let env = first.read_with(cx, |v, _| v.remote_env().cloned()).expect("machine");
    env.update(cx, |e, cx| e.load_threads(cx));
    wait_until(cx, "its row", |cx| {
        raw_sidebar(&ws, cx).into_iter().flat_map(|(_, r)| r).any(|r| r == "the second thread")
    });
    click_row(&ws, "the second thread", cx);
    wait_until(cx, "the tab follows it", |cx| {
        tab.read_with(cx, |c, _| c.remote.as_ref().is_some_and(|r| r.thread_id == second))
    });
    let shown = ws.read_with(cx, |ws, _| ws.remote_page_thread()).expect("shown");
    assert_eq!(shown.read_with(cx, |v, _| v.remote_thread_id()), Some(second));
    tab.read_with(cx, |c, _| {
        assert_eq!(c.thread.as_ref().map(|t| t.entity_id()), Some(shown.entity_id()), "it publishes for the shown one");
    });
}

/// That machine answered Add project: the project lists here at once and a new thread opens in it, as a local add
/// selects its project, before the shell stream brings the row.
#[gpui::test]
fn a_remote_add_lists_and_selects_the_project_at_once(cx: &mut TestAppContext) {
    let (_remote, _folder, ws, _local, view, cx) = opened(cx);
    let env = view.read_with(cx, |v, _| v.remote_env().cloned()).expect("machine");
    let added = skyelab_protocol::Project {
        account_id: None,
        id: 4242,
        name: "added".into(),
        path: "/srv/added".into(),
        created_at: 0,
        provider: Some("claude".into()),
        scripts: Vec::new(),
    };
    ws.update_in(cx, |ws, window, cx| ws.remote_project_added(&env, added, window, cx));
    env.read_with(cx, |e, _| {
        assert!(e.projects.iter().any(|p| p.id == 4242), "listed without waiting");
        assert_eq!(e.project, Some(4242), "where New thread starts");
    });
    let shown = ws.read_with(cx, |ws, _| ws.remote_page_thread()).expect("a page there");
    shown.read_with(cx, |v, _| {
        assert_eq!(v.project_id, 4242, "a new thread in the added project");
        assert_eq!(v.remote_thread_id(), None);
    });
}

/// The status bar names the shown remote thread's folder there and its machine, not this machine's project.
#[gpui::test]
fn the_status_bar_shows_the_remote_threads_folder_and_machine(cx: &mut TestAppContext) {
    let (_remote, folder, _ws, _local, _view, cx) = opened(cx);
    crate::ui::shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let shown = crate::ui::shown_text::shown("status-path-text");
    let name = std::fs::canonicalize(folder.path()).expect("canon");
    let name = name.file_name().expect("name").to_string_lossy().into_owned();
    assert!(
        shown.iter().any(|(t, _)| *t == format!("{name} · desktop")),
        "{shown:?}"
    );
}

/// Its row and project dropped from that machine's list: the bar names the machine only, never a local folder.
#[gpui::test]
fn the_status_bar_never_falls_back_to_a_local_folder_for_a_remote_page(cx: &mut TestAppContext) {
    let (_remote, _folder, _ws, _local, view, cx) = opened(cx);
    let env = view.read_with(cx, |v, _| v.remote_env().cloned()).expect("machine");
    env.update(cx, |e, cx| {
        e.threads.clear();
        e.projects.clear();
        cx.notify();
    });
    crate::ui::shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let shown = crate::ui::shown_text::shown("status-path-text");
    assert!(!shown.is_empty(), "the bar draws its path label");
    assert!(shown.iter().all(|(t, _)| *t == "desktop"), "{shown:?}");
}

/// A new thread there names the account its folder is bound to there (the project row's, 1.14), not "The folder's
/// account on …".
#[gpui::test]
fn a_remote_draft_names_its_folders_account(cx: &mut TestAppContext) {
    let (remote, _folder, ws, _local, view, cx) = opened(cx);
    let env = view.read_with(cx, |v, _| v.remote_env().cloned()).expect("machine");
    let host = env.read_with(cx, |e, _| e.host.clone());
    let id = remote.project_id;
    ws.update_in(cx, |ws, window, cx| {
        ws.new_thread_on(&crate::workspace::env_mode::NewThreadOn { host, id }, window, cx)
    });
    let draft = ws.read_with(cx, |ws, _| ws.remote_page_thread()).expect("the draft");
    assert_eq!(draft.read_with(cx, |v, _| v.remote_thread_id()), None);
    env.update(cx, |e, cx| {
        let p = e.projects.iter_mut().find(|p| p.id == id).expect("project");
        p.account_id = Some("work".into());
        cx.notify();
    });
    wait_until(cx, "its account", |cx| {
        draft.read_with(cx, |v, _| v.remote.as_ref().and_then(|r| r.account.clone())) == Some("work".into())
    });
}

/// "Open a surface" offers Pull request on another machine's thread with a PR there (its row's link), as locally.
#[gpui::test]
fn a_remote_thread_with_a_pr_offers_its_pull_request(cx: &mut TestAppContext) {
    let (remote, _folder, ws, _local, view, cx) = opened(cx);
    let env = view.read_with(cx, |v, _| v.remote_env().cloned()).expect("machine");
    ws.update(cx, |ws, cx| ws.refresh_details(cx));
    assert!(!ws.read_with(cx, |ws, cx| ws.surfaces.read(cx).offers_pr()), "no PR yet");
    env.update(cx, |e, cx| {
        let t = e.threads.iter_mut().find(|t| t.id == remote.thread_id).expect("row");
        t.row.pr_url = Some("https://github.com/o/r/pull/7".into());
        cx.notify();
    });
    cx.run_until_parked();
    ws.update(cx, |ws, cx| ws.refresh_details(cx));
    assert!(ws.read_with(cx, |ws, cx| ws.surfaces.read(cx).offers_pr()));
    assert_eq!(
        view.read_with(cx, |v, cx| v.shown_pr_url(cx)).as_deref(),
        Some("https://github.com/o/r/pull/7")
    );
}

/// A new thread there in a new worktree picks its base from that machine's branches ("From <branch>"), and the send
/// carries it.
#[gpui::test]
fn a_remote_worktree_draft_picks_its_base_there(cx: &mut TestAppContext) {
    let (remote, folder, ws, _local, view, cx) = opened(cx);
    let cwd = std::fs::canonicalize(folder.path()).expect("canon");
    for args in [&["commit", "-q", "--allow-empty", "-m", "init"][..], &["branch", "dev"]] {
        let ok = std::process::Command::new("git")
            .env_clear()
            .envs(skyelab_core::env::inherited_agent_env(false))
            .args(["-c", "user.name=t", "-c", "user.email=t@example.test"])
            .args(args)
            .current_dir(&cwd)
            .status()
            .expect("git")
            .success();
        assert!(ok, "git {args:?}");
    }
    let env = view.read_with(cx, |v, _| v.remote_env().cloned()).expect("machine");
    let host = env.read_with(cx, |e, _| e.host.clone());
    let id = remote.project_id;
    ws.update_in(cx, |ws, window, cx| {
        ws.new_thread_on(&crate::workspace::env_mode::NewThreadOn { host, id }, window, cx)
    });
    let draft = ws.read_with(cx, |ws, _| ws.remote_page_thread()).expect("the draft");
    draft.update(cx, |v, cx| {
        v.wt.use_worktree = true;
        cx.notify();
    });
    let target = draft.read_with(cx, |v, cx| v.remote_picker_target(cx)).expect("a target there");
    let picker = draft.read_with(cx, |v, _| v.branch_picker.clone());
    picker.update(cx, |p, cx| {
        p.remote = Some(target);
        p.set_open(true, cx);
    });
    wait_until(cx, "that machine's branches", |cx| {
        picker.read_with(cx, |p, _| p.branches.local.contains(&"dev".to_owned()))
    });
    picker.update(cx, |p, cx| p.pick("dev".into(), cx));
    assert_eq!(picker.read_with(cx, |p, _| p.base.clone()).as_deref(), Some("dev"), "picked, nothing switched");
    draft.update_in(cx, |v, window, cx| v.send_text("go", window, cx));
    wait_until(cx, "the start", |_| !remote.agents.options.lock().expect("options").is_empty());
    let sent = remote.agents.options.lock().expect("options").clone();
    let last = sent.last().expect("sent");
    assert!(last.worktree);
    assert_eq!(last.worktree_base.as_deref(), Some("dev"));
}

/// A relaunch reopens the remote thread the window showed, once its machine is back and lists it; the page saves as
/// that machine's thread, not Welcome.
#[gpui::test]
fn a_relaunch_reopens_the_remote_thread_once_its_machine_is_back(cx: &mut TestAppContext) {
    let remote = remote_side(FakeTailnet::default());
    let (ws, _local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    let key = format!("remote:{}#{}", skyelab_daemon::testing::NODE_NAME, remote.thread_id);
    // As at launch: windows reopened from the saved list restore their page before the machines are set up.
    ws.update_in(cx, |ws, window, cx| {
        ws.restore_page(&key, window, cx);
        let tailnet = Arc::new(FakeTailnet::default());
        ws.set_environments(tailnet, None, remote.options(), window, cx)
    });
    assert!(ws.read_with(cx, |ws, _| ws.remote_page_thread().is_none()), "not before its machine is back");
    connect(&ws, &remote, cx);
    wait_until(cx, "the thread reopened", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.remote_page_thread().and_then(|v| v.read(cx).remote_thread_id()) == Some(remote.thread_id)
        })
    });
    let saved = ws.read_with(cx, |ws, cx| ws.page.key(cx));
    assert_eq!(saved, key);
}

/// A Commit & push started on thread A finishes against A, even once the tab follows thread B in the same folder:
/// the push names A, and B's ticks stay.
#[gpui::test]
fn a_publish_in_flight_finishes_against_the_thread_that_started_it(cx: &mut TestAppContext) {
    use super::super::thread::GitAction;
    let (remote, _folder, ws, _local, view, cx) = opened(cx);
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
    if !tab.read_with(cx, |c, _| c.selected.contains(std::path::Path::new("a.txt"))) {
        tab.update(cx, |c, cx| c.toggle_tick("a.txt".into(), cx));
    }
    let message = tab.read_with(cx, |c, _| c.commit_message.clone());
    message.update_in(cx, |s, window, cx| s.set_value("edit a", window, cx));
    // Started on A; before its answer lands, the tab follows B and B's file is ticked.
    tab.update_in(cx, |c, window, cx| {
        c.run_git(GitAction::CommitPush, window, cx);
        c.retarget_remote(remote.thread_id + 1000);
        c.selected.insert("b.txt".into());
    });
    wait_until(cx, "the push's note", |cx| {
        tab.read_with(cx, |c, _| {
            c.publish_note.as_deref() == Some("ran \"push\"") || c.publish_error.is_some()
        })
    });
    let calls: Vec<_> = remote.agents.git.lock().expect("git").clone();
    assert!(calls.iter().any(|(_, op)| *op == skyelab_protocol::GitOp::Push), "{calls:?}");
    assert!(calls.iter().all(|(t, _)| *t == Some(remote.thread_id)), "every call named A: {calls:?}");
    tab.read_with(cx, |c, _| {
        assert!(c.selected.contains(std::path::Path::new("b.txt")), "B's ticks stay");
    });
}

/// A saved remote page whose machine is still offline: a layout save keeps it (not "welcome"), so the next launch
/// still reopens it; forgetting that machine drops it.
#[gpui::test]
fn a_pending_remote_restore_survives_a_layout_save_until_its_machine_is_forgotten(
    cx: &mut TestAppContext,
) {
    let remote = remote_side(FakeTailnet::default());
    let (ws, _local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    let host = skyelab_daemon::testing::NODE_NAME;
    let key = format!("remote:{host}#{}", remote.thread_id);
    let dir = tempfile::tempdir().expect("tempdir");
    let saved = |ws: &Entity<Workspace>, cx: &mut VisualTestContext| {
        ws.update_in(cx, |ws, window, cx| ws.schedule_layout_save(window, cx));
        ws.read_with(cx, |_, cx| super::super::windows::open_layouts(cx))
            .into_iter()
            .map(|l| l.view)
            .collect::<Vec<_>>()
    };
    ws.update_in(cx, |ws, window, cx| {
        ws.layout.path = Some(dir.path().join("layout.toml"));
        ws.restore_page(&key, window, cx);
        let tailnet = Arc::new(FakeTailnet::default());
        ws.set_environments(tailnet, None, remote.options(), window, cx)
    });
    assert_eq!(saved(&ws, cx), [key.clone()], "kept while its machine is offline");
    cx.dispatch_action(crate::workspace::env_picker::ForgetEnvironment { host: host.into() });
    cx.run_until_parked();
    assert_eq!(saved(&ws, cx), ["welcome"], "dropped with its machine");
}
