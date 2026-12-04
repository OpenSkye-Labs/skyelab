//! One app: every saved machine is part of the window. Its projects join the project filter and New thread, its
//! threads mix into the one list (search and scope cover them), it connects at launch, and Settings → Machines turns
//! it off, on, or retries it. The window never switches to one machine, and local and remote stores never mix.

use super::env_harness::*;
use super::env_linked::ToggleLinkedEnvironment;
use super::env_mode::{NewThreadOn, RetryEnvironment};
use super::env_picker::MachineKind;
use super::thread::ThreadView;
use super::thread_model::Item;
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_core::AppSettings;
use skyelab_daemon::testing::NODE_NAME;

const ROW: &str = "fix the login bug";
const LOCAL_ROW: &str = "tidy the docs";

fn texts(view: &Entity<ThreadView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |v, _| {
        v.items
            .iter()
            .map(|i| match i {
                Item::Prompt(t) => format!("> {t}"),
                Item::Text(t) => t.clone(),
                other => format!("{other:?}"),
            })
            .collect()
    })
}

fn rows(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<String> {
    raw_sidebar(ws, cx)
        .into_iter()
        .flat_map(|(_, r)| r)
        .collect()
}

/// The project filter's entries as (name, machine's short name).
fn scope_menu(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<(String, Option<String>)> {
    ws.read_with(cx, |ws, cx| {
        let sidebar = ws.sidebar.read(cx);
        let scope = sidebar.scope.as_ref().expect("a scope menu");
        scope
            .projects
            .iter()
            .map(|p| {
                (
                    p.name.to_string(),
                    p.host.as_ref().map(|(_, short)| short.to_string()),
                )
            })
            .collect()
    })
}

/// A local project "mine" with one thread, and the saved machine connected.
fn local_and_remote(
    cx: &mut TestAppContext,
) -> (RemoteSide, Entity<Workspace>, SharedStore, &mut VisualTestContext) {
    let remote = remote_side(FakeTailnet::default());
    let (ws, local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    {
        let local = local.lock().expect("local store");
        let p = local
            .create_project("mine", Path::new("/local/mine"))
            .expect("local project");
        local
            .create_thread(&skyelab_store::NewThread {
                project_id: p.id,
                title: LOCAL_ROW,
                cwd: Path::new("/local/mine"),
                account_id: "home",
                status: "idle",
            })
            .expect("local thread");
    }
    ws.update(cx, |ws, cx| ws.load_projects(None, cx));
    connect(&ws, &remote, cx);
    wait_until(cx, "both rows", |cx| {
        let rows = rows(&ws, cx);
        rows.contains(&ROW.to_owned()) && rows.contains(&LOCAL_ROW.to_owned())
    });
    (remote, ws, local, cx)
}

#[gpui::test]
fn remote_rows_mix_in_and_open_in_place(cx: &mut TestAppContext) {
    let remote = remote_side(FakeTailnet::default());
    remote.store_texts(remote.thread_id, &["first answer"], false);
    let (ws, local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    connect(&ws, &remote, cx);
    wait_until(cx, "the remote row", |cx| rows(&ws, cx).contains(&ROW.to_owned()));

    click_row(&ws, ROW, cx);
    wait_until(cx, "the thread page", |cx| {
        ws.read_with(cx, |ws, _| ws.remote_tabs().len()) == 1
    });
    let view = ws.read_with(cx, |ws, _| ws.remote_tabs()[0].clone());
    wait_until(cx, "stored events", |cx| texts(&view, cx) == ["first answer"]);
    // Live: three new events, only the last pushed. The client fills the gap; each shows once, in order.
    remote.store_texts(remote.thread_id, &["two", "three", "four"], true);
    wait_until(cx, "the gap to fill", |cx| texts(&view, cx).len() == 4);
    view.read_with(cx, |v, _| {
        let short = NODE_NAME.split('.').next().expect("a label");
        assert_eq!(v.env_badge(), Some(format!("On {short}")));
        assert_eq!(v.remote_account().as_deref(), Some("work"));
    });

    // Never mixed: the local store stayed empty.
    let local = local.lock().expect("local store");
    assert!(local.list_projects().expect("list").is_empty());
}

#[gpui::test]
fn remote_projects_join_the_scope_menu(cx: &mut TestAppContext) {
    let (_remote, ws, _local, cx) = local_and_remote(cx);
    let short = NODE_NAME.split('.').next().expect("a label").to_owned();
    assert_eq!(
        scope_menu(&ws, cx),
        [("mine".to_owned(), None), ("app".to_owned(), Some(short))]
    );
    // The remote row says where it runs.
    let machine = ws.read_with(cx, |ws, cx| {
        let sidebar = ws.sidebar.read(cx);
        let item = sidebar
            .sections
            .iter()
            .flat_map(|s| &s.items)
            .find(|i| i.label == ROW)
            .expect("the remote row");
        sidebar.marks.get(&item.id).and_then(|m| m.machine.clone())
    });
    assert!(machine.is_some(), "the row's meta names its machine");
}

#[gpui::test]
fn scope_and_search_filter_remote_rows(cx: &mut TestAppContext) {
    let (remote, ws, _local, cx) = local_and_remote(cx);
    let project = remote.project_id;
    // Scoped to the remote project: its row only.
    ws.update_in(cx, |_, window, cx| {
        window.dispatch_action(
            Box::new(ToggleRemoteScope {
                host: NODE_NAME.into(),
                id: project,
            }),
            cx,
        )
    });
    let now = rows(&ws, cx);
    assert!(now.contains(&ROW.to_owned()) && !now.contains(&LOCAL_ROW.to_owned()), "{now:?}");
    // Back to all, then scoped to the local project: the remote row goes.
    ws.update_in(cx, |ws, window, cx| ws.show_all_projects(&ShowAllProjects, window, cx));
    let mine = ws.read_with(cx, |ws, _| ws.projects[0].id);
    ws.update_in(cx, |ws, window, cx| {
        ws.toggle_project_scope(&ToggleProjectScope { id: mine }, window, cx)
    });
    let now = rows(&ws, cx);
    assert!(!now.contains(&ROW.to_owned()) && now.contains(&LOCAL_ROW.to_owned()), "{now:?}");
    ws.update_in(cx, |ws, window, cx| ws.show_all_projects(&ShowAllProjects, window, cx));

    // Search covers remote titles too.
    ws.update(cx, |ws, cx| ws.search_threads("login".into(), cx));
    cx.run_until_parked();
    let now = rows(&ws, cx);
    assert!(now.contains(&ROW.to_owned()) && !now.contains(&LOCAL_ROW.to_owned()), "{now:?}");
    ws.update(cx, |ws, cx| ws.search_threads("zzz".into(), cx));
    cx.run_until_parked();
    assert!(!rows(&ws, cx).contains(&ROW.to_owned()), "no match, no remote row");
}

#[gpui::test]
fn new_thread_on_a_remote_project(cx: &mut TestAppContext) {
    let (remote, ws, _local, cx) = local_and_remote(cx);
    let project = remote.project_id;
    // The New thread picker offers the remote project, marked with its machine.
    let entries = ws.read_with(cx, |ws, cx| {
        ws.new_thread_in_entries(cx)
            .into_iter()
            .map(|e| e.label.to_string())
            .collect::<Vec<_>>()
    });
    assert!(
        entries.iter().any(|e| e.starts_with("New thread in: app · On ")),
        "{entries:?}"
    );
    // Narrowed to it, New thread (the button and the shortcut's action) opens a new thread page on that machine.
    ws.update_in(cx, |ws, window, cx| {
        ws.toggle_remote_scope(
            &ToggleRemoteScope {
                host: NODE_NAME.into(),
                id: project,
            },
            window,
            cx,
        );
        ws.new_thread(&NewThread, window, cx)
    });
    let new = ws.read_with(cx, |ws, _| ws.remote_tabs().into_iter().last().expect("a new page"));
    new.read_with(cx, |v, _| assert_eq!(v.remote_thread_id(), None, "not started yet"));
    new.update_in(cx, |v, window, cx| v.send_text("add tests", window, cx));
    wait_until(cx, "start_thread", |_| {
        remote.ran().contains(&Ran::Start(project, "add tests".into()))
    });
    wait_until(cx, "the new thread's prompt", |cx| texts(&new, cx) == ["> add tests"]);
    let new_id = new.read_with(cx, |v, _| v.remote_thread_id().expect("started"));
    remote.store_texts(new_id, &["on it"], true);
    wait_until(cx, "its answer", |cx| texts(&new, cx) == ["> add tests", "on it"]);

    // An unknown project on that machine opens nothing.
    let before = ws.read_with(cx, |ws, _| ws.remote_tabs().len());
    ws.update_in(cx, |ws, window, cx| {
        ws.new_thread_on(
            &NewThreadOn {
                host: NODE_NAME.into(),
                id: 9999,
            },
            window,
            cx,
        )
    });
    assert_eq!(ws.read_with(cx, |ws, _| ws.remote_tabs().len()), before);
}

#[gpui::test]
fn saved_machines_connect_at_launch(cx: &mut TestAppContext) {
    let remote = remote_side(FakeTailnet::default());
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("settings.toml");
    // An older file: the machine was only switched to (a recent), never linked.
    let s = AppSettings {
        recent_environments: vec![NODE_NAME.into()],
        share_on_tailnet: true,
        ..AppSettings::default()
    };
    s.save(&path).expect("save");
    let (ws, _local, cx) = local_workspace(Arc::default(), Some(path.clone()), remote.options(), cx);
    wait_until(cx, "connected at launch", |cx| state(&ws, cx) == "Connected");
    wait_until(cx, "its row", |cx| rows(&ws, cx).contains(&ROW.to_owned()));
    wait_until(cx, "the recent saved as a machine", |_| {
        AppSettings::load(&path).is_ok_and(|s| {
            s.recent_environments.is_empty() && s.is_environment_enabled(NODE_NAME)
        })
    });
    assert!(AppSettings::load(&path).expect("load").share_on_tailnet, "other settings kept");
}

#[gpui::test]
fn off_disconnects_and_on_reconnects(cx: &mut TestAppContext) {
    let remote = remote_side(FakeTailnet::default());
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("settings.toml");
    let (ws, _local, cx) = local_workspace(Arc::default(), Some(path.clone()), remote.options(), cx);
    connect(&ws, &remote, cx);
    click_row(&ws, ROW, cx);
    wait_until(cx, "the page", |cx| ws.read_with(cx, |ws, _| ws.remote_tabs().len()) == 1);
    let toggle = || ToggleLinkedEnvironment {
        host: NODE_NAME.into(),
    };
    ws.update_in(cx, |ws, window, cx| ws.toggle_linked(&toggle(), window, cx));
    cx.run_until_parked();
    ws.read_with(cx, |ws, _| {
        assert!(ws.linked_envs().is_empty(), "connection dropped");
        assert!(ws.remote_tabs().is_empty(), "its pages closed");
    });
    assert!(!rows(&ws, cx).contains(&ROW.to_owned()));
    wait_until(cx, "saved off", |_| {
        AppSettings::load(&path).is_ok_and(|s| {
            s.is_linked_environment(NODE_NAME) && !s.is_environment_enabled(NODE_NAME)
        })
    });
    let off = ws.read_with(cx, |ws, cx| ws.machines_status(cx)).expect("a status item");
    assert_eq!(off.0, "Machines off");

    ws.update_in(cx, |ws, window, cx| ws.toggle_linked(&toggle(), window, cx));
    wait_until(cx, "connected again", |cx| state(&ws, cx) == "Connected");
    wait_until(cx, "saved on", |_| {
        AppSettings::load(&path).is_ok_and(|s| s.is_environment_enabled(NODE_NAME))
    });
}

#[gpui::test]
fn retry_redials(cx: &mut TestAppContext) {
    let mut remote = remote_side(FakeTailnet::default());
    let (ws, _local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    connect(&ws, &remote, cx);
    let retry = |ws: &Entity<Workspace>, cx: &mut VisualTestContext| {
        ws.update_in(cx, |_, window, cx| {
            window.dispatch_action(
                Box::new(RetryEnvironment {
                    host: NODE_NAME.into(),
                }),
                cx,
            )
        })
    };
    let first = remote_env(&ws, cx).expect("a connection");
    retry(&ws, cx);
    assert_eq!(remote_env(&ws, cx), Some(first.clone()), "connected: nothing to retry");

    remote.stop();
    wait_until(cx, "reconnecting", |cx| state(&ws, cx).starts_with("Reconnecting"));
    retry(&ws, cx);
    let second = remote_env(&ws, cx).expect("a connection");
    assert_ne!(first, second, "a fresh connection");
    remote.serve();
    wait_until(cx, "connected again", |cx| state(&ws, cx) == "Connected");
}

#[gpui::test]
fn machines_page_switch_and_retry(cx: &mut TestAppContext) {
    let remote = remote_side(FakeTailnet::default());
    let (ws, _local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    connect(&ws, &remote, cx);
    let picker = ws.read_with(cx, |ws, _| ws.env_picker().expect("picker"));
    let machine = |cx: &mut VisualTestContext| {
        picker.read_with(cx, |p, cx| {
            p.machines(cx)
                .into_iter()
                .find(|m| m.host.as_deref() == Some(NODE_NAME))
                .map(|m| (m.kind, m.on, m.status.1.to_string()))
        })
    };
    assert_eq!(
        machine(cx),
        Some((MachineKind::Saved, true, "Connected".to_owned()))
    );
    switch(&ws, None, cx);
    cx.run_until_parked();
    assert_eq!(machine(cx), Some((MachineKind::Saved, false, "Off".to_owned())));
}

#[gpui::test]
fn menu_never_switches(cx: &mut TestAppContext) {
    let remote = remote_side(FakeTailnet::default());
    let (ws, _local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    connect(&ws, &remote, cx);
    // This machine's own rows stay: the window is still this machine, with the other one beside it.
    ws.update_in(cx, |_, window, cx| {
        window.dispatch_action(Box::new(super::env_picker::ToggleEnvironments), cx)
    });
    cx.run_until_parked();
    let picker = ws.read_with(cx, |ws, _| ws.env_picker().expect("picker"));
    let kinds = picker.read_with(cx, |p, cx| {
        p.machines(cx).into_iter().map(|m| m.kind).collect::<Vec<_>>()
    });
    assert_eq!(kinds, [MachineKind::This, MachineKind::Saved]);
    ws.read_with(cx, |ws, _| assert!(ws.remote_tabs().is_empty(), "nothing opened"));
}

#[gpui::test]
fn status_bar_machines_item(cx: &mut TestAppContext) {
    let remote = remote_side(FakeTailnet::default());
    let (ws, _local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    assert_eq!(ws.read_with(cx, |ws, cx| ws.machines_status(cx)), None, "none saved");
    connect(&ws, &remote, cx);
    let (text, detail, _) = ws.read_with(cx, |ws, cx| ws.machines_status(cx)).expect("an item");
    assert_eq!(text, "1 machine");
    assert_eq!(detail, format!("{NODE_NAME}: Connected"));
}

#[gpui::test]
fn turning_off_a_scoped_machine_drops_its_scope(cx: &mut TestAppContext) {
    let (remote, ws, _local, cx) = local_and_remote(cx);
    ws.update_in(cx, |ws, window, cx| {
        ws.toggle_remote_scope(
            &ToggleRemoteScope {
                host: NODE_NAME.into(),
                id: remote.project_id,
            },
            window,
            cx,
        );
        let off = ToggleLinkedEnvironment {
            host: NODE_NAME.into(),
        };
        ws.toggle_linked(&off, window, cx);
    });
    cx.run_until_parked();
    let scoped = ws.read_with(cx, |ws, _| ws.scoped());
    let now = rows(&ws, cx);
    assert!(!scoped && now.contains(&LOCAL_ROW.to_owned()), "scoped={scoped} rows={now:?}");
}

#[gpui::test]
fn a_machine_that_cant_start_still_counts_as_on(cx: &mut TestAppContext) {
    let remote = remote_side(FakeTailnet::default());
    let (ws, _local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    // Saved and on, but its connection never started (as when `dial` fails).
    ws.update(cx, |ws, cx| {
        ws.env.linked_hosts = vec![NODE_NAME.into()];
        cx.notify();
    });
    let (text, detail, _) = ws.read_with(cx, |ws, cx| ws.machines_status(cx)).expect("an item");
    assert_eq!(text, "0 of 1 machines");
    assert_eq!(detail, format!("{NODE_NAME}: not connected"));
}

#[gpui::test]
fn a_new_thread_on_a_saved_machine_reads_like_a_local_one(cx: &mut TestAppContext) {
    let (remote, ws, _local, cx) = local_and_remote(cx);
    let project = remote.project_id;
    ws.update_in(cx, |ws, window, cx| {
        ws.toggle_remote_scope(
            &ToggleRemoteScope {
                host: NODE_NAME.into(),
                id: project,
            },
            window,
            cx,
        )
    });
    // The palette's New thread names the project, as it does for this machine's.
    let title = ws.update_in(cx, |ws, window, cx| {
        let focus = ws.focus.clone();
        ws.palette_entries(&focus, window, cx)
            .into_iter()
            .find(|e| e.kind == crate::palette::Kind::Action("skyelab::NewThread"))
            .and_then(|e| e.title.map(|t| t.to_string()))
    });
    assert_eq!(title.as_deref(), Some("New thread in app"));
    ws.update_in(cx, |ws, window, cx| ws.new_thread(&NewThread, window, cx));
    // The kit reads a placeholder back on unix test builds only.
    #[cfg(unix)]
    {
        let page = ws.read_with(cx, |ws, _| ws.remote_tabs().into_iter().last().expect("a page"));
        page.read_with(cx, |v, cx| {
            assert_eq!(
                v.prompt.read(cx).placeholder_text(),
                super::thread::remote_link::REMOTE_PLACEHOLDER,
                "no @ / $ # menus on another machine's thread"
            );
        });
    }
}

#[gpui::test]
fn settings_delegation_follows_an_added_machine(cx: &mut TestAppContext) {
    let remote = remote_side(FakeTailnet::default());
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("settings.toml");
    let (ws, _local, cx) = local_workspace(Arc::default(), Some(path), remote.options(), cx);
    cx.dispatch_action(OpenSettingsSection {
        section: crate::settings::Section::Machines,
    });
    cx.run_until_parked();
    switch(&ws, Some(NODE_NAME), cx);
    cx.run_until_parked();
    let page = ws.read_with(cx, |ws, cx| {
        ws.settings.as_ref().and_then(|s| s.read(cx).machines.clone()).expect("the page")
    });
    let rows = page.read_with(cx, |p, _| p.delegation.clone());
    assert_eq!(rows, [(NODE_NAME.to_owned(), false)]);
}
