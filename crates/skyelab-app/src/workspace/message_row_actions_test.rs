//! #332: a message's actions (copy, time, fork) are in the accessibility tree without hovering and take the keyboard
//! focus; a prompt is dated and has its own Copy; a long prompt folds behind "Show full message"; a turn that answered
//! nothing says "(empty response)".

use super::thread_model::Record;
use super::threads_test::{fixture, open_workspace, project_thread, setup, type_and_send, wait_done};
use super::timeline_focus_reveal_test::{focused, tab_to};
use gpui::{TestAppContext, VisualTestContext};
use skyelab_agent::Event;

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.draw(cx).clear(cx);
    });
}

fn labels(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect()
}

fn label_starting(cx: &mut VisualTestContext, prefix: &str) -> String {
    let all = labels(cx);
    all.iter()
        .find(|l| l.starts_with(prefix))
        .cloned()
        .unwrap_or_else(|| panic!("no node named {prefix}…: {all:?}"))
}

#[gpui::test]
fn message_actions_are_reachable_without_hovering(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    draw(cx);

    // Nothing hovered: both rows' copy buttons are still nodes a screen reader or agent-desktop can press.
    let reply = label_starting(cx, "Copy reply: ");
    let prompt = label_starting(cx, "Copy message: ");
    // #329: Edit from here sits in the same row, beside Copy.
    label_starting(cx, "Edit from here: ");
    assert!(cx.debug_bounds("prompt-actions").is_some(), "the prompt's actions row is drawn");
    let sent = thread.read_with(cx, |t, _| {
        let ix = t.items.iter().position(|i| matches!(i, super::thread_model::Item::Prompt(_)));
        ix.and_then(|ix| t.items.sent_at(ix))
    });
    assert!(sent.is_some(), "a sent prompt is dated");

    // The keyboard reaches them too, and the row shows while one has the focus.
    assert!(cx.debug_bounds("prompt-actions-focused").is_none(), "nothing focused yet");
    tab_to(cx, &prompt, false);
    assert_eq!(focused(cx).as_deref(), Some(prompt.as_str()));
    // A full redraw (the timeline is a cached view; a reused one keeps no debug selectors).
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("prompt-actions-focused").is_some(),
        "FOCUSED_ACTIONS_STAY_TRANSPARENT"
    );
    tab_to(cx, &reply, false);
    assert_eq!(focused(cx).as_deref(), Some(reply.as_str()));
}

fn result() -> Record {
    Record::Agent(Event::Result {
        is_error: false,
        duration_ms: 1000,
        total_cost_usd: 0.0,
        result: None,
        prompts: 1,
        usage: None,
        turn_cost_usd: None,
    })
}

#[gpui::test]
fn a_long_prompt_folds_and_an_unanswered_turn_says_so(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    let long = (1..=20).map(|n| format!("line {n}")).collect::<Vec<_>>().join("\n");
    thread.update(cx, |t, cx| {
        t.push(&Record::Prompt("short".into()), cx);
        t.push(&result(), cx);
        t.push(&Record::Prompt(long), cx);
    });
    draw(cx);
    assert!(cx.debug_bounds("empty-response").is_some(), "the turn with no answer says so");
    assert!(labels(cx).iter().any(|l| l == "Show full message"), "the long prompt is folded");
    let folded = cx.debug_bounds("prompt-clip").map(|b| b.size.height);

    let toggle = cx.debug_bounds("prompt-fold").expect("fold toggle drawn").center();
    cx.simulate_click(toggle, gpui::Modifiers::default());
    draw(cx);
    assert!(labels(cx).iter().any(|l| l == "Show less"), "opened");
    let open = cx.debug_bounds("prompt-clip").map(|b| b.size.height);
    assert!(open > folded, "the opened prompt is taller: {folded:?} -> {open:?}");
}

#[gpui::test]
fn a_turn_that_only_thought_still_says_it_answered_nothing(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    thread.update(cx, |t, cx| {
        t.push(&Record::Prompt("think".into()), cx);
        t.push(
            &Record::Agent(Event::Assistant {
                content: vec![skyelab_agent::Block::Thinking {
                    thinking: "hmm".into(),
                }],
            }),
            cx,
        );
        t.push(&result(), cx);
    });
    draw(cx);
    // Its thinking folds under the header, so the divider row draws in its folded form.
    assert!(cx.debug_bounds("empty-response").is_some());
}
