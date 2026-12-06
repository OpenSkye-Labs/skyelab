use super::thread::ThreadView;
#[cfg(unix)]
use super::thread::{Interrupt, Stop};
#[cfg(unix)]
use super::thread_model::{Item, Record};
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_core::{Account, Binding};
use skyelab_store::Store;
#[cfg(unix)]
use skyelab_store::Thread;
use std::sync::{Arc, Mutex};

pub(super) fn fake_bin() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh")
}

pub(super) fn setup(cx: &mut TestAppContext) {
    // The fake agent and the terminals are real processes whose reader threads wake the UI.
    cx.executor().allow_parking();
    cx.update(|cx| {
        crate::settings::init(cx);
        skyelab_terminal::init(cx);
        init(cx);
    });
}

/// A backend for tests that never start an agent: an in-memory store, and the fake as the binary.
pub(super) fn test_backend() -> Backend {
    Backend {
        store: Arc::new(Mutex::new(Store::open_in_memory().expect("store"))),
        claude_bin: fake_bin(),
    }
}

pub(super) struct Fixture {
    pub(super) _home: tempfile::TempDir,
    pub(super) project_dir: PathBuf,
    pub(super) account_dir: PathBuf,
    pub(super) accounts_path: PathBuf,
    pub(super) store: SharedStore,
}

/// A project folder, optionally bound to "acme", and an in-memory store.
pub(super) fn fixture(bound: bool) -> Fixture {
    let home = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(home.path()).expect("canonicalize");
    let project_dir = root.join("demo");
    std::fs::create_dir_all(&project_dir).expect("project dir");
    let account_dir = root.join(".claude-acme");
    let accounts_path = root.join("accounts.toml");
    let mut config = AccountsConfig::default();
    config
        .add_account(Account {
            id: "acme".into(),
            label: "Acme Team".into(),
            config_dir: account_dir.clone(),
            provider: Default::default(),
            gh_config_dir: None,
            ssh_agent: false,
        })
        .expect("add account");
    if bound {
        config
            .add_binding(Binding::new(project_dir.clone(), "acme".into()))
            .expect("bind");
    }
    config.save(&accounts_path).expect("save");
    Fixture {
        _home: home,
        project_dir,
        account_dir,
        accounts_path,
        store: Arc::new(Mutex::new(Store::open_in_memory().expect("store"))),
    }
}

pub(super) fn open_workspace<'a>(
    f: &Fixture,
    cx: &'a mut TestAppContext,
) -> (Entity<Workspace>, &'a mut VisualTestContext) {
    let config = AccountsConfig::load(&f.accounts_path).expect("load");
    let backend = Backend {
        store: f.store.clone(),
        claude_bin: fake_bin(),
    };
    let folder = f.project_dir.parent().expect("parent").to_path_buf();
    let path = f.accounts_path.clone();
    let (ws, cx) = add_rooted(cx, |window, cx| {
        Workspace::new(folder, Some(path), config, None, backend, window, cx)
    });
    cx.run_until_parked();
    (ws, cx)
}

/// A workspace window built with `ui::window_root`, as the app's windows are (dialogs and toasts need it), with
/// the workspace focused.
pub(super) fn add_rooted(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut Window, &mut Context<Workspace>) -> Workspace,
) -> (Entity<Workspace>, &mut VisualTestContext) {
    let mut ws = None;
    let window = cx.add_window(|window, cx| {
        let view = cx.new(|cx| build(window, cx));
        window.focus(&view.read(cx).focus.clone(), cx);
        ws = Some(view.clone());
        crate::ui::window_root(view.into(), window, cx)
    });
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    (ws.expect("workspace built"), cx)
}

pub(super) use crate::test_wait::wait_until;

/// Waits for the fake's result, failing with the view's own error if the start or a write failed.
#[cfg(unix)]
pub(super) fn wait_done(thread: &Entity<ThreadView>, cx: &mut VisualTestContext) {
    wait_until(cx, "the fake's result", |cx| {
        thread.read_with(cx, |t, _| {
            assert_eq!(t.error, None, "the thread showed an error");
            t.items.iter().any(|i| matches!(i, Item::Done { .. }))
        })
    });
}

