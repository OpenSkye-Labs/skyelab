//! Acceptance (#335, plan card): the card is titled by the plan's first heading ("Proposed plan" without one), and its
//! menu offers Copy, Download as markdown and Save to workspace. Save writes a new file in the thread's folder and
//! asks before replacing one already there.

use super::claude_folded_turns_test::{One, one_view, wait_until};
use super::thread_model::{ApprovalItem, Item};
use gpui::{Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext};
use skyelab_core::Provider;
use std::path::Path;

const PLAN: &str = "# Add dark mode\n\n1. Add the theme\n2. Test it";

fn plan(text: &str) -> Item {
    Item::Approval(ApprovalItem {
        id: "plan-1".into(),
        tool: "ExitPlanMode".into(),
        summary: String::new(),
        input: String::new(),
        raw: serde_json::json!({ "plan": text }),
        decision: None,
        rule: None,
    })
}

fn view<'a>(cx: &'a mut TestAppContext, text: &str) -> (One, &'a mut VisualTestContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    one.view.update(cx, |v, cx| {
        v.items = vec![Item::Prompt("plan it".into()), plan(text)].into();
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    (one, cx)
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn node(cx: &mut VisualTestContext, label: &str) -> Option<gpui::Bounds<Pixels>> {
    cx.update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(label) && s.visible())
        .map(|s| s.bounds())
}

fn pick(cx: &mut VisualTestContext, item: &str) {
    let menu = node(cx, "Plan actions").expect("NO_MENU: the card has its actions menu");
    click(cx, menu.center());
    let entry = node(cx, item).unwrap_or_else(|| panic!("MENU_ITEM: the menu offers {item}"));
    click(cx, entry.center());
}

#[gpui::test]
fn the_card_is_titled_by_the_first_heading(cx: &mut TestAppContext) {
    let (_one, cx) = view(cx, PLAN);
    assert!(
        node(cx, "Add dark mode").is_some(),
        "TITLE: the heading names the card"
    );
    assert!(
        node(cx, "Proposed plan").is_none(),
        "the default title is gone"
    );
}

#[gpui::test]
fn a_plan_without_a_heading_keeps_the_default_title(cx: &mut TestAppContext) {
    let (_one, cx) = view(cx, "1. Just do it");
    assert!(node(cx, "Proposed plan").is_some(), "DEFAULT_TITLE");
}

#[gpui::test]
fn copy_puts_the_plan_on_the_clipboard(cx: &mut TestAppContext) {
    let (_one, cx) = view(cx, PLAN);
    pick(cx, "Copy to clipboard");
    let copied = cx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default();
    assert_eq!(
        copied,
        format!("{PLAN}\n"),
        "COPY: the whole plan, title included"
    );
    assert!(
        node(cx, "Download as markdown").is_none(),
        "the menu closed"
    );
}

#[gpui::test]
fn save_writes_in_the_folder_and_asks_before_replacing(cx: &mut TestAppContext) {
    let (one, cx) = view(cx, PLAN);
    let file = one.dir.join("add-dark-mode.md");
    pick(cx, "Save to workspace");
    wait_until(cx, "the plan is saved", |_| file.exists());
    assert_eq!(
        std::fs::read_to_string(&file).expect("read"),
        format!("{PLAN}\n")
    );
    std::fs::write(&file, "mine").expect("edit");
    pick(cx, "Save to workspace");
    wait_until(cx, "it asks before replacing", |cx| {
        node(cx, "Replace add-dark-mode.md?").is_some()
    });
    assert_eq!(
        std::fs::read_to_string(&file).expect("read"),
        "mine",
        "OVERWRITE: nothing written yet"
    );
    let replace = node(cx, "Replace").expect("the dialog's Replace");
    click(cx, replace.center());
    wait_until(cx, "the plan replaces it", |_| {
        std::fs::read_to_string(&file).is_ok_and(|t| t != "mine")
    });
    assert_eq!(
        std::fs::read_to_string(&file).expect("read"),
        format!("{PLAN}\n")
    );
}
