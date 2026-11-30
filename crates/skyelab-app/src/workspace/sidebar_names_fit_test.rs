//! #104: at the default sidebar width a row's meta line still tells threads apart. Two branches that share a prefix
//! (`feature/alpha-one`, `feature/alpha-two`) show the end of the part after the last `/`, and the project keeps a
//! readable start: the two share the line evenly (T3's row layout), while the account chip keeps its room (#69).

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

/// #104 (T3's row layout): on a crowded line the project and the branch share the room evenly, so neither is cut to
/// a stub while the other keeps more than half.
#[gpui::test]
fn a_crowded_line_splits_evenly_between_project_and_branch(cx: &mut TestAppContext) {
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
    // The branch's share also holds its 12 px icon and 2 px gap.
    let branch = width(cx, format!("row-branch:thread-{one}")) + gpui::px(14.);
    assert!(
        (project - branch).abs() <= gpui::px(2.),
        "UNEVEN: project {project:?}, branch {branch:?}"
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
