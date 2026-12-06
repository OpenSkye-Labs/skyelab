//! The sidebar's thread rows show the account each thread ran on, once its project's binding is resolved off the UI
//! thread.

use super::panels::RowAccount;
use super::threads_test::{fixture, open_workspace, setup};
use super::*;
use gpui::TestAppContext;

fn row_account(ws: &Entity<Workspace>, cx: &mut gpui::VisualTestContext) -> Option<String> {
    ws.read_with(cx, |ws, cx| {
        let sidebar = ws.sidebar.read(cx);
        let row = sidebar.sections.iter().flat_map(|s| &s.items).next()?;
        match row.account.as_ref() {
            Some(RowAccount::Bound(a)) => Some(a.id.clone()),
            Some(RowAccount::Unbound) => Some("unbound".into()),
            Some(RowAccount::Hidden) | None => None,
        }
    })
}

/// Whether the first row's meta line leaves its account out (it is the folder's bound account, and every listed thread
/// runs on one account).
fn account_quiet(ws: &Entity<Workspace>, cx: &mut gpui::VisualTestContext) -> bool {
    ws.read_with(cx, |ws, cx| {
        let sidebar = ws.sidebar.read(cx);
        let row = sidebar.sections.iter().flat_map(|s| &s.items).next().expect("a row");
        sidebar.marks.get(&row.id).expect("marks").same_account
    })
}

fn add_project_with_thread(
    f: &super::threads_test::Fixture,
    ws: &Entity<Workspace>,
    cx: &mut gpui::VisualTestContext,
) {
    let dir = f.project_dir.clone();
    ws.update(cx, |ws, cx| ws.add_project(dir, cx));
    cx.run_until_parked();
    let project = ws.read_with(cx, |ws, _| ws.projects[0].id);
    f.store
        .lock()
        .expect("lock")
        .create_thread(&skyelab_store::NewThread {
            project_id: project,
            title: "t",
            cwd: &f.project_dir,
            account_id: "acme",
            status: "idle",
        })
        .expect("thread");
    ws.update(cx, |ws, cx| ws.load_threads(cx));
    cx.run_until_parked();
}

#[gpui::test]
fn thread_rows_show_their_projects_bound_account(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    add_project_with_thread(&f, &ws, cx);
    assert_eq!(row_account(&ws, cx).as_deref(), Some("acme"));
    assert!(account_quiet(&ws, cx), "the folder's own account, said by every row: left out");
}

/// Unbinding the folder doesn't move its threads off the account they ran on (their card says the folder is unbound).
#[gpui::test]
fn an_unbound_projects_threads_keep_their_own_account(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(false);
    let (ws, cx) = open_workspace(&f, cx);
    add_project_with_thread(&f, &ws, cx);
    assert_eq!(row_account(&ws, cx).as_deref(), Some("acme"));
    assert!(!account_quiet(&ws, cx), "no folder account to match: shown");
}

/// A list that mixes accounts names each row's, its folder's own included.
#[gpui::test]
fn a_list_of_two_accounts_shows_every_rows_account(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    add_project_with_thread(&f, &ws, cx);
    let project = ws.read_with(cx, |ws, _| ws.projects[0].id);
    f.store
        .lock()
        .expect("lock")
        .create_thread(&skyelab_store::NewThread {
            project_id: project,
            title: "u",
            cwd: &f.project_dir,
            account_id: "other",
            status: "idle",
        })
        .expect("thread");
    ws.update(cx, |ws, cx| ws.load_threads(cx));
    cx.run_until_parked();
    let quiet = ws.read_with(cx, |ws, cx| {
        let sidebar = ws.sidebar.read(cx);
        (sidebar.sections.iter().flat_map(|s| &s.items))
            .map(|row| sidebar.marks.get(&row.id).expect("marks").same_account)
            .collect::<Vec<_>>()
    });
    assert_eq!(quiet, [false, false]);
}

/// A hand-off rebinds the folder to another account; the threads that ran before keep showing the account they ran
/// on (their sessions live there), not the folder's new binding.
#[gpui::test]
fn a_rebound_folders_old_thread_keeps_its_own_account(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let mut config = skyelab_core::AccountsConfig::load(&f.accounts_path).expect("load");
    config
        .add_account(skyelab_core::Account {
            id: "other".into(),
            label: "Other".into(),
            config_dir: f.account_dir.with_file_name(".codex-other"),
            provider: skyelab_core::Provider::Codex,
            gh_config_dir: None,
            ssh_agent: false,
        })
        .expect("add account");
    config.remove_binding(&f.project_dir).expect("unbind");
    config
        .add_binding(skyelab_core::Binding::new(f.project_dir.clone(), "other".into()))
        .expect("rebind");
    config.save(&f.accounts_path).expect("save");
    let (ws, cx) = open_workspace(&f, cx);
    add_project_with_thread(&f, &ws, cx);
    assert_eq!(row_account(&ws, cx).as_deref(), Some("acme"));
    assert!(!account_quiet(&ws, cx), "not the folder's account now: shown");
}

/// A comparison group's row shows its first thread's account: left out as its members leave it out.
#[gpui::test]
fn a_compare_group_row_leaves_out_the_shared_account(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let dir = f.project_dir.clone();
    ws.update(cx, |ws, cx| ws.add_project(dir, cx));
    cx.run_until_parked();
    let project = ws.read_with(cx, |ws, _| ws.projects[0].id);
    let group = {
        let store = f.store.lock().expect("lock");
        let mk = |title| {
            store
                .create_thread(&skyelab_store::NewThread {
                    project_id: project,
                    title,
                    cwd: &f.project_dir,
                    account_id: "acme",
                    status: "idle",
                })
                .expect("thread")
                .id
        };
        let (a, b) = (mk("a"), mk("b"));
        store.set_thread_compare_group(a, a).expect("group");
        store.set_thread_compare_group(b, a).expect("group");
        a
    };
    ws.update(cx, |ws, cx| ws.load_threads(cx));
    cx.run_until_parked();
    let quiet = ws.read_with(cx, |ws, cx| {
        let sidebar = ws.sidebar.read(cx);
        let marks = sidebar.marks.get(&SharedString::from(format!("compare-{group}")));
        marks.expect("group marks").same_account
    });
    assert!(quiet, "the group's row repeats the account every row leaves out");
}
