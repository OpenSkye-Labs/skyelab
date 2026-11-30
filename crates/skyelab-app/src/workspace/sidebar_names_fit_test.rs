//! #104: at the default sidebar width a row's meta line still tells threads apart. Two branches that share a prefix
//! (`feature/alpha-one`, `feature/alpha-two`) show the part after the last `/` whole, and the project keeps a readable
//! start, while the account chip keeps its room (#69).

use super::changes_names_fit_test::shown_fitting;
use super::manage_harness::rig;
use super::shown_text;
use gpui::TestAppContext;

#[gpui::test]
fn rows_keep_the_end_of_their_branch_and_a_readable_project(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    let project = r.project;
    r.ws.update(cx, |ws, _| {
        let p = ws.projects.iter_mut().find(|p| p.id == project).expect("project");
        p.name = "demo-project".into();
    });
    let one = r.thread("one", cx);
    let two = r.thread("two", cx);
    {
        let store = r.f.store.lock().expect("lock");
        store.set_thread_branch(one, "feature/alpha-one").expect("branch");
        store.set_thread_branch(two, "feature/alpha-two").expect("branch");
    }
    r.reload(cx);
    shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();

    for (id, end) in [(one, "alpha-one"), (two, "alpha-two")] {
        let shown = shown_fitting(cx, &format!("row-branch:thread-{id}"));
        assert_eq!(shown, end, "BRANCH_END_CUT: row {id} shows {shown:?}");
        let project = shown_fitting(cx, &format!("row-project:thread-{id}"));
        let kept = project.trim_end_matches('…');
        assert!(
            project == "demo-project" || kept.chars().count() >= 4,
            "PROJECT_CUT: row {id} shows {project:?}"
        );
    }
}
