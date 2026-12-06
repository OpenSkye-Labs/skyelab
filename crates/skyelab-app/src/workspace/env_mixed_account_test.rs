//! A list mixing in another machine's threads on another account names every local row's account too.

use crate::workspace::env_harness::*;
use crate::workspace::*;
use gpui::TestAppContext;

const LOCAL_ROW: &str = "tidy the docs";
const REMOTE_ROW: &str = "fix the login bug";

#[gpui::test]
fn a_saved_machines_other_account_keeps_local_rows_account(cx: &mut TestAppContext) {
    let remote = remote_side(FakeTailnet::default());
    let (ws, local, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    let pid = {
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
        p.id
    };
    ws.update(cx, |ws, cx| ws.load_projects(None, cx));
    connect(&ws, &remote, cx);
    wait_until(cx, "both rows", |cx| {
        let rows: Vec<String> = raw_sidebar(&ws, cx)
            .into_iter()
            .flat_map(|(_, r)| r)
            .collect();
        rows.contains(&LOCAL_ROW.to_owned()) && rows.contains(&REMOTE_ROW.to_owned())
    });
    // The local folder is bound to "home", the account its thread runs on; the remote thread runs on "work".
    ws.update(cx, |ws, cx| {
        ws.project_accounts.insert(
            pid,
            Some(skyelab_core::Account {
                id: "home".into(),
                label: "home".into(),
                provider: Default::default(),
                config_dir: Default::default(),
                gh_config_dir: None,
                ssh_agent: false,
            }),
        );
        ws.refresh_sidebar(cx);
    });
    let quiet = ws.read_with(cx, |ws, cx| {
        let sidebar = ws.sidebar.read(cx);
        (sidebar.sections.iter().flat_map(|s| &s.items))
            .filter(|i| i.label.as_ref() == LOCAL_ROW)
            .map(|i| sidebar.marks.get(&i.id).expect("marks").same_account)
            .collect::<Vec<_>>()
    });
    assert_eq!(quiet, [false], "MIXED_ACCOUNTS_LOCAL_ROW_HIDDEN: the list mixes home and work");
}