/// Adds the fixture's folder through the workspace, selects it and opens a new thread tab.
pub(super) fn project_thread(
    f: &Fixture,
    ws: &Entity<Workspace>,
    cx: &mut VisualTestContext,
) -> Entity<ThreadView> {
    let dir = f.project_dir.clone();
    ws.update(cx, |ws, cx| ws.add_project(dir, cx));
    wait_until(cx, "project stored", |cx| {
        ws.read_with(cx, |ws, _| !ws.projects.is_empty())
    });
    let id = ws.read_with(cx, |ws, _| ws.projects[0].id);
    cx.dispatch_action(SelectProject { id });
    cx.run_until_parked();
    cx.dispatch_action(NewThread);
    cx.run_until_parked();
    ws.read_with(cx, |ws, _| ws.open_threads.last().cloned())
        .expect("new thread tab opened")
}

/// Types a two-line prompt into the thread like a user and sends with cmd-enter (ctrl-enter off macOS).
pub(super) fn type_and_send(thread: &Entity<ThreadView>, cx: &mut VisualTestContext) {
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_keystrokes("h i shift-enter t h e r e");
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-enter"
    } else {
        "ctrl-enter"
    });
    cx.run_until_parked();
}

#[cfg(unix)]
pub(super) fn stored_records(store: &SharedStore, thread_id: i64) -> Vec<Record> {
    let store = store.lock().expect("store lock");
    store
        .events_since(thread_id, 0)
        .expect("events")
        .iter()
        .map(|e| Record::from_row(&e.kind, &e.payload_json).expect("stored record parses"))
        .collect()
}

#[gpui::test]
fn add_project_lists_it_and_selecting_sets_folder_and_account(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    ws.read_with(cx, |ws, _| assert_eq!(ws.account, None, "home is unbound"));
    let _ = project_thread(&f, &ws, cx);
    ws.read_with(cx, |ws, _| {
        assert_eq!(ws.projects.len(), 1);
        assert_eq!(ws.folder, f.project_dir);
        assert_eq!(ws.account.as_deref(), Some("Acme Team"));
    });
    let job = ws.read_with(cx, |ws, cx| ws.terminal_job(cx));
    let (opts, account) = job().expect("options");
    assert_eq!(opts.cwd, f.project_dir, "terminals open in the project");
    assert_eq!(
        account.map(|a| a.label).as_deref(),
        Some("Acme Team"),
        "the tab shows the account the env was built for"
    );
    assert_eq!(
        opts.env.get("CLAUDE_CONFIG_DIR").map(String::as_str),
        f.account_dir.to_str(),
        "terminals run under the project's account"
    );
    let listed = f.store.lock().expect("lock").list_projects().expect("list");
    assert_eq!(listed.len(), 1, "the project is in the store");
    assert_eq!(listed[0].path, f.project_dir);

    // Adding the same folder again selects the existing project instead of failing.
    let dir = f.project_dir.clone();
    ws.update(cx, |ws, cx| ws.add_project(dir, cx));
    cx.run_until_parked();
    ws.read_with(cx, |ws, _| assert_eq!(ws.projects.len(), 1));
}

#[test]
fn terminal_env_is_the_bound_account_or_empty() {
    let f = fixture(true);
    let config = AccountsConfig::load(&f.accounts_path).expect("load");
    let unbound = tempfile::tempdir().expect("tempdir");
    let env = terminal_env(&config, &f.project_dir, unbound.path()).expect("env");
    assert_eq!(
        env.get("CLAUDE_CONFIG_DIR").map(String::as_str),
        f.account_dir.to_str()
    );
    // Unbound: an empty "unbound" home, never the account's or the default one.
    let parent = f.project_dir.parent().expect("parent");
    let env = terminal_env(&config, parent, unbound.path()).expect("env");
    assert_eq!(
        env.get("CLAUDE_CONFIG_DIR").map(String::as_str),
        unbound.path().join("claude").to_str()
    );
}

#[test]
fn store_lives_in_the_platform_data_dir() {
    let expected = dirs::data_dir().map(|d| d.join(skyelab_core::instance::APP_DIR).join("skyelab.db"));
    assert_eq!(crate::store_path(), expected);
}

