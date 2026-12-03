//! The command palette lists saved machines' threads and their projects as New thread targets, and acts there.

use super::env_harness::*;
use super::*;
use gpui::VisualTestContext;

fn labels(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<String> {
    ws.update_in(cx, |ws, window, cx| {
        let focus = ws.focus.clone();
        ws.palette_entries(&focus, window, cx)
            .iter()
            .map(|e| e.label.to_string())
            .collect()
    })
}

fn run(ws: &Entity<Workspace>, label: &str, cx: &mut VisualTestContext) {
    let entry = ws.update_in(cx, |ws, window, cx| {
        let focus = ws.focus.clone();
        ws.palette_entries(&focus, window, cx)
            .into_iter()
            .find(|e| e.label == label)
            .unwrap_or_else(|| panic!("no palette entry {label}"))
    });
    cx.update(|window, cx| (entry.run)(window, cx));
}

#[gpui::test]
fn palette_lists_remote_projects_and_threads(cx: &mut gpui::TestAppContext) {
    let remote = remote_side(FakeTailnet::default());
    let (ws, _, cx) = local_workspace(Arc::default(), None, remote.options(), cx);
    connect(&ws, &remote, cx);
    let short = skyelab_daemon::testing::NODE_NAME.split('.').next().expect("a label").to_owned();
    let open = format!("Open thread: fix the login bug · {short}");
    wait_until(cx, "the remote thread in the palette", |cx| labels(&ws, cx).contains(&open));
    // Its project is one of New thread's targets.
    let entries = ws.read_with(cx, |ws, cx| {
        ws.new_thread_in_entries(cx).into_iter().map(|e| e.label.to_string()).collect::<Vec<_>>()
    });
    assert!(entries.contains(&format!("New thread in: app · On {short}")), "{entries:?}");
    run(&ws, &open, cx);
    wait_until(cx, "the remote thread's page", |cx| {
        ws.read_with(cx, |ws, _| ws.remote_tabs().len()) == 1
    });
}
