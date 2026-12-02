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
        v.lists.reset(v.items.len(), cx);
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
    let warning = super::shown_text::shown("approval-hidden-warning");
    assert!(
        warning.iter().any(|(t, _)| t.starts_with("This input contains hidden characters (shown as ⟪…⟫)")),
        "NO_WARNING: the card says the input holds hidden characters: {warning:?}"
    );
    assert!(vcx.debug_bounds("approval-hidden-warning").is_some());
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

#[test]
fn a_thread_allow_from_any_client_becomes_allow_once_for_a_hidden_ask() {
    use super::ask_approval::narrowed;
    use skyelab_agent::Decision;
    let mut items = Items::default();
    items.push(Item::Approval(ask("h", json!({"command": "echo a\u{202E}b"}))));
    items.push(Item::Approval(ask("c", json!({"command": "echo ab"}))));
    assert_eq!(narrowed(&items, "h", Decision::AllowThread), Decision::AllowOnce, "WIDE_ALLOW_KEPT");
    assert_eq!(narrowed(&items, "h", Decision::Deny), Decision::Deny);
    assert_eq!(narrowed(&items, "c", Decision::AllowThread), Decision::AllowThread);
}

#[gpui::test]
fn a_long_disguised_command_keeps_its_tail_in_the_title(cx: &mut gpui::TestAppContext) {
    let command = format!("echo {} abc\u{202E}def-gnp.exe TAIL", "word ".repeat(60));
    let (labels, _) = draw(ask("4", json!({"command": command})), cx);
    assert!(
        labels.iter().any(|l| l.starts_with("Bash: echo") && l.contains("abc⟪RLO⟫def-gnp.exe TAIL")),
        "TAIL_LOST: {labels:?}"
    );
}

#[test]
fn emoji_and_joiners_keep_the_wide_answers() {
    use super::ask_approval::wide_allows;
    for raw in [json!({"command": "echo \u{26A0}\u{FE0F} done"}), json!({"command": "echo \u{1F469}\u{200D}\u{1F4BB}"})] {
        assert!(wide_allows(&ask("e", raw.clone())), "{raw}");
    }
}