#[gpui::test]
fn a_folder_with_every_account_off_starts_nothing(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(false);
    let mut config = AccountsConfig::load(&f.accounts_path).expect("load");
    config
        .add_account(Account {
            id: "other".into(),
            label: "Other Co".into(),
            config_dir: f.account_dir.with_file_name(".claude-other"),
            gh_config_dir: None,
            ssh_agent: false,
            provider: Default::default(),
        })
        .expect("add account");
    // Each binding turns the other's default off, so no account may run in the project.
    let mut outer = Binding::new(f.project_dir.parent().expect("parent").into(), "acme".into());
    outer.disabled = vec!["other".into()];
    let mut inner = Binding::new(f.project_dir.clone(), "other".into());
    inner.disabled = vec!["acme".into()];
    config.add_binding(outer).expect("bind outer");
    config.add_binding(inner).expect("bind inner");
    config.save(&f.accounts_path).expect("save");
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    thread.read_with(cx, |t, _| {
        let why = t.error.clone().expect("refused");
        assert!(why.contains("no account may run in"), "{why}");
        assert!(t.session.is_none(), "no session started");
        assert!(t.thread.is_none(), "no thread row");
        assert_eq!(t.launches, 0, "nothing was launched");
    });
    let project = ws.read_with(cx, |ws, _| ws.projects[0].id);
    let rows = f
        .store
        .lock()
        .expect("lock")
        .list_threads(project)
        .expect("list");
    assert!(rows.is_empty(), "nothing stored for a folder no account may run in");
}

#[cfg(unix)] // the fake agent is a shell script
#[gpui::test]
fn bound_project_streams_and_persists(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);

    let (row, items, badge) = thread.read_with(cx, |t, _| {
        (
            t.thread.clone().expect("thread row"),
            t.items.clone(),
            t.badge(),
        )
    });
    assert_eq!(row.account_id, "acme", "the thread row records its account");
    assert_eq!(row.cwd, f.project_dir);
    assert_eq!(badge.as_deref(), Some("Acme Team · acme"));
    assert_eq!(
        items[0],
        Item::Prompt("hi\nthere".into()),
        "enter adds a newline"
    );
    assert!(
        items
            .iter()
            .any(|i| matches!(i, Item::Text(t) if t.contains("four crates")))
    );
    assert!(
        items
            .iter()
            .any(|i| matches!(i, Item::Tool(t) if t.result.is_some()))
    );
    assert!(items.iter().any(|i| matches!(
        i,
        Item::Done {
            duration_ms: 4210,
            ..
        }
    )));

    wait_until(cx, "the fake's env report persisted", |_| {
        stored_records(&f.store, row.id).iter().any(|r| {
            matches!(r, Record::Agent(skyelab_agent::Event::Unknown(v)) if v["type"] == "fake_env")
        })
    });
    let records = stored_records(&f.store, row.id);
    assert_eq!(records[0], Record::Prompt("hi\nthere".into()));
    let env = records
        .iter()
        .find_map(|r| match r {
            Record::Agent(skyelab_agent::Event::Unknown(v)) if v["type"] == "fake_env" => Some(v),
            _ => None,
        })
        .expect("env report");
    assert_eq!(env["config_dir"], f.account_dir.to_str().expect("utf-8"));
    assert_eq!(env["cwd"], f.project_dir.to_str().expect("utf-8"));
    assert!(
        records
            .iter()
            .any(|r| matches!(r, Record::Agent(skyelab_agent::Event::Result { .. }))),
        "every agent event is stored"
    );

    // Tool rows start collapsed and toggle open.
    let tool_id = items
        .iter()
        .find_map(|i| match i {
            Item::Tool(t) => Some(t.id.clone()),
            _ => None,
        })
        .expect("tool row");
    thread.read_with(cx, |t, _| assert!(!t.is_expanded(&tool_id)));
    thread.update(cx, |t, cx| t.toggle_tool(&tool_id, cx));
    thread.read_with(cx, |t, _| assert!(t.is_expanded(&tool_id)));
}

#[cfg(unix)] // the fake agent is a shell script
#[gpui::test]
fn reopen_replays_from_store(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    let (row, live) =
        thread.read_with(cx, |t, _| (t.thread.clone().expect("row"), t.items.clone()));

    // A row this build can't read (say, an older format) is skipped, not fatal to the replay.
    f.store
        .lock()
        .expect("lock")
        .append_event(row.id, "from-the-future", "{}")
        .expect("append");
    let config = AccountsConfig::load(&f.accounts_path).expect("load");
    let backend = Backend {
        store: f.store.clone(),
        claude_bin: fake_bin(),
    };
    let reopened = cx
        .new_window_entity(|window, cx| ThreadView::open(row.clone(), config, backend, window, cx));
    wait_until(cx, "replay", |cx| {
        reopened.read_with(cx, |t, _| t.items.len() >= live.len())
    });
    // A turn's end time is when the view saw it live, and when the store saved it on replay (saves are async).
    let undated = |items: &[Item]| -> Vec<Item> {
        items
            .iter()
            .cloned()
            .map(|mut i| {
                if let Item::Done { at_ms, .. } = &mut i {
                    assert!(at_ms.is_some(), "every turn end is dated");
                    *at_ms = None;
                }
                i
            })
            .collect()
    };
    reopened.read_with(cx, |t, _| {
        assert_eq!(
            undated(&t.items),
            undated(&live),
            "replay rebuilds the same items"
        );
        assert!(t.session.is_none(), "replay starts no agent");
        assert_eq!(t.error.as_deref(), Some("1 stored events couldn't be read"));
        assert_eq!(t.badge().as_deref(), Some("Acme Team · acme"));
    });
}

