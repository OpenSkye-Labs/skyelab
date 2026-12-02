//! #129: hidden bidi and zero-width characters in what the timeline draws show as tokens (`⟪RLO⟫`): a Bash row's
//! command (often the only place an auto-allowed command shows), the user's own bubble, a reply (a raw character
//! or a `&#x202E;` reference), and thread titles from a prompt or a rename. A copy takes the drawn form.

use super::thread_model::{Items, Record, apply};
use crate::ui::test_support::tree;
use serde_json::json;
use skyelab_agent::{Block, Event};

const RLO: char = '\u{202E}';

fn items() -> Items {
    let mut items = Items::default();
    apply(&mut items, &Record::Prompt(format!("look at abc{RLO}def-gnp.exe")));
    apply(
        &mut items,
        &Record::Agent(Event::Assistant {
            content: vec![Block::ToolUse {
                id: "toolu_1".into(),
                name: "Bash".into(),
                input: json!({"command": format!("echo \"abc{RLO}def-gnp.exe\"")}),
            }],
        }),
    );
    apply(
        &mut items,
        &Record::Agent(Event::User {
            content: vec![Block::ToolResult {
                tool_use_id: "toolu_1".into(),
                content: json!("abc"),
                is_error: false,
                edit_start: None,
            }],
        }),
    );
    apply(
        &mut items,
        &Record::Agent(Event::Assistant {
            content: vec![Block::Text {
                text: format!(
                    "Saved a&#x202E;b and `x{RLO}y`.\n\n```sh\necho c{RLO}d\n```\n"
                ),
            }],
        }),
    );
    items
}

fn click_label(label: &str, cx: &mut gpui::VisualTestContext) {
    let at = tree(cx)
        .iter()
        .find(|s| s.label().is_some_and(|l| l.starts_with(label)))
        .unwrap_or_else(|| panic!("no {label:?} drawn"))
        .bounds()
        .center();
    cx.simulate_click(at, gpui::Modifiers::default());
    cx.run_until_parked();
}

#[gpui::test]
fn the_timeline_draws_and_copies_hidden_characters_as_tokens(cx: &mut gpui::TestAppContext) {
    use super::claude_folded_turns_test::one_view;
    let bin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, skyelab_core::Provider::Claude, bin, None);
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(1200.)));
    super::shown_text::clear();
    one.view.update(cx, |v, cx| {
        v.items = items();
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();

    let bash = super::shown_text::shown("bash-command-toolu_1");
    assert!(
        bash.iter().any(|(t, _)| t == "echo \"abc⟪RLO⟫def-gnp.exe\""),
        "BASH_ROW_NOT_REVEALED: {bash:?}"
    );
    let bubble = super::shown_text::shown("prompt-text");
    assert!(
        bubble.iter().any(|(t, _)| t == "look at abc⟪RLO⟫def-gnp.exe"),
        "BUBBLE_NOT_REVEALED: {bubble:?}"
    );
    let labels: Vec<String> = tree(cx).iter().filter_map(|s| s.label().map(str::to_owned)).collect();
    let raw: Vec<_> = labels.iter().filter(|l| l.contains(RLO)).collect();
    assert!(raw.is_empty(), "RAW_RLO_IN_LABEL: {raw:?}");
    assert!(
        labels.iter().any(|l| l.starts_with("Copy reply: Saved a⟪RLO⟫b")),
        "the reply's entity drawn as a token: {labels:?}"
    );

    click_label("Copy reply", cx);
    let copied = cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
    assert!(
        copied.contains("a⟪RLO⟫b") && copied.contains("x⟪RLO⟫y") && !copied.contains(RLO),
        "COPY_REPLY_RAW: {copied:?}"
    );
    click_label("Copy code", cx);
    let copied = cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
    assert_eq!(copied.trim_end(), "echo c⟪RLO⟫d", "COPY_CODE_RAW");
}

#[cfg(unix)]
#[gpui::test]
fn titles_from_a_prompt_and_a_rename_show_tokens(cx: &mut gpui::TestAppContext) {
    use crate::workspace::threads_test::{fixture, open_workspace, project_thread, setup, wait_done};
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    let thread = project_thread(&f, &ws, cx);
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.simulate_input(&format!("fix{RLO}gnp.exe"));
    cx.simulate_keystrokes(if cfg!(target_os = "macos") {
        "cmd-enter"
    } else {
        "ctrl-enter"
    });
    wait_done(&thread, cx);
    let id = thread.read_with(cx, |t, _| t.thread.as_ref().expect("row").id);
    let row = ws.read_with(cx, |ws, _| {
        ws.threads.iter().find(|t| t.id == id).map(|t| t.title.clone())
    });
    assert_eq!(
        row.as_deref(),
        Some("fix⟪RLO⟫gnp.exe"),
        "TITLE_NOT_REVEALED in the sidebar row, without a reload"
    );
    assert_eq!(thread.read_with(cx, |t, _| t.title().to_string()), "fix⟪RLO⟫gnp.exe");

    ws.update_in(cx, |ws, window, cx| {
        ws.rename_thread(id, "a\u{2066}b".into(), window, cx)
    });
    crate::test_wait::wait_until(cx, "the rename", |cx| {
        ws.read_with(cx, |ws, _| {
            ws.threads.iter().any(|t| t.id == id && t.title.starts_with('a'))
        })
    });
    let row = ws.read_with(cx, |ws, _| {
        ws.threads.iter().find(|t| t.id == id).map(|t| t.title.clone())
    });
    assert_eq!(row.as_deref(), Some("a⟪LRI⟫b"), "RENAME_NOT_REVEALED");
    let stored = f.store.lock().expect("lock").thread(id).expect("read").expect("row");
    assert_eq!(stored.title, "a⟪LRI⟫b", "read back from the store");
}
