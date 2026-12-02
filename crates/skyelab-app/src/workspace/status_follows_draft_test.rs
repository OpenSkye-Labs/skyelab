//! Acceptance (#29): the window names the account the visible draft runs on (its composer's chip, the only one since
//! the bottom bars redesign), and the status bar its folder, even after another project is added or the sidebar is
//! narrowed to one; with no thread shown the status bar follows the selected project's folder (no composer, so no
//! account: only a composer can start an agent).

use super::add_project_rig::rig;
use super::threads_test::wait_until;
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use crate::ui::test_support::snapshots;
use skyelab_core::Binding;

/// The accessible name of the element `id` (`provider-badge`, `status-path`), as drawn this frame.
fn drawn(id: &str, cx: &mut VisualTestContext) -> String {
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.path().last().is_some_and(|e| format!("{e:?}").contains(id)))
        .and_then(|s| s.label().map(str::to_owned))
        .unwrap_or_else(|| panic!("the status bar's {id} is drawn"))
}

fn shown_account(cx: &mut VisualTestContext) -> String {
    drawn("provider-badge", cx)
}

/// `~` is the real home, not the rig's.
fn folder_item_name(dir: &std::path::Path) -> String {
    format!("Folder: {}", crate::ui::short_path(dir, dirs::home_dir().as_deref()))
}

fn project_id(ws: &Entity<Workspace>, dir: &std::path::Path, cx: &mut VisualTestContext) -> i64 {
    ws.read_with(cx, |ws, _| ws.projects.iter().find(|p| p.path == dir).map(|p| p.id))
        .expect("project listed")
}

#[gpui::test]
fn the_status_bar_follows_the_open_draft_not_the_added_project(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, |home, c| {
        c.add_binding(Binding::new(home.join("code/api"), "home".into()))
            .expect("bind ~/code/api");
    });
    let api = rig.home.join("code/api");
    let bound = rig.home.join("bound");
    rig.ws.update(cx, |ws, cx| ws.add_project(api.clone(), cx));
    rig.wait_project(&api, cx);
    let a = project_id(&rig.ws, &api, cx);
    cx.dispatch_action(NewThreadIn { id: a });
    cx.run_until_parked();
    assert_eq!(shown_account(cx), "Account: HOME", "precondition: A's draft");
    assert_eq!(drawn("status-path", cx), folder_item_name(&api));

    // Add project B (bound to WORK) while A's draft stays on screen.
    rig.ws.update(cx, |ws, cx| ws.add_project(bound.clone(), cx));
    rig.wait_project(&bound, cx);
    wait_until(cx, "B is selected", |cx| {
        rig.ws
            .read_with(cx, |ws, _| ws.project.as_ref().is_some_and(|p| p.path == bound))
    });
    assert_eq!(
        shown_account(cx),
        "Account: HOME",
        "the window must name the draft's account, not the added project's"
    );
    assert_eq!(drawn("status-path", cx), folder_item_name(&api), "and the draft's folder");

    // Narrowing the sidebar to B selects it too; A's draft is still the visible page.
    let b = project_id(&rig.ws, &bound, cx);
    cx.dispatch_action(ToggleProjectScope { id: b });
    cx.run_until_parked();
    assert_eq!(shown_account(cx), "Account: HOME");
    assert_eq!(drawn("status-path", cx), folder_item_name(&api));
}

#[gpui::test]
fn with_no_thread_shown_the_status_bar_follows_the_selected_project(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx, |_, _| {});
    let bound = rig.home.join("bound");
    rig.ws.update(cx, |ws, cx| ws.add_project(bound.clone(), cx));
    rig.wait_project(&bound, cx);
    assert_eq!(drawn("status-path", cx), folder_item_name(&bound));
}
