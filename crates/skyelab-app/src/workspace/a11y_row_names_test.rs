//! Acceptance (#157): repeated controls name their row, and a sidebar thread row offers its menu to an
//! accessibility client (AXShowMenu, as Files rows do since #125).

use super::*;
use crate::ui::test_support::snapshots;
use gpui::accesskit::Role;
use std::collections::BTreeMap;

/// Every (role, name) that more than one control in the window shares.
fn shared_names(cx: &mut VisualTestContext) -> Vec<String> {
    let mut seen: BTreeMap<(String, String), usize> = BTreeMap::new();
    for s in cx.update(|window, _| snapshots(window)) {
        if let (Some(role), Some(label)) = (s.role(), s.label())
            && role != Role::Label
            && !s.hidden()
        {
            *seen.entry((format!("{role:?}"), label.to_owned())).or_default() += 1;
        }
    }
    seen.into_iter()
        .filter(|(_, n)| *n > 1)
        .map(|((role, label), n)| format!("{n}× {role} {label:?}"))
        .collect()
}

fn labels(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| snapshots(window))
        .iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect()
}

#[gpui::test]
fn script_rows_name_their_script_and_thread_rows_offer_a_menu(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    let project = ws.read_with(cx, |ws, _| ws.projects[0].id);
    {
        let store = f.store.lock().expect("store");
        store.add_project_script(project, "test", "make test", false).expect("script");
        store.add_project_script(project, "lint", "make lint", false).expect("script");
        store
            .create_thread(&skyelab_store::NewThread {
                project_id: project,
                title: "Fix the login form",
                cwd: &f.project_dir,
                account_id: "acme",
                status: "idle",
            })
            .expect("thread");
    }
    ws.update(cx, |ws, cx| ws.load_threads(cx));
    cx.run_until_parked();

    let row = cx
        .update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label().is_some_and(|l| l.starts_with("Fix the login form")))
        .expect("the thread's sidebar row is drawn");
    let id = row.accessibility_id().unwrap_or_default().to_owned();
    assert!(
        id.starts_with(crate::ui::MENU_ID_PREFIX),
        "the thread row's id {id:?} doesn't start with {:?}, so it lists no AXShowMenu",
        crate::ui::MENU_ID_PREFIX
    );

    cx.simulate_resize(gpui::size(gpui::px(1200.), gpui::px(800.)));
    cx.dispatch_action(crate::workspace::layout::ToggleThreadDetails);
    cx.run_until_parked();
    // Opening the menu reloads the project's scripts.
    thread.update(cx, |t, cx| t.scripts.update(cx, |m, cx| m.set_open(true, cx)));
    cx.run_until_parked();
    let names = labels(cx);
    for want in ["Remove script: test", "Remove script: lint"] {
        assert!(names.iter().any(|l| l == want), "no control named {want:?} in {names:?}");
    }
    let shared = shared_names(cx);
    assert!(shared.is_empty(), "controls sharing a name:\n{}", shared.join("\n"));
}

#[gpui::test]
fn machine_rows_name_their_machine(cx: &mut TestAppContext) {
    use super::super::env_harness::*;
    use skyelab_core::AppSettings;
    let remote = remote_side(FakeTailnet::default());
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("settings.toml");
    AppSettings {
        recent_environments: vec!["laptop.example.ts.net".into(), "desk.example.ts.net".into()],
        ..AppSettings::default()
    }
    .save(&path)
    .expect("save");
    let (_ws, _local, cx) = local_workspace(Arc::default(), Some(path), remote.options(), cx);
    cx.dispatch_action(OpenSettingsSection {
        section: crate::settings::Section::Machines,
    });
    cx.run_until_parked();
    let names = labels(cx);
    for want in ["Connect: laptop.example.ts.net", "Connect: desk.example.ts.net"] {
        assert!(names.iter().any(|l| l == want), "no control named {want:?} in {names:?}");
    }
    let shared = shared_names(cx);
    assert!(shared.is_empty(), "controls sharing a name:\n{}", shared.join("\n"));
}