#[cfg(unix)] // the fake agent is a shell script
#[gpui::test]
fn interrupt_is_sent_and_stop_kills(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    let row = thread.read_with(cx, |t, _| t.thread.clone().expect("row"));

    thread.update_in(cx, |t, window, cx| t.interrupt(&Interrupt, window, cx));
    // The fake echoes stdin, so the interrupt request comes back as an event.
    wait_until(cx, "the echoed interrupt", |_| {
        stored_records(&f.store, row.id).iter().any(|r| {
            matches!(r, Record::Agent(skyelab_agent::Event::Unknown(v))
                if v["type"] == "control_request" && v["request"]["subtype"] == "interrupt")
        })
    });

    let session = thread
        .read_with(cx, |t, _| t.session.clone())
        .expect("session running");
    thread.update_in(cx, |t, window, cx| t.stop(&Stop, window, cx));
    wait_until(cx, "the session to stop", |cx| {
        thread.read_with(cx, |t, _| t.session.is_none())
    });
    let exited = session
        .lock()
        .expect("session lock")
        .try_wait()
        .expect("try_wait");
    assert!(exited.is_some(), "stop killed the agent");
    let status = f
        .store
        .lock()
        .expect("lock")
        .thread(row.id)
        .expect("read")
        .expect("row")
        .status;
    assert_eq!(status, "stopped");
}

#[cfg(unix)] // the fake agent is a shell script
#[path = "threads_resume_test.rs"]
pub(super) mod resume;

#[cfg(unix)] // the fake agent is a shell script
#[path = "limit_resume_test.rs"]
mod limit_resume;

#[cfg(unix)] // the fake agent is a shell script
#[path = "session_gone_test.rs"]
mod session_gone;

#[cfg(unix)] // the fake agent is a shell script
#[path = "threads_resume_contexts_test.rs"]
mod resume_contexts;

#[cfg(unix)] // the fake agent is a shell script
#[path = "restart_session_test.rs"]
mod restart_session;

#[cfg(unix)] // the fake agent is a shell script
#[path = "mcp_not_connected_test.rs"]
mod mcp_not_connected;

#[path = "settings_reopen_test.rs"]
mod settings_reopen;

#[path = "script_form_fit_test.rs"]
mod script_form_fit;

#[cfg(unix)] // the fake agent is a shell script
#[path = "details_mcp_summary_test.rs"]
mod details_mcp_summary;

#[cfg(unix)] // the fake agent is a shell script
#[path = "details_mcp_rows_a11y_test.rs"]
mod details_mcp_rows_a11y;

#[cfg(unix)] // the fake agent is a shell script
#[path = "narrow_center_test.rs"]
mod narrow_center;

#[cfg(unix)] // the fake agent is a shell script
#[path = "chat_lane_test.rs"]
mod chat_lane;

#[cfg(unix)] // the fake agent is a shell script
#[path = "narrow_header_toggles_test.rs"]
mod narrow_header_toggles;

#[cfg(unix)] // the fake agent is a shell script
#[path = "toast_placement_test.rs"]
mod toast_placement;

#[cfg(unix)] // the fake agent is a shell script
#[path = "usage_rows_test.rs"]
mod usage_rows;
#[cfg(unix)] // the fake agent is a shell script
#[path = "details_own_usage_test.rs"]
mod details_own_usage;

#[cfg(unix)] // the fake agent is a shell script
#[path = "narrow_account_chip_test.rs"]
mod narrow_account_chip;

#[path = "a11y_row_names_test.rs"]
mod a11y_row_names;

#[cfg(unix)] // the fake agent is a shell script
#[path = "narrow_stress_fit_test.rs"]
mod narrow_stress_fit;

#[cfg(unix)] // the fake agent is a shell script
#[path = "a11y_surfaces_test.rs"]
mod a11y_surfaces;

#[path = "bindings_picker_fit_test.rs"]
mod bindings_picker_fit;

#[cfg(unix)] // checked on macOS only: its row keys assume `/` paths, which no Windows run has confirmed
#[path = "changes_list_width_test.rs"]
mod changes_list_width;
