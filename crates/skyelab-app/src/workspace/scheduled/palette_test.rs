//! Acceptance 9: "Schedule this prompt…" is offered from a composer and opens Scheduled tasks with the
//! composer's text and project in a new task.

use super::super::{NewThread, SelectProject};
use super::test_util::{open, rig};
use gpui::TestAppContext;

#[gpui::test]
fn schedule_this_prompt_prefills_a_new_task(cx: &mut TestAppContext) {
    let rig = rig(true);
    let (ws, cx) = open(&rig, cx);
    cx.dispatch_action(SelectProject { id: rig.project });
    cx.run_until_parked();
    cx.dispatch_action(NewThread);
    cx.run_until_parked();
    let thread = ws
        .read_with(cx, |ws, _| ws.open_threads.last().cloned())
        .expect("a new thread tab");
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_input("triage new issues");
    cx.run_until_parked();

    // Listed in the palette while the composer has focus.
    let labels: Vec<String> = ws.update_in(cx, |ws, window, cx| {
        let focus = window.focused(cx).expect("the composer is focused");
        ws.palette_entries(&focus, window, cx)
            .into_iter()
            .map(|e| e.label.to_string())
            .collect()
    });
    assert!(
        labels.iter().any(|l| l == "Schedule this prompt…"),
        "{labels:?}"
    );

    cx.dispatch_action(super::compose::SchedulePrompt);
    cx.run_until_parked();
    let shown = ws.read_with(cx, |ws, _| {
        !ws.settings_open
            && ws.utility() == Some(crate::workspace::settings_tab::Utility::Scheduled)
    });
    assert!(shown, "Scheduled tasks is shown");
    let page = ws
        .read_with(cx, |ws, _| ws.scheduled.clone())
        .expect("the page");
    let (prompt, project) = page.read_with(cx, |p, cx| {
        let e = p.editor.as_ref().expect("the editor is open");
        (e.prompt.read(cx).value().to_string(), e.draft.project)
    });
    assert_eq!(prompt, "triage new issues");
    assert_eq!(project, Some(rig.project));
}

#[gpui::test]
fn composer_request_waits_for_the_open_draft(cx: &mut TestAppContext) {
    let rig = rig(true);
    let (ws, cx) = open(&rig, cx);
    cx.dispatch_action(super::compose::ScheduleText {
        prompt: "First draft".into(),
        project: rig.project,
    });
    cx.run_until_parked();
    cx.dispatch_action(super::compose::ScheduleText {
        prompt: "Second request".into(),
        project: rig.project,
    });
    cx.run_until_parked();
    let page = ws
        .read_with(cx, |ws, _| ws.scheduled.clone())
        .expect("scheduled dialog");
    page.read_with(cx, |p, cx| {
        assert_eq!(
            p.editor
                .as_ref()
                .expect("original draft")
                .prompt
                .read(cx)
                .value()
                .as_ref(),
            "First draft"
        );
    });
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    page.read_with(cx, |p, cx| {
        let editor = p.editor.as_ref().expect("queued editor");
        assert_eq!(editor.prompt.read(cx).value().as_ref(), "Second request");
        assert_eq!(editor.draft.project, Some(rig.project));
    });
}
