//! Another device's `add_project` (1.11): bound in this machine's accounts.toml through the local Add project path,
//! listed here without taking the page, and refused without an account, with an unknown one, or to rebind.

use crate::workspace::add_project_rig::rig;
use crate::workspace::threads_test::wait_until;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_protocol::{ErrorCode, Project, RpcError};
use std::path::{Path, PathBuf};

fn add(
    rig: &crate::workspace::add_project_rig::Rig,
    dir: &Path,
    account: Option<&str>,
    cx: &mut VisualTestContext,
) -> Result<Project, RpcError> {
    let (reply, answer) = flume::bounded(1);
    let dir: PathBuf = dir.to_owned();
    rig.ws
        .update(cx, |ws, cx| ws.remote_add_project(dir, account, reply, cx));
    wait_until(cx, "the remote add's answer", |_| !answer.is_empty());
    answer.try_recv().expect("answered")
}

#[gpui::test]
fn it_binds_to_the_asked_account_and_lists_the_project(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, |_, _| {});
    let app = rig.home.join("code/app");
    let api = rig.home.join("code/api");
    rig.ws.update(cx, |ws, cx| ws.add_project(api.clone(), cx));
    rig.wait_project(&api, cx);
    let page_before = rig.ws.read_with(cx, |ws, _| ws.folder.clone());
    assert_eq!(page_before, api);
    let project = add(&rig, &app, Some("home"), cx).expect("added");
    assert_eq!(project.path, app.display().to_string());
    assert_eq!(project.name, "app");
    assert_eq!(
        project.provider.as_deref(),
        Some("claude"),
        "the bound account's provider (1.10)"
    );
    assert_eq!(rig.bound_to(&app).as_deref(), Some("home"));
    rig.wait_project(&app, cx);
    assert_eq!(
        rig.ws.read_with(cx, |ws, _| ws.folder.clone()),
        page_before,
        "another device's add doesn't take this window's page"
    );
}

#[gpui::test]
fn it_refuses_no_account_an_unknown_one_and_a_rebind(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, |_, _| {});
    let api = rig.home.join("code/api");
    for asked in [None, Some("ghost")] {
        let e = add(&rig, &api, asked, cx).expect_err("refused");
        assert_eq!(e.code, ErrorCode::BadRequest);
    }
    assert_eq!(rig.bound_to(&api), None, "nothing bound");
    let inner = rig.home.join("bound/inner");
    let e = add(&rig, &inner, Some("home"), cx).expect_err("no rebinding");
    assert!(
        e.message.contains("already runs on another account"),
        "{e:?}"
    );
    assert_eq!(rig.bound_to(&inner).as_deref(), Some("work"));
    // Its own account, or none, adds it under the parent's binding.
    add(&rig, &inner, None, cx).expect("added on its account");
    assert_eq!(rig.saved().bindings.len(), 1, "no new binding");
    assert!(!rig.projects(cx).contains(&api));
}

#[gpui::test]
fn a_later_load_keeps_a_pending_selection(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, |_, _| {});
    let (api, app) = (rig.home.join("code/api"), rig.home.join("code/app"));
    for dir in [&api, &app] {
        rig.ws.update(cx, |ws, cx| ws.add_project(dir.clone(), cx));
        rig.wait_project(dir, cx);
    }
    let id_of = |dir: &Path, cx: &mut VisualTestContext| {
        rig.ws.read_with(cx, |ws, _| {
            ws.projects
                .iter()
                .find(|p| p.path == dir)
                .map(|p| p.id)
                .expect("listed")
        })
    };
    let api_id = id_of(&api, cx);
    assert_eq!(rig.ws.read_with(cx, |ws, _| ws.folder.clone()), app);
    // A local add's load (selecting api), then another device's add reloads before it lands.
    rig.ws.update(cx, |ws, cx| {
        ws.load_projects(Some(api_id), cx);
        ws.load_projects(None, cx);
    });
    cx.run_until_parked();
    assert_eq!(
        rig.ws.read_with(cx, |ws, _| ws.folder.clone()),
        api,
        "SELECTION DROPPED"
    );
}

#[gpui::test]
fn a_user_pick_after_a_load_beats_its_pending_selection(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, |_, _| {});
    let (api, app) = (rig.home.join("code/api"), rig.home.join("code/app"));
    for dir in [&api, &app] {
        rig.ws.update(cx, |ws, cx| ws.add_project(dir.clone(), cx));
        rig.wait_project(dir, cx);
    }
    let id_of = |dir: &Path, cx: &mut VisualTestContext| {
        rig.ws.read_with(cx, |ws, _| {
            ws.projects
                .iter()
                .find(|p| p.path == dir)
                .map(|p| p.id)
                .expect("listed")
        })
    };
    let (api_id, app_id) = (id_of(&api, cx), id_of(&app, cx));
    // A load that will select api, then the user picks app before it lands.
    rig.ws.update_in(cx, |ws, window, cx| {
        ws.load_projects(Some(api_id), cx);
        ws.select_project(&crate::workspace::SelectProject { id: app_id }, window, cx);
    });
    cx.run_until_parked();
    assert_eq!(
        rig.ws.read_with(cx, |ws, _| ws.folder.clone()),
        app,
        "USER PICK LOST"
    );
}
