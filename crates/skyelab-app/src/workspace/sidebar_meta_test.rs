//! #104, round 7: on a row that shows a branch, the project keeps its name (a 13-letter one was cut to 4 letters),
//! the branch keeps the end that tells it apart, and the account chip is what gives way first.

use super::changes_names_fit_test::shown_fitting;
use super::manage_harness::rig;
use super::shown_text;
use gpui::TestAppContext;

#[gpui::test]
fn project_keeps_its_name_beside_a_branch(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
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
