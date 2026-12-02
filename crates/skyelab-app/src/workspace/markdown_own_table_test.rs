//! Own UI kit, stage 7d-1c-1 (.agent/plans/2026-11-29-own-ui-kit-markdown-tables.md), criterion 5: drawn by our
//! markdown drawing, a reply's table keeps its copy menu (Markdown and TSV), and an HTML reply draws its blocks
//! (as tall as the engine draws it, where 7d-1b drew nothing).

use super::claude_folded_turns_test::{One, one_view};
use super::thread_model::Item;
use gpui::{Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext};
use skyelab_core::Provider;
use std::path::Path;

fn view(cx: &mut TestAppContext) -> (One, &mut VisualTestContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    (one, cx)
}

fn show(one: &One, cx: &mut VisualTestContext, items: Vec<Item>) {
    one.view.update(cx, |v, cx| {
        v.items = items.into();
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn clipboard(cx: &mut VisualTestContext) -> String {
    cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default()
}

/// The bounds of the visible control named `label`.
fn node(cx: &mut VisualTestContext, label: &str) -> Option<gpui::Bounds<Pixels>> {
    cx.update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(label) && s.visible())
        .map(|s| s.bounds())
}

/// Ours drew the reply, and a table in it (its frame carries `own-table`).
fn ours_drew_a_table(cx: &mut VisualTestContext) -> bool {
    let (Some(own), Some(table), Some(reply)) = (
        cx.debug_bounds("own-markdown"),
        cx.debug_bounds("own-table"),
        cx.debug_bounds("reply-text"),
    ) else {
        return false;
    };
    reply.contains(&own.center()) && own.contains(&table.center())
}

const TABLE: &str = "| a | b |\n|:--|--:|\n| 1 | 2 |\n";

fn copy_as(item: &str, cx: &mut TestAppContext) -> String {
    let (one, cx) = view(cx);
    show(&one, cx, vec![Item::Text(TABLE.into())]);
    assert!(ours_drew_a_table(cx), "ours drew the table");
    let button = node(cx, "Copy table").expect("a copy menu on the table");
    click(cx, button.center());
    let entry = node(cx, item).expect("the menu opened");
    click(cx, entry.center());
    clipboard(cx)
}

#[gpui::test]
fn the_table_copy_menu_copies_tsv(cx: &mut TestAppContext) {
    assert_eq!(copy_as("Copy as TSV", cx), "a\tb\n1\t2\n");
}

#[gpui::test]
fn the_table_copy_menu_copies_markdown(cx: &mut TestAppContext) {
    let md = copy_as("Copy as Markdown", cx);
    assert!(md.contains("| a | b |") && md.contains(":--") && md.contains("--:"), "{md}");
}

/// The reply row's height for `src`.
fn reply_height(one: &One, src: &str, cx: &mut VisualTestContext) -> Pixels {
    show(one, cx, vec![Item::Text(src.into())]);
    assert!(cx.debug_bounds("own-markdown").is_some(), "ours drew the reply");
    cx.debug_bounds("reply-text").expect("a reply drawn").size.height
}

#[gpui::test]
fn an_html_reply_draws_its_blocks(cx: &mut TestAppContext) {
    let src = "<div>\n<h2>Title</h2>\n<p>First paragraph.</p>\n<ul><li>one</li><li>two</li></ul>\n</div>\n";
    let (one, cx) = view(cx);
    let one_line = reply_height(&one, "Title", cx);
    let ours = reply_height(&one, src, cx);
    assert!(ours > one_line, "ours draws the HTML ({ours:?} vs one line {one_line:?})");
    // As tall as the engine's.
    super::markdown_draw_test::freeze("the HTML reply's height", &ours);
    super::markdown_draw_test::finish_frozen();
}

/// The replies the engine crashed on (a chip that breaks its inline flow, before wide text) draw on the one path
/// left, their table included, copy menu and all.
#[gpui::test]
fn a_reply_the_engine_crashed_on_keeps_its_table(cx: &mut TestAppContext) {
    let (one, cx) = view(cx);
    let tail = "一二三四五六七八九十".repeat(12);
    for k in 0..60 {
        let prefix: String = (0..k).map(|i| if i % 6 == 5 { ' ' } else { 'a' }).collect();
        let text = format!("{prefix} `; ls` {tail}\n\n{TABLE}");
        show(&one, cx, vec![Item::Text(text)]);
        assert!(ours_drew_a_table(cx), "ours drew the reply and its table ({k})");
        assert!(node(cx, "Copy table").is_some(), "with its copy menu ({k})");
    }
}
