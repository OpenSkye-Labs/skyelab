//! #37 (reopened on 0.1.8-nightly.20261130): a long or multi-line Bash ask showed its command three times, the last
//! as escaped JSON holding the description. A command that draws whole (newlines and tabs are visible as lines and
//! space) shows once in the card's mono title, with its description as the line under it; only text that could hide
//! part of the input still shows the JSON.

use super::ask_approval::command_title;
use super::ask_detail::{Detail, PREVIEW_LINES, detail};
use super::thread_model::ApprovalItem;
use serde_json::{Value, json};

fn bash(raw: Value) -> ApprovalItem {
    ApprovalItem {
        id: "1".into(),
        tool: "Bash".into(),
        summary: skyelab_agent::summary(&raw),
        input: serde_json::to_string_pretty(&raw).expect("json"),
        raw,
        decision: None,
        rule: None,
    }
}

#[test]
fn a_heredoc_shows_its_description_not_its_json() {
    let heredoc = "cat > notes.md <<'EOF'\n# Notes\n\tindented line\nEOF";
    let a = bash(json!({"command": heredoc, "description": "Write the notes file"}));
    assert_eq!(
        detail(&a, PREVIEW_LINES),
        Detail::Note("Write the notes file".into()),
        "BUG: a multi-line command falls back to the escaped JSON"
    );
    assert_eq!(
        command_title(&a).as_deref(),
        Some(heredoc),
        "the card's mono block draws every line, as sent"
    );
}

#[test]
fn a_long_command_with_escapes_shows_its_description_not_its_json() {
    let grep = format!(
        "grep -rnE \"split\\\\(|join\\\\(\" crates/ --include='*.rs' {}| head -50; echo TAIL-MARKER",
        "-e 'a long pattern that goes on' ".repeat(8)
    );
    let a = bash(json!({"command": grep, "description": "Find split and join calls"}));
    assert_eq!(
        detail(&a, PREVIEW_LINES),
        Detail::Note("Find split and join calls".into())
    );
    // The JSON was the only place the whole command showed: without it, the title must hold it all (the summary is
    // clipped at 200 characters, so a tail after it would go unseen).
    assert_eq!(command_title(&a).as_deref(), Some(grep.as_str()));
    assert!(grep.chars().count() > 200 && grep.ends_with("TAIL-MARKER"));
}

#[test]
fn text_that_could_hide_input_still_shows_the_json() {
    // A lone carriage return redraws over the start of its line; a zero-width space hides between words.
    for command in ["echo safe\rmake clean", "echo a\u{200B}b", "echo \u{202E}txt.exe"] {
        let a = bash(json!({"command": command, "description": "Looks harmless"}));
        assert_eq!(detail(&a, PREVIEW_LINES), Detail::Json, "{command:?}");
        assert_eq!(command_title(&a), None, "the title stays the one-line summary: {command:?}");
    }
}

/// The drawn height of the pending card's command block for a Bash ask of `command`.
fn command_block(command: &str, cx: &mut gpui::TestAppContext) -> gpui::Pixels {
    use super::claude_folded_turns_test::one_view;
    use super::thread_model::{Item, Items, Record, apply};
    let bin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, skyelab_core::Provider::Claude, bin, None);
    let mut items = Items::default();
    apply(&mut items, &Record::Prompt("go".into()));
    items.push(Item::Approval(bash(json!({"command": command, "description": "Run it"}))));
    one.view.update(cx, |v, cx| {
        v.items = items;
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    cx.debug_bounds("approval-command")
        .expect("the card draws its command")
        .size
        .height
}

#[gpui::test]
fn the_card_draws_every_line_of_a_long_command(cx: &mut gpui::TestAppContext) {
    let one = command_block("make deploy", cx);
    let heredoc = command_block("cat > notes.md <<'EOF'\n# Notes\nmore\nEOF", cx);
    assert!(
        heredoc > one * 3.5,
        "BUG: the heredoc's four lines drawn as one ({heredoc:?} vs {one:?})"
    );
    let long = "echo ".to_owned() + &"word ".repeat(120) + "TAIL-MARKER";
    assert!(command_block(&long, cx) > one * 1.5, "a long command wraps, never clips");
}
