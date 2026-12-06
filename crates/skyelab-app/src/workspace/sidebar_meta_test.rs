//! #104, round 7: on a row that shows a branch, the project keeps its name (a 13-letter one was cut to 4 letters),
//! the branch keeps the end that tells it apart, and the account chip is what gives way first.

use super::changes_names_fit_test::shown_fitting;
use super::manage_harness::rig;
use super::shown_text;
use gpui::TestAppContext;

#[gpui::test]
fn project_keeps_its_name_beside_a_branch(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    r.other_project_thread(cx); // one shared project leaves the label out (#262)
    let id = r.project;
    r.ws.update(cx, |ws, _| {
        let p = ws.projects.iter_mut().find(|p| p.id == id).expect("project");
        p.name = "xx-sample-app".into();
    });
    let one = r.thread("one", cx);
    let two = r.thread("two", cx);
    {
        let store = r.f.store.lock().expect("lock");
        store
            .set_thread_branch(one, "feature/a-rather-long-branch-name-for-the-row")
            .expect("branch");
        store.set_thread_branch(two, "fix/two").expect("branch");
    }
    r.reload(cx);
    shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    for row in [one, two] {
        let project = shown_fitting(cx, &format!("row-project:thread-{row}"));
        assert_eq!(project, "xx-sample-app", "PROJECT_CUT: row {row}");
        let branch = shown_fitting(cx, &format!("row-branch:thread-{row}"));
        assert!(
            branch.trim_start_matches('…').chars().count() >= 3,
            "BRANCH_STUB: row {row} shows {branch:?}"
        );
    }
}

/// #104, round 7: a hovered row's Snooze and Settle never draw over the title (they drew over its last letters, so
/// the title looked broken rather than shortened). They take the time's place on the line above it.
#[gpui::test]
fn hover_buttons_take_space_from_the_title(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    let title = "Investigate the flaky upload retry in the sync worker";
    let id = r.thread(title, cx);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let key = format!("row-title:thread-{id}");
    let row = cx
        .debug_bounds(Box::leak(format!("row-thread-{id}").into_boxed_str()))
        .expect("the row");
    cx.simulate_mouse_move(row.center(), None, gpui::Modifiers::none());
    cx.run_until_parked();
    let title_box = cx
        .debug_bounds(Box::leak(key.clone().into_boxed_str()))
        .expect("the title");
    let snooze = cx
        .update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .find(|s| s.label().is_some_and(|l| l.starts_with("Snooze:")) && s.visible())
        .expect("Snooze shows on hover");
    assert!(
        !title_box.intersects(&snooze.bounds()),
        "COVERED: title at {title_box:?}, Snooze at {:?}",
        snooze.bounds()
    );
    assert!(
        snooze.bounds().bottom() <= title_box.top() + gpui::px(0.5),
        "Snooze sits on the line above the title"
    );
}
