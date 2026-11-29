//! Own UI kit, stage 7d-1 (.agent/plans/2026-11-29-own-ui-kit-markdown-drawing.md), criteria 7 and 8: with our
//! markdown drawing switched on, replies keep what the timeline does with them (7b's cases: the code block's copy
//! button, the table's copy menu, link clicks with the allowlist, find marks on the matched words, a streamed reply
//! growing in place), and the switch is on only when a debug build asks for it.

use super::claude_folded_turns_test::{One, one_view};
use super::thread_model::Item;
use crate::ui::markdown::own;
use gpui::{Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px};
use skyelab_agent::DeltaKind;
use skyelab_core::Provider;
use std::path::Path;

#[cfg(target_os = "macos")]
const M: &str = "cmd";
#[cfg(not(target_os = "macos"))]
const M: &str = "ctrl";

/// A thread view drawing replies with ours (`on`) or the engine.
fn view(cx: &mut TestAppContext, on: bool) -> (One, &mut VisualTestContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    cx.update(|_, cx| own::set_on(cx, on));
    (one, cx)
}

fn show(one: &One, cx: &mut VisualTestContext, items: Vec<Item>) {
    one.view.update(cx, |v, cx| {
        v.items = items.into();
        v.lists.reset(v.items.len());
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

fn node(cx: &mut VisualTestContext, label: &str) -> Option<gpui::Bounds<Pixels>> {
    cx.update(|window, _| gpui_base::test_support::snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(label) && s.visible())
        .map(|s| s.bounds())
}

fn reply_start(cx: &mut VisualTestContext) -> Point<Pixels> {
    let b = cx.debug_bounds("reply-text").expect("a reply drawn");
    b.origin + point(px(10.), px(8.))
}

/// Ours drew the reply (its element carries this selector, inside the reply; the engine's doesn't).
fn ours_drawn(cx: &mut VisualTestContext) -> bool {
    let (Some(own), Some(reply)) = (cx.debug_bounds("own-markdown"), cx.debug_bounds("reply-text")) else {
        return false;
    };
    reply.contains(&own.center())
}

#[gpui::test]
fn the_switch_picks_the_engine(cx: &mut TestAppContext) {
    let (one, cx) = view(cx, false);
    show(&one, cx, vec![Item::Text("plain words".into())]);
    assert!(!ours_drawn(cx), "off: the engine draws");
    cx.update(|_, cx| own::set_on(cx, true));
    show(&one, cx, vec![Item::Text("plain words".into())]);
    assert!(ours_drawn(cx), "on: ours draws");
}

#[test]
fn only_a_debug_build_that_asks_switches_it_on() {
    assert!(own::from_env(Some("own"), true));
    assert!(!own::from_env(Some("own"), false), "release builds ignore it");
    assert!(!own::from_env(None, true));
    assert!(!own::from_env(Some("engine"), true));
    assert!(!own::from_env(Some(""), true));
}

#[gpui::test]
fn the_code_block_copy_button_copies_its_code(cx: &mut TestAppContext) {
    let (one, cx) = view(cx, true);
    show(&one, cx, vec![Item::Text("Run:\n\n```rust\nfn main() {}\n```\n".into())]);
    assert!(ours_drawn(cx));
    let b = cx.debug_bounds("code-copy").expect("a copy button on the block");
    click(cx, b.center());
    assert_eq!(clipboard(cx).trim_end(), "fn main() {}");
}

#[gpui::test]
fn the_table_copy_menu_copies_tsv(cx: &mut TestAppContext) {
    let (one, cx) = view(cx, true);
    show(&one, cx, vec![Item::Text("| a | b |\n|---|---|\n| 1 | 2 |\n".into())]);
    assert!(ours_drawn(cx));
    let button = node(cx, "Copy table").expect("a copy menu on the table");
    click(cx, button.center());
    let item = node(cx, "Copy as TSV").expect("the menu opened with its TSV item");
    click(cx, item.center());
    assert_eq!(clipboard(cx), "a\tb\n1\t2\n");
}

#[gpui::test]
fn a_web_link_opens_in_the_browser(cx: &mut TestAppContext) {
    let (one, cx) = view(cx, true);
    show(&one, cx, vec![Item::Text("[open the docs](https://example.com/docs)".into())]);
    assert!(ours_drawn(cx));
    let at = reply_start(cx);
    click(cx, at);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));
}

#[gpui::test]
fn a_script_link_opens_nothing(cx: &mut TestAppContext) {
    let (one, cx) = view(cx, true);
    show(&one, cx, vec![Item::Text("[open the docs](javascript:alert(1))".into())]);
    assert!(ours_drawn(cx));
    let at = reply_start(cx);
    click(cx, at);
    assert_eq!(cx.opened_url(), None);
}

/// A click on plain words, outside any link, opens nothing either.
#[gpui::test]
fn a_click_beside_a_link_opens_nothing(cx: &mut TestAppContext) {
    let (one, cx) = view(cx, true);
    show(
        &one,
        cx,
        vec![Item::Text("plain words first, then [the docs](https://example.com/docs)".into())],
    );
    assert!(ours_drawn(cx));
    let at = reply_start(cx);
    click(cx, at);
    assert_eq!(cx.opened_url(), None);
}

fn find_tinted(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, cx| {
        let warning = crate::ui::ActiveTheme::theme(cx).warning;
        let tints = [0.25, 0.6].map(|a| format!("{:?}", gpui::Background::from(warning.opacity(a))));
        window
            .painted_quads()
            .iter()
            .filter(|q| tints.contains(&format!("{:?}", q.background)))
            .count()
    })
}

#[gpui::test]
fn find_paints_a_mark_on_each_matched_word(cx: &mut TestAppContext) {
    let (one, cx) = view(cx, true);
    show(&one, cx, vec![Item::Text("a needle, `needle` and\n\n- needle".into())]);
    assert!(ours_drawn(cx));
    assert_eq!(find_tinted(cx), 0);
    one.view.update_in(cx, |v, window, cx| v.focus_prompt(window, cx));
    cx.simulate_keystrokes(&format!("{M}-f"));
    cx.simulate_keystrokes("n e e d l e");
    cx.run_until_parked();
    assert_eq!(find_tinted(cx), 3, "one mark per match, the current one included");
}

#[gpui::test]
fn a_streamed_reply_grows_in_place(cx: &mut TestAppContext) {
    let (one, cx) = view(cx, true);
    let live = |text: &str| Item::Live {
        kind: DeltaKind::Text,
        text: text.into(),
    };
    show(&one, cx, vec![live("The first words")]);
    assert!(ours_drawn(cx));
    let before = cx.debug_bounds("streaming-text").expect("streaming row");
    show(&one, cx, vec![live("The first words\n\nand a second paragraph streamed in after them")]);
    let after = cx.debug_bounds("streaming-text").expect("streaming row");
    assert_eq!(after.origin, before.origin, "the row stays where it was");
    assert!(after.size.height > before.size.height, "and grows with the new paragraph");
}

/// A reference link opens the URL its definition gives (the click handler gets the resolved URL, as the engine's
/// does: 7b's harness opened it there).
#[gpui::test]
fn a_reference_link_opens_its_definition(cx: &mut TestAppContext) {
    let (one, cx) = view(cx, true);
    show(&one, cx, vec![Item::Text("[the docs][r] first\n\n[r]: https://example.com/r\n".into())]);
    assert!(ours_drawn(cx));
    let at = reply_start(cx);
    click(cx, at);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/r"));
}
