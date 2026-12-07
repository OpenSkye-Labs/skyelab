//! #330: Settings → Chat's rich text composer. On (the default) the prompt has the Markdown keys, the composer's own
//! keys around it untouched; off, the same keys are the plain text area's.

use super::ThreadView;
use super::thread_extras::prefs;
use super::thread_model::Item;
use super::threads_test::{fixture, open_workspace, project_thread, setup};
use gpui::{Entity, TestAppContext, VisualTestContext};

/// `rich`: the setting, or `None` to leave its default.
fn open(rich: Option<bool>, cx: &mut TestAppContext) -> (Entity<ThreadView>, &mut VisualTestContext) {
    setup(cx);
    let f = fixture(true);
    let (ws, cx) = open_workspace(&f, cx);
    if let Some(rich) = rich {
        cx.update(|_, cx| prefs::edit(move |t| t.rich_text_composer = rich, cx))
            .detach();
    }
    let thread = project_thread(&f, &ws, cx);
    thread.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.run_until_parked();
    (thread, cx)
}

fn prompt(thread: &Entity<ThreadView>, cx: &mut VisualTestContext) -> String {
    thread.read_with(cx, |t, cx| t.prompt.read(cx).value().to_string())
}

fn sent(thread: &Entity<ThreadView>, cx: &mut VisualTestContext) -> usize {
    thread.read_with(cx, |t, _| {
        let prompts = t.items.iter().filter(|i| matches!(i, Item::Prompt(_)));
        prompts.count() + t.composer.queue.iter().count()
    })
}

#[gpui::test]
fn the_composer_s_markdown_keys_are_on_by_default(cx: &mut TestAppContext) {
    let (thread, cx) = open(None, cx);
    cx.simulate_input("- a");
    cx.simulate_keystrokes("shift-enter");
    cx.simulate_input("b");
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert_eq!(prompt(&thread, cx), "- a\n  - b", "Tab indents past the composer's own Tab");
    cx.simulate_keystrokes("shift-enter shift-enter");
    cx.simulate_input("```");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(prompt(&thread, cx), "- a\n  - b\n```\n", "a fence's Enter opens a block");
    assert_eq!(sent(&thread, cx), 0);
    cx.simulate_input("```");
    cx.simulate_keystrokes("enter");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(prompt(&thread, cx), "", "past the block Enter sends");
    assert_eq!(sent(&thread, cx), 1);
}

#[gpui::test]
fn the_setting_turns_the_markdown_keys_off(cx: &mut TestAppContext) {
    let (thread, cx) = open(Some(false), cx);
    cx.simulate_input("- a");
    cx.simulate_keystrokes("shift-enter");
    cx.run_until_parked();
    assert_eq!(prompt(&thread, cx), "- a\n");
    cx.simulate_input("```");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(sent(&thread, cx), 1, "a fence's Enter sends");
}

#[gpui::test]
fn the_switch_reaches_an_open_prompt_at_once(cx: &mut TestAppContext) {
    let (thread, cx) = open(None, cx);
    let input = thread.read_with(cx, |t, _| t.prompt.clone());
    assert!(input.read_with(cx, |i, _| i.is_markdown()));
    cx.update(|_, cx| prefs::edit(|t| t.rich_text_composer = false, cx))
        .detach();
    cx.run_until_parked();
    assert!(input.read_with(cx, |i, _| !i.is_markdown()), "no keystroke or focus needed");
}
