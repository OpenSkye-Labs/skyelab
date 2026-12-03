//! #104: at the default sidebar width a row's meta line still tells threads apart. Two branches that share a prefix
//! (`feature/alpha-one`, `feature/alpha-two`) show the end of the part after the last `/`, and the project keeps a
//! readable start: the account chip gives way first, then the branch, then the project (round 7).

use super::changes_names_fit_test::shown_fitting;
use super::manage_harness::rig;
use super::shown_text;
use gpui::TestAppContext;

#[gpui::test]
fn rows_keep_the_end_of_their_branch_and_a_readable_project(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    r.other_project_thread(cx); // one shared project leaves the label out (#262)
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

    for (id, end) in [(one, "-one"), (two, "-two")] {
        let shown = shown_fitting(cx, &format!("row-branch:thread-{id}"));
        assert!(
            shown.ends_with(end) && shown.trim_start_matches('…').chars().count() >= 5,
            "BRANCH_END_CUT: row {id} shows {shown:?}"
        );
        let project = shown_fitting(cx, &format!("row-project:thread-{id}"));
        let kept = project.trim_end_matches('…');
        assert!(
            project == "demo-project" || kept.chars().count() >= 4,
            "PROJECT_CUT: row {id} shows {project:?}"
        );
    }
}

/// Sets the rig's project name and gives `one` and `two` their branches, then draws the sidebar afresh.
fn names(
    r: &super::manage_harness::Rig,
    project: &str,
    rows: [(i64, &str); 2],
    cx: &mut gpui::VisualTestContext,
) {
    r.other_project_thread(cx); // one shared project leaves the label out (#262)
    let id = r.project;
    r.ws.update(cx, |ws, _| {
        let p = ws.projects.iter_mut().find(|p| p.id == id).expect("project");
        p.name = project.into();
    });
    {
        let store = r.f.store.lock().expect("lock");
        for (row, branch) in rows {
            store.set_thread_branch(row, branch).expect("branch");
        }
    }
    r.reload(cx);
    shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

fn width(cx: &mut gpui::VisualTestContext, key: String) -> gpui::Pixels {
    cx.debug_bounds(Box::leak(key.into_boxed_str()))
        .expect("drawn")
        .size
        .width
}

/// #104, round 7: on a crowded line the project keeps more of its name than the branch (two projects that share a
/// start were cut to the same stub), and the branch still keeps a readable end.
#[gpui::test]
fn a_crowded_line_keeps_the_project_before_the_branch(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    let one = r.thread("one", cx);
    let two = r.thread("two", cx);
    names(
        &r,
        "a-rather-long-project-name-for-the-row",
        [
            (one, "feature/a-rather-long-branch-name-for-the-row"),
            (two, "feature/short"),
        ],
        cx,
    );
    let project = width(cx, format!("row-project:thread-{one}"));
    let branch = width(cx, format!("row-branch:thread-{one}"));
    assert!(project > branch, "PROJECT_FIRST: project {project:?}, branch {branch:?}");
    let shown = shown_fitting(cx, &format!("row-branch:thread-{one}"));
    assert!(
        shown.ends_with("-row") && shown.trim_start_matches('…').chars().count() >= 5,
        "BRANCH_STUB: {shown:?}"
    );
    assert!(
        shown_fitting(cx, &format!("row-project:thread-{one}")).ends_with('…'),
        "the long project is cut"
    );
}

/// #104: a short branch keeps its whole name, and the project takes the room it leaves.
#[gpui::test]
fn a_short_branch_stays_whole_and_the_project_takes_the_rest(cx: &mut TestAppContext) {
    let (r, cx) = rig(cx);
    let one = r.thread("one", cx);
    let two = r.thread("two", cx);
    names(
        &r,
        "a-rather-long-project-name-for-the-row",
        [(one, "feature/one"), (two, "fix/two")],
        cx,
    );
    for (id, end) in [(one, "one"), (two, "two")] {
        let shown = shown_fitting(cx, &format!("row-branch:thread-{id}"));
        assert_eq!(shown, end, "BRANCH_CUT: row {id}");
        let project = shown_fitting(cx, &format!("row-project:thread-{id}"));
        assert!(
            project.trim_end_matches('…').chars().count() >= 8,
            "PROJECT_STARVED: row {id} shows {project:?}"
        );
    }
}
