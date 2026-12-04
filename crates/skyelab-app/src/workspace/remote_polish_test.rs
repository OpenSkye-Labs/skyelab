//! The remote polish pass (R8): a remote thread's footer follows that machine between turns, `@` lists its files, the
//! branch picker and the card's scripts act there, and a long thread opens without a git read per old turn.

use super::super::thread::ThreadViewEvent;
use super::super::thread_model::Record;
use super::changes::{opened, ops};
use super::*;
use skyelab_core::DeviceScope;
use skyelab_protocol::GitOp;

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
            .env_clear()
            .envs(skyelab_core::env::inherited_agent_env(false))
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
    let picker = view.read_with(cx, |v, _| v.branch_picker.clone());
    wait_until(cx, "the picker's target there", |cx| picker.read_with(cx, |p, _| p.remote.is_some()));
    // The footer's branch chip is the picker there (the details card stays this machine's), as T3's branch toolbar.
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let chip = cx
        .update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .find(|s| s.path().last() == Some(&gpui::ElementId::Name("footer-branch-pick".into())))
        .expect("the branch chip is a picker on that machine's thread")
        .bounds();
    cx.simulate_click(chip.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert!(picker.read_with(cx, |p, _| p.open), "the chip opened the picker");
    // Opening reads that machine's list again, so the branch made there since shows.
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

/// Opening a long thread there replays its turns: each old turn's end must not read that machine's git state again
/// (forty turns were forty `branch` calls on open); a turn that ends after opening still does.
#[gpui::test]
fn opening_a_long_remote_thread_reads_its_footer_once_not_per_old_turn(cx: &mut TestAppContext) {
    let (remote, folder, ws, _local, _view, cx) = opened(cx);
    let cwd = std::fs::canonicalize(folder.path()).expect("canon");
    let result = r#"{"Result":{"is_error":false,"duration_ms":5,"total_cost_usd":0.01,"result":"ok","prompts":1,"usage":null,"turn_cost_usd":0.01}}"#;
    let t0 = 1_700_000_000_000_i64;
    let events: Vec<(&str, String, i64)> = (0..40)
        .flat_map(|n| {
            let prompt = Record::Prompt(format!("turn {n}")).to_row().1;
            [("prompt", prompt, t0 + n * 10), ("agent", result.to_owned(), t0 + n * 10 + 5)]
        })
        .collect();
    let row = skyelab_store::NewThread {
        project_id: remote.project_id,
        title: "a long thread",
        cwd: &cwd,
        account_id: "work",
        status: "exited",
    };
    let long = (remote.store.lock().expect("store"))
        .import_thread(&row, "sess-long", t0, &events)
        .expect("import")
        .expect("new");
    let env = _view.read_with(cx, |v, _| v.remote_env().cloned()).expect("machine");
    env.update(cx, |e, cx| e.load_threads(cx));
    wait_until(cx, "its row", |cx| {
        raw_sidebar(&ws, cx).into_iter().flat_map(|(_, r)| r).any(|r| r == "a long thread")
    });
    let before = ops(&remote).iter().filter(|o| **o == GitOp::Branch).count();
    click_row(&ws, "a long thread", cx);
    let view = {
        wait_until(cx, "its page", |cx| ws.read_with(cx, |ws, _| ws.remote_tabs().len() == 2));
        ws.read_with(cx, |ws, _| ws.remote_tabs()[1].clone())
    };
    assert_eq!(view.read_with(cx, |v, _| v.remote_thread_id()), Some(long.id));
    wait_until(cx, "every old turn", |cx| view.read_with(cx, |v, _| v.items.len() >= 80));
    cx.run_until_parked();
    let reads = ops(&remote).iter().filter(|o| **o == GitOp::Branch).count() - before;
    assert!(reads <= 2, "{reads} footer reads on open");
}

/// A remote view's picker has no folder here: before it knows its target there (the footer's first read is on its
/// way) a pick refuses, and never runs git on an empty folder, which git reads as this app's own working directory.
#[gpui::test]
fn a_remote_pick_without_its_target_never_runs_git_here(cx: &mut TestAppContext) {
    let (_remote, _folder, _ws, _local, view, cx) = opened(cx);
    let picker = view.read_with(cx, |v, _| v.branch_picker.clone());
    picker.update(cx, |p, cx| {
        p.remote = None;
        p.pick("no-such-branch-r8".into(), cx);
    });
    wait_until(cx, "the refusal", |cx| picker.read_with(cx, |p, _| p.error.is_some()));
    let error = picker.read_with(cx, |p, _| p.error.clone()).expect("error");
    assert!(error.contains("aren't read yet"), "{error}");
}

/// Two Cursor accounts there list different models: a thread offers only its own account's, never one the other
/// account has (that machine would refuse it on send). The provider's list is what every such account offers.
#[gpui::test]
fn a_remote_thread_offers_only_its_own_accounts_models(cx: &mut TestAppContext) {
    use skyelab_protocol::{AccountInfo, MachineResources, ModelOption, ProviderInfo};
    let model = |id: &str| ModelOption {
        id: id.into(),
        label: id.into(),
        ..Default::default()
    };
    let account = |id: &str, models: &[&str]| AccountInfo {
        id: id.into(),
        label: id.into(),
        provider: "cursor".into(),
        models: models.iter().map(|m| model(m)).collect(),
        ..Default::default()
    };
    let remote = remote_side(FakeTailnet::default());
    remote.resources.set(MachineResources {
        providers: vec![ProviderInfo {
            kind: "cursor".into(),
            label: "Cursor".into(),
            models: vec![model("auto")],
            permission_modes: vec!["default".into()],
            ..Default::default()
        }],
        // The row's thread runs on "work".
        accounts: vec![account("work", &["auto", "mine"]), account("other", &["auto", "theirs"])],
    });
    let (ws, _local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    connect(&ws, &remote, cx);
    wait_until(cx, "the remote row", |cx| {
        raw_sidebar(&ws, cx).into_iter().flat_map(|(_, r)| r).any(|r| r == super::ROW)
    });
    click_row(&ws, super::ROW, cx);
    wait_until(cx, "the thread page", |cx| ws.read_with(cx, |ws, _| ws.remote_tabs().len()) == 1);
    let view = ws.read_with(cx, |ws, _| ws.remote_tabs()[0].clone());
    let ids = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            v.picker_models("").into_iter().flat_map(|(id, _)| id).collect::<Vec<String>>()
        })
    };
    wait_until(cx, "the machine's models", |cx| !ids(cx).is_empty());
    assert_eq!(ids(cx), ["auto", "mine"]);
}
