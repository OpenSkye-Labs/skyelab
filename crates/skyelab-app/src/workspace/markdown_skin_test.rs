//! Own UI kit, stage 7b (.agent/plans/2026-11-29-own-ui-kit-markdown-skin.md), criterion 5: replies drawn through
//! `ui::markdown` keep what the timeline does with them: the code block's copy button, the table's copy menu, link
//! clicks (web links open, other schemes don't), a drag selection (what copy takes), find marks painted on the matched
//! words, and a streamed reply growing in place.

use super::claude_folded_turns_test::{One, one_view};
use super::thread_model::Item;
use gpui::{
    Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};
use skyelab_agent::DeltaKind;
use skyelab_core::Provider;
use std::path::Path;

#[cfg(target_os = "macos")]
const M: &str = "cmd";
#[cfg(not(target_os = "macos"))]
const M: &str = "ctrl";

fn view(cx: &mut TestAppContext) -> (One, &mut VisualTestContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    one_view(cx, Provider::Claude, bin, None)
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
    cx.read_from_clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default()
}

/// The bounds of the visible control named `label`.
fn node(cx: &mut VisualTestContext, label: &str) -> Option<gpui::Bounds<Pixels>> {
    cx.update(|window, _| gpui_base::test_support::snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(label) && s.visible())
        .map(|s| s.bounds())
}

/// Where the first reply's text starts, a little inside it (on its first word).
fn reply_start(cx: &mut VisualTestContext) -> Point<Pixels> {
    let b = cx.debug_bounds("reply-text").expect("a reply drawn");
    b.origin + point(px(10.), px(8.))
}

#[cfg(unix)]
#[gpui::test]
fn the_code_block_copy_button_copies_its_code(cx: &mut TestAppContext) {
    let (one, cx) = view(cx);
    show(&one, cx, vec![Item::Text("Run:\n\n```rust\nfn main() {}\n```\n".into())]);
    let b = cx.debug_bounds("code-copy").expect("a copy button on the block");
    click(cx, b.center());
    assert_eq!(clipboard(cx).trim_end(), "fn main() {}");
}

#[cfg(unix)]
#[gpui::test]
fn the_table_copy_menu_copies_tsv(cx: &mut TestAppContext) {
    let (one, cx) = view(cx);
    show(
        &one,
        cx,
        vec![Item::Text("| a | b |\n|---|---|\n| 1 | 2 |\n".into())],
    );
    let button = node(cx, "Copy table").expect("a copy menu on the table");
    click(cx, button.center());
    let item = node(cx, "Copy as TSV").expect("the menu opened with its TSV item");
    click(cx, item.center());
    assert_eq!(clipboard(cx), "a\tb\n1\t2\n");
}

#[cfg(unix)]
#[gpui::test]
fn a_web_link_opens_in_the_browser(cx: &mut TestAppContext) {
    let (one, cx) = view(cx);
    show(&one, cx, vec![Item::Text("[open the docs](https://example.com/docs)".into())]);
    let at = reply_start(cx);
    click(cx, at);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));
}

#[cfg(unix)]
#[gpui::test]
fn a_script_link_opens_nothing(cx: &mut TestAppContext) {
    let (one, cx) = view(cx);
    show(&one, cx, vec![Item::Text("[open the docs](javascript:alert(1))".into())]);
    let at = reply_start(cx);
    click(cx, at);
    assert_eq!(cx.opened_url(), None);
}

#[cfg(unix)]
#[gpui::test]
fn a_drag_selects_a_reply_s_text_for_copy(cx: &mut TestAppContext) {
    let (one, cx) = view(cx);
    show(&one, cx, vec![Item::Text("alpha beta gamma".into())]);
    // As in the app: the composer has the focus while the user drags over a reply.
    one.view.update_in(cx, |v, window, cx| v.focus_prompt(window, cx));
    let b = cx.debug_bounds("reply-text").expect("a reply drawn");
    let from = b.origin + point(px(4.), px(8.));
    let to = b.origin + point(b.size.width - px(2.), px(8.));
    cx.simulate_mouse_move(from, None, Modifiers::none());
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    for step in 1..=4 {
        let at = from + (to - from) * (step as f32 / 4.);
        cx.simulate_mouse_move(at, Some(MouseButton::Left), Modifiers::none());
        cx.run_until_parked();
    }
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    // Copy reads this (the window root's copy binding isn't part of the harness's window).
    let selected = cx.update(|window, cx| gpui_base::TextSelection::selected_text(window, cx));
    assert_eq!(selected.trim(), "alpha beta gamma");
}

/// Quads painted in the find tint (the theme's warning color, see `find_marks`).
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

#[cfg(unix)]
#[gpui::test]
fn find_paints_a_mark_on_each_matched_word(cx: &mut TestAppContext) {
    let (one, cx) = view(cx);
    show(
        &one,
        cx,
        vec![Item::Text("a needle, `needle` and\n\n- needle".into())],
    );
    assert_eq!(find_tinted(cx), 0);
    one.view.update_in(cx, |v, window, cx| v.focus_prompt(window, cx));
    cx.simulate_keystrokes(&format!("{M}-f"));
    cx.simulate_keystrokes("n e e d l e");
    cx.run_until_parked();
    assert_eq!(find_tinted(cx), 3, "one mark per match, the current one included");
}

#[cfg(unix)]
#[gpui::test]
fn a_streamed_reply_grows_in_place(cx: &mut TestAppContext) {
    let (one, cx) = view(cx);
    let live = |text: &str| Item::Live {
        kind: DeltaKind::Text,
        text: text.into(),
    };
    show(&one, cx, vec![live("The first words")]);
    let before = cx.debug_bounds("streaming-text").expect("streaming row");
    show(
        &one,
        cx,
        vec![live("The first words\n\nand a second paragraph streamed in after them")],
    );
    let after = cx.debug_bounds("streaming-text").expect("streaming row");
    assert_eq!(after.origin, before.origin, "the row stays where it was");
    assert!(after.size.height > before.size.height, "and grows with the new paragraph");
}
