//! #129: an approval card for an input holding hidden bidi or zero-width characters draws them as tokens
//! (`⟪RLO⟫`), warns about them, and offers only Allow once or Deny: no thread or project allow that a later,
//! differently-hidden call could ride on.

use super::thread_model::{ApprovalItem, Item, Items, Record, apply};
use crate::ui::test_support::tree;
use serde_json::{Value, json};

fn ask(id: &str, raw: Value) -> ApprovalItem {
    ApprovalItem {
        id: id.into(),
        tool: "Bash".into(),
        summary: skyelab_agent::summary(&raw),
        input: skyelab_agent::approval_json(&raw),
        raw,
        decision: None,
        rule: None,
    }
}

/// Draws one pending ask `a` in a running Claude thread; the labels of every drawn node.
fn draw(a: ApprovalItem, cx: &mut gpui::TestAppContext) -> (Vec<String>, gpui::VisualTestContext) {
    use super::claude_folded_turns_test::one_view;
    let bin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, skyelab_core::Provider::Claude, bin, None);
    let mut items = Items::default();
    apply(&mut items, &Record::Prompt("go".into()));
    items.push(Item::Approval(a));
    super::shown_text::clear();
    one.view.update(cx, |v, cx| {
        v.items = items;
        v.lists.reset(v.items.len());
        cx.notify();
    });
    cx.run_until_parked();
    let labels = tree(cx)
        .iter()
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    (labels, cx.clone())
}

#[gpui::test]
fn a_disguised_command_shows_tokens_a_warning_and_only_allow_once(cx: &mut gpui::TestAppContext) {
    let (labels, mut vcx) = draw(
        ask("1", json!({"command": "echo \"abc\u{202E}def-gnp.exe\"", "description": "Print\u{2066} it"})),
        cx,
    );
    assert!(
        labels
            .iter()
            .any(|l| l.starts_with("Bash: echo \"abc⟪RLO⟫def-gnp.exe\"")),
        "TITLE_NOT_REVEALED: {labels:?}"
    );
    let raw: Vec<_> = labels
        .iter()
        .filter(|l| l.contains('\u{202E}') || l.contains('\u{2066}'))
        .collect();
    assert!(raw.is_empty(), "RAW_BIDI_IN_LABEL: {raw:?}");
    assert!(
        vcx.debug_bounds("approval-hidden-warning").is_some(),
        "NO_WARNING: the card says the input holds hidden characters"
    );
}

#[gpui::test]
fn a_clean_command_with_a_disguised_description_reveals_the_note(cx: &mut gpui::TestAppContext) {
    let (labels, _) = draw(
        ask("2", json!({"command": "ls", "description": "List\u{202E}gnp.exe"})),
        cx,
    );
    let note = super::shown_text::shown("approval-note-2");
    assert!(
        note.iter().any(|(t, _)| t == "List⟪RLO⟫gnp.exe"),
        "NOTE_NOT_REVEALED: {note:?}"
    );
    assert!(labels.iter().all(|l| !l.contains('\u{202E}')), "{labels:?}");
}

#[gpui::test]
fn a_clean_ask_has_no_warning(cx: &mut gpui::TestAppContext) {
    let (_, mut vcx) = draw(ask("3", json!({"command": "ls", "description": "List"})), cx);
    assert!(vcx.debug_bounds("approval-hidden-warning").is_none());
}

/// The thread, prefix and project allows (the card's wide answers) go when any field holds a hidden character, and
/// whatever the tool: only Allow once and Deny are left.
#[test]
fn only_a_clean_input_gets_the_wide_answers() {
    use super::ask_approval::wide_allows;
    assert!(wide_allows(&ask("a", json!({"command": "ls"}))));
    for raw in [
        json!({"command": "echo \"abc\u{202E}def-gnp.exe\""}),
        json!({"command": "ls", "description": "x\u{200B}"}),
        json!({"command": "ls", "nested": [{"k": "\u{2066}"}]}),
    ] {
        assert!(!wide_allows(&ask("b", raw.clone())), "WIDE_ALLOW_OFFERED: {raw}");
    }
    let mut odd = ask("c", json!({"file_path": "/a"}));
    odd.tool = "mcp__x__\u{202E}y".into();
    assert!(!wide_allows(&odd), "a hidden character in the tool name");
}
