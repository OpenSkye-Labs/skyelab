//! #71: a prompt stopped before the agent answered anything never reached Claude's session (Claude Code drops a
//! prompt its turn was interrupted on before any reply; T3's message_steering transcript, and the dogfood report
//! where the next turn could not find it). Its row says so and offers Send again; a prompt that got any reply, a
//! turn that finished, and other providers (which keep the prompt) show nothing.

use super::claude_folded_turns_test::one_view;
use super::thread::{Interrupt, Stop};
use super::thread_model::Item;
use super::threads_test::{
    fixture, open_workspace, project_thread, setup, type_and_send, wait_done, wait_until,
};
use gpui::{Modifiers, TestAppContext};
use skyelab_core::Provider;
use std::path::Path;

fn stopped() -> Item {
    Item::Done {
        is_error: true,
        duration_ms: 100,
        cost_usd: 0.0,
        total_usd: 0.0,
        usage: None,
        at_ms: Some(1),
        error: Some("interrupted".into()),
        copied: false,
    }
}

#[gpui::test]
fn a_prompt_stopped_at_once_reads_not_delivered_and_sends_again(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    type_and_send(&thread, cx);
    wait_done(&thread, cx);
    // "hang" prints nothing until the interrupt, then ends as Claude Code ends an aborted turn.
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_input("hang");
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-enter"
    } else {
        "ctrl-enter"
    });
    wait_until(cx, "the turn running", |cx| {
        thread.read_with(cx, |t, _| t.turn_running())
    });
    thread.update_in(cx, |t, window, cx| t.interrupt(&Interrupt, window, cx));
    let dones = |cx: &mut gpui::VisualTestContext| {
        thread.read_with(cx, |t, _| {
            t.items.iter().filter(|i| matches!(i, Item::Done { .. })).count()
        })
    };
    wait_until(cx, "the interrupted turn's end", |cx| dones(cx) == 2);
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("prompt-undelivered").is_some(),
        "BUG: a prompt the agent never got shows as sent"
    );
    let again = cx
        .debug_bounds("prompt-send-again")
        .expect("the row offers Send again");
    let prompts = |cx: &mut gpui::VisualTestContext| {
        thread.read_with(cx, |t, _| {
            t.items
                .iter()
                .filter(|i| matches!(i, Item::Prompt(p) if p == "hang"))
                .count()
        })
    };
    assert_eq!(prompts(cx), 1);
    cx.simulate_click(again.center(), Modifiers::none());
    wait_until(cx, "the prompt sent again", |cx| prompts(cx) == 2);
    // While that turn runs, Send again steers the text in, as typing it and sending would.
    let again = cx
        .debug_bounds("prompt-send-again")
        .expect("the first row still offers it");
    cx.simulate_click(again.center(), Modifiers::none());
    wait_until(cx, "the text steered in", |cx| {
        thread.read_with(cx, |t, _| {
            t.items.iter().any(|i| matches!(i, Item::Steer(p) if p == "hang"))
        })
    });
    // Only the agent ends a turn: a third divider proves it got the resent prompt ("hang" waits for the interrupt).
    thread.update_in(cx, |t, window, cx| t.interrupt(&Interrupt, window, cx));
    wait_until(cx, "the resent turn's end", |cx| dones(cx) == 3);
    thread.update_in(cx, |t, window, cx| t.stop(&Stop, window, cx));
    wait_until(cx, "the agent stopped", |cx| {
        thread.read_with(cx, |t, _| t.session.is_none())
    });
}

/// Whether the prompt row of `items` (in a `provider` thread) is marked not delivered.
fn marked(provider: Provider, items: Vec<Item>, cx: &mut TestAppContext) -> bool {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, provider, bin, None);
    one.view.update(cx, |v, cx| {
        v.items = items.into();
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("prompt-text").is_some(), "the prompt is drawn");
    cx.debug_bounds("prompt-undelivered").is_some()
}

#[gpui::test]
fn a_stopped_claude_prompt_with_no_reply_is_marked(cx: &mut TestAppContext) {
    let items = vec![Item::Prompt("go".into()), stopped()];
    assert!(marked(Provider::Claude, items, cx), "BUG: shown as sent");
}

/// T3's recorded Claude Code `message_steering` run: two prompts offered, the first interrupted at once (an aborted
/// result with zero usage and no reply), then the second answered. The first never reached the session.
#[gpui::test]
fn the_recorded_dropped_prompt_is_marked(cx: &mut TestAppContext) {
    use super::thread_model::{Items, Record, apply};
    use skyelab_agent::Event;
    let lines = [
        r#"{"type":"system","subtype":"init","cwd":"/w","session_id":"05f72f7d","tools":[],"model":"claude-sonnet-4-6"}"#,
        r#"{"type":"result","subtype":"error_during_execution","duration_ms":747,"duration_api_ms":0,"is_error":true,"num_turns":1,"stop_reason":null,"session_id":"05f72f7d","total_cost_usd":0,"usage":{"input_tokens":0,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":0},"modelUsage":{},"permission_denials":[],"terminal_reason":"aborted_streaming","errors":["Error: Request was aborted."]}"#,
        r#"{"type":"system","subtype":"init","cwd":"/w","session_id":"05f72f7d","tools":[],"model":"claude-sonnet-4-6"}"#,
        r#"{"type":"assistant","message":{"id":"msg_1","role":"assistant","model":"claude-sonnet-4-6","content":[{"type":"text","text":"steering fixture observed"}]},"parent_tool_use_id":null,"session_id":"05f72f7d"}"#,
        r#"{"type":"result","subtype":"success","is_error":false,"duration_ms":2100,"num_turns":1,"result":"steering fixture observed","session_id":"05f72f7d","total_cost_usd":0.01173675,"usage":{"input_tokens":3,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":7}}"#,
    ];
    let mut items = Items::default();
    apply(&mut items, &Record::Prompt("Respond with exactly: steering fixture initial response".into()));
    apply(&mut items, &Record::Steer("Actually, respond with exactly: steering fixture observed".into()));
    for line in lines {
        apply(&mut items, &Record::Agent(Event::parse(line)));
    }
    assert!(
        marked(Provider::Claude, items.iter().cloned().collect(), cx),
        "BUG: the prompt Claude dropped shows as sent"
    );
}

#[gpui::test]
fn a_prompt_that_got_a_reply_is_not_marked(cx: &mut TestAppContext) {
    let items = vec![
        Item::Prompt("go".into()),
        Item::Text("half an answer".into()),
        stopped(),
    ];
    assert!(!marked(Provider::Claude, items, cx));
}

#[gpui::test]
fn a_turn_that_failed_on_its_own_is_not_marked(cx: &mut TestAppContext) {
    let mut failed = stopped();
    if let Item::Done { error, .. } = &mut failed {
        *error = Some("API Error: 500 overloaded".into());
    }
    assert!(!marked(Provider::Claude, vec![Item::Prompt("go".into()), failed], cx));
}

#[gpui::test]
fn a_codex_prompt_is_not_marked(cx: &mut TestAppContext) {
    // Codex records the prompt when its turn starts, so a stop before any reply still leaves it in the session.
    let items = vec![Item::Prompt("go".into()), stopped()];
    assert!(!marked(Provider::Codex, items, cx));
}
