//! #131: the card for a Codex hidden-character hook ask (a command, or an MCP call) in a Codex thread draws the
//! characters as tokens with the warning and offers only Allow once and Deny; a wide allow from any client is
//! narrowed to once.

use super::thread_model::{ApprovalItem, Item, Items, Record, apply};
use crate::ui::test_support::tree;
use serde_json::{Value, json};

fn hook_ask(id: &str, tool: &str, raw: Value) -> ApprovalItem {
    ApprovalItem {
        id: id.into(),
        tool: tool.into(),
        summary: skyelab_agent::summary(&raw),
        input: skyelab_agent::approval_json(&raw),
        raw,
        decision: None,
        rule: None,
    }
}

/// Draws pending ask `a` in a running Codex thread: every drawn node's label.
fn draw(a: ApprovalItem, cx: &mut gpui::TestAppContext) -> Vec<String> {
    use super::claude_folded_turns_test::one_view;
    let bin =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../skyelab-agent/tests/fixtures/fake-codex.sh");
    let (one, cx) = one_view(cx, skyelab_core::Provider::Codex, bin, None);
    let mut items = Items::default();
    apply(&mut items, &Record::Prompt("go".into()));
    items.push(Item::Approval(a));
    super::shown_text::clear();
    one.view.update(cx, |v, cx| {
        v.items = items;
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    tree(cx).iter().filter_map(|s| s.label().map(str::to_owned)).collect()
}

/// The card's tokens and warning; `wide_allows` is what keeps the thread, prefix and project allows off the card
/// (its buttons draw only while a live agent waits).
fn assert_only_once_and_deny(a: &ApprovalItem, labels: &[String]) {
    assert!(!super::ask_approval::wide_allows(a), "WIDE_ALLOW_OFFERED");
    let raw: Vec<_> = labels
        .iter()
        .filter(|l| l.chars().any(skyelab_core::hidden_text::hidden))
        .collect();
    assert!(raw.is_empty(), "RAW_HIDDEN_IN_LABEL: {raw:?}");
    let warning = super::shown_text::shown("approval-hidden-warning");
    assert!(
        warning.iter().any(|(t, _)| t.starts_with("This input contains hidden characters")),
        "NO_WARNING: {warning:?}"
    );
}

#[gpui::test]
fn a_hidden_command_from_codexs_hook_shows_tokens_and_only_allow_once(cx: &mut gpui::TestAppContext) {
    let a = hook_ask("n-codex-hook-1", "Bash", json!({"command": "echo hi \u{202E} > ran.txt"}));
    let labels = draw(a.clone(), cx);
    assert!(
        labels.iter().any(|l| l.starts_with("Bash: echo hi ⟪RLO⟫ > ran.txt")),
        "TITLE_NOT_REVEALED: {labels:?}"
    );
    assert_only_once_and_deny(&a, &labels);
}

#[gpui::test]
fn a_hidden_mcp_input_from_codexs_hook_shows_tokens_and_only_allow_once(cx: &mut gpui::TestAppContext) {
    let a = hook_ask("n-codex-hook-2", "mcp__docs__say", json!({"text": "hi \u{200B}there"}));
    let labels = draw(a.clone(), cx);
    assert!(
        labels.iter().any(|l| l.contains("hi ⟪ZWSP⟫there")),
        "INPUT_NOT_REVEALED: {labels:?}"
    );
    assert_only_once_and_deny(&a, &labels);
}

#[test]
fn a_thread_allow_for_a_codex_hook_ask_becomes_allow_once() {
    use super::ask_approval::narrowed;
    use skyelab_agent::Decision;
    let mut items = Items::default();
    items.push(Item::Approval(hook_ask("n-codex-hook-3", "Bash", json!({"command": "echo a\u{2066}b"}))));
    assert_eq!(
        narrowed(&items, "n-codex-hook-3", Decision::AllowThread),
        Decision::AllowOnce,
        "WIDE_ALLOW_KEPT"
    );
}
