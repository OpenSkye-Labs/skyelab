//! Acceptance (#80): with several projects listed, New thread's "New thread in" page highlights the project of the
//! thread on screen, so Enter starts the draft there. With no thread on screen it highlights nothing: the first row
//! is another project, on another account.

use super::add_project_rig::{dialog_open, keys, rig, shown};
use super::*;
use gpui::{TestAppContext, VisualTestContext};
use skyelab_core::Binding;

/// Two projects on two accounts (`~/code/api` on HOME, `~/bound` on WORK), the sidebar showing all of them.
fn two_projects(cx: &mut TestAppContext) -> (super::add_project_rig::Rig, &mut VisualTestContext) {
    let (rig, cx) = rig(cx, |home, c| {
        c.add_binding(Binding::new(home.join("code/api"), "home".into()))
            .expect("bind ~/code/api");
    });
    for dir in [rig.home.join("code/api"), rig.home.join("bound")] {
        rig.ws.update(cx, |ws, cx| ws.add_project(dir.clone(), cx));
        rig.wait_project(&dir, cx);
    }
    rig.ws.update(cx, |ws, cx| {
        ws.scope.clear();
        ws.refresh_sidebar(cx);
    });
    (rig, cx)
}

fn new_thread(rig: &super::add_project_rig::Rig, cx: &mut VisualTestContext) {
    let focus = rig.ws.read_with(cx, |ws, _| ws.focus.clone());
    cx.update(|window, cx| {
        window.focus(&focus, cx);
        window.dispatch_action(Box::new(NewThread), cx);
    });
    cx.run_until_parked();
}

fn shown_draft(rig: &super::add_project_rig::Rig, cx: &mut VisualTestContext) -> Option<(gpui::EntityId, i64)> {
    rig.ws.read_with(cx, |ws, cx| {
        ws.current_thread().map(|v| (v.entity_id(), v.read(cx).project_id))
    })
}

#[gpui::test]
fn new_thread_highlights_the_project_on_screen(cx: &mut TestAppContext) {
    let (rig, cx) = two_projects(cx);
    // A draft in the project listed second, so "the first row" would be the other one.
    let (second, name) = rig.ws.read_with(cx, |ws, _| {
        let p = &ws.projects[1];
        (p.id, p.name.clone())
    });
    cx.dispatch_action(NewThreadIn { id: second });
    cx.run_until_parked();
    let (before, _) = shown_draft(&rig, cx).expect("precondition: a draft is on screen");

    new_thread(&rig, cx);
    let s = shown(cx);
    assert_eq!(s.page.as_deref(), Some("New thread in"));
    assert_eq!(s.selected, Some(1), "the on-screen project ({name}) is highlighted: {s:?}");
    assert_eq!(s.rows[1].1, name);

    keys("enter", cx);
    let (after, project) = shown_draft(&rig, cx).expect("Enter made a draft");
    assert_ne!(after, before, "a new draft");
    assert_eq!(project, second, "in the project that was on screen");
}

#[gpui::test]
fn with_no_thread_on_screen_nothing_is_highlighted(cx: &mut TestAppContext) {
    let (rig, cx) = two_projects(cx);
    assert!(shown_draft(&rig, cx).is_none(), "precondition: the Welcome page");

    new_thread(&rig, cx);
    let s = shown(cx);
    assert_eq!(s.page.as_deref(), Some("New thread in"));
    assert_eq!(s.selected, None, "no project is the default: {s:?}");

    keys("enter", cx);
    assert!(shown_draft(&rig, cx).is_none(), "Enter with nothing highlighted starts nothing");
    assert!(dialog_open(cx), "the picker stays open for a pick");

    // ↓ picks the first row on purpose.
    keys("down enter", cx);
    let first = rig.ws.read_with(cx, |ws, _| ws.projects[0].id);
    assert_eq!(shown_draft(&rig, cx).map(|d| d.1), Some(first));
}

/// The palette root's way in: its New thread row names no project it wouldn't start in, and its "New thread in…"
/// page highlights the on-screen project as the button's picker does.
#[gpui::test]
fn the_palette_roots_new_thread_in_page_highlights_the_project_on_screen(cx: &mut TestAppContext) {
    let (rig, cx) = two_projects(cx);
    let (second, name) = rig.ws.read_with(cx, |ws, _| {
        let p = &ws.projects[1];
        (p.id, p.name.clone())
    });
    cx.dispatch_action(NewThreadIn { id: second });
    cx.run_until_parked();
    let focus = rig.ws.read_with(cx, |ws, _| ws.focus.clone());
    cx.update(|window, cx| {
        window.focus(&focus, cx);
        window.dispatch_action(Box::new(crate::palette::OpenCommandPalette), cx);
    });
    cx.run_until_parked();
    let s = shown(cx);
    assert!(
        !s.rows.iter().any(|r| r.1.starts_with("New thread in ") && r.1 != "New thread in…"),
        "New thread asks which project here, so its row names none: {s:?}"
    );
    super::add_project_rig::choose("New thread in…", cx);
    let s = shown(cx);
    assert_eq!(s.page.as_deref(), Some("New thread in…"));
    assert_eq!(s.selected, Some(1), "the on-screen project ({name}) is highlighted: {s:?}");
}
