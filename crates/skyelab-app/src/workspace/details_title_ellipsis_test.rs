//! Acceptance (#159): a subagent title too long for its two lines in the details card ends in "…", not mid-word.

use super::layout::ToggleThreadDetails;
use super::shown_text;
use super::thread::ChildLink;
use super::threads_test::{fixture, open_workspace, project_thread, setup};
use crate::ui::Status;
use gpui::TestAppContext;

#[gpui::test]
fn a_long_subagent_title_ends_in_an_ellipsis(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    let title = "Run the full lint pass and list every warning and error with its file and line, then exit";
    thread.update(cx, |t, cx| {
        t.children = vec![ChildLink {
            id: 7,
            title: title.repeat(3).into(),
            status: Status::Idle,
            started_ms: 0,
            ask: None,
            ended_ms: None,
            ran_ms: None,
            cost_usd: None,
        }];
        cx.notify();
    });
    cx.dispatch_action(ToggleThreadDetails);
    shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let (shown, _) = shown_text::shown("details-agent-title-7")
        .into_iter()
        .next()
        .expect("the title is drawn");
    assert!(shown.ends_with('…'), "CUT_WITHOUT_ELLIPSIS: {shown:?}");
    assert!(shown.len() < title.repeat(3).len(), "it was cut: {shown:?}");
}
