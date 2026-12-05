//! Acceptance (#36): what a thread shows reaches the accessibility tree with a name a screen reader user can act on.
//! A side chat's prompt and Send are told apart from the main ones, an Edit approval names its file and change, the
//! composer footer's account and branch chips are labels, and a reply's text is a named node.

use super::claude_folded_turns_test::{one_view, wait_until};
use super::thread::composer::Submit;
use super::thread_model::Item;
use super::worktree_thread_test::{fixture, open_thread, send, wait_until as wait};
use crate::ui::test_support::{ElementSnapshot, snapshots};
use gpui::{Role, TestAppContext, VisualTestContext};
use skyelab_core::Provider;
use std::path::Path;

fn tree(cx: &mut VisualTestContext) -> Vec<ElementSnapshot> {
    cx.run_until_parked();
    cx.update(|window, _| snapshots(window))
}

fn labels(tree: &[ElementSnapshot], role: Role) -> Vec<String> {
    let mut out: Vec<String> = tree
        .iter()
        .filter(|s| s.role() == Some(role))
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    out.sort();
    out
}

#[gpui::test]
fn a_side_chats_prompt_and_send_are_named_apart_from_the_main_ones(cx: &mut TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait(cx, "the parent's turn ends", |cx| {
        thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running())
    });
    thread.update_in(cx, |t, window, cx| {
        t.prompt.update(cx, |p, cx| p.set_value("/side", window, cx));
        t.submit(Submit::Send, window, cx);
    });
    wait(cx, "the side chat pane", |cx| {
        ws.read_with(cx, |ws, _| ws.side_chats.len() == 1)
    });
    let side = ws.read_with(cx, |ws, cx| ws.side_chats[0].read(cx).view.clone());
    wait(cx, "the side chat loads", |cx| side.read_with(cx, |v, _| !v.read_only));
    let t = tree(cx);
    let mut fields = labels(&t, Role::TextInput);
    fields.extend(labels(&t, Role::MultilineTextInput));
    let prompts: Vec<_> = fields.iter().filter(|l| l.contains("prompt")).collect();
    assert_eq!(prompts.len(), 2, "two prompts drawn: {fields:?}");
    assert_ne!(prompts[0], prompts[1], "the two prompts share a name: {prompts:?}");
    let buttons = labels(&t, Role::Button);
    let sends: Vec<_> = buttons.iter().filter(|l| l.starts_with("Send")).collect();
    assert_eq!(sends.len(), 2, "two Send buttons drawn: {buttons:?}");
    assert_ne!(sends[0], sends[1], "the two Send buttons share a name: {sends:?}");
}

/// The window after one finished turn with a reply, in a git repo.
fn after_a_turn(cx: &mut TestAppContext) -> Vec<ElementSnapshot> {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait(cx, "the turn ends with a reply", |cx| {
        thread.read_with(cx, |t, _| {
            t.thread.is_some() && !t.turn_running() && t.last_answer().is_some()
        })
    });
    tree(cx)
}

#[gpui::test]
fn the_footer_chips_are_named_labels(cx: &mut TestAppContext) {
    let t = after_a_turn(cx);
    let mut names = labels(&t, Role::Label);
    // The branch opens its picker after a send too (#287): a named button.
    names.extend(labels(&t, Role::Button));
    for chip in ["Account: ", "Branch: ", "Checkout: "] {
        assert!(
            names.iter().any(|l| l.starts_with(chip) && l.len() > chip.len()),
            "no {chip:?} chip label: {names:?}"
        );
    }
}

#[gpui::test]
fn a_reply_is_a_named_node(cx: &mut TestAppContext) {
    let t = after_a_turn(cx);
    let docs = labels(&t, Role::Document);
    assert!(
        docs.iter().any(|l| l.starts_with("Reply: ") && l.len() > "Reply: ".len()),
        "no named reply node: {docs:?}"
    );
}

#[gpui::test]
fn an_edit_approval_names_its_file_and_change(cx: &mut TestAppContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    one.view
        .update_in(cx, |v, window, cx| {
            v.mode = skyelab_agent::Mode::Default; // a new thread's Full access would skip the ask
            v.submit_remote("permit edit", window, cx)
        })
        .expect("started");
    wait_until(cx, "the request in the thread", |cx| {
        one.view.read_with(cx, |v, _| v.items.iter().any(|i| matches!(i, Item::Approval(_))))
    });
    let t = tree(cx);
    let names = labels(&t, Role::Label);
    assert!(
        names
            .iter()
            .any(|l| l.contains("Edit") && l.contains("main.rs") && l.contains('+')),
        "no label naming the edit, its file and its change: {names:?}"
    );
}
