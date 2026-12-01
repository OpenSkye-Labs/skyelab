//! #188 item 1: in a lane as narrow as the side chat's, the turn line ("Worked for 5.9s › 65.3k in · 486 out · $0.04")
//! never draws an item cut at the edge: items that don't fit drop whole, the cost first. The side chat's composer
//! shows a short placeholder that fits its lane.

use crate::workspace::claude_folded_turns_test::one_view;
use crate::workspace::thread_model::Item;
use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, px, size};
use skyelab_core::Provider;

fn done() -> Item {
    Item::Done {
        is_error: false,
        duration_ms: 5900,
        cost_usd: 0.0421,
        total_usd: 0.0421,
        usage: Some(skyelab_agent::Usage {
            input: 65_300,
            output: 486,
        }),
        at_ms: Some(1),
        error: None,
        copied: false,
    }
}

/// Which of the turn line's three items ("65.3k in", "486 out", "$0.0421") are drawn inside the line, after the
/// window is `width` wide.
fn shown(width: f32, cx: &mut TestAppContext) -> Vec<bool> {
    let bin =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    cx.simulate_resize(size(px(width), px(700.)));
    one.view.update(cx, |v, cx| {
        v.items = vec![
            Item::Prompt("go".into()),
            Item::Thinking {
                id: "think".into(),
                text: "hmm".into(),
            },
            Item::Text("done".into()),
            done(),
        ]
        .into();
        v.lists.reset(v.items.len());
        cx.notify();
    });
    cx.run_until_parked();
    let line = bounds(cx, "turn-meta");
    let toggle = bounds(cx, "turn-fold");
    assert!(
        toggle.right() <= line.left() + px(0.5),
        "\"Worked for\" stays drawn, before the items"
    );
    (0..3)
        .map(|ix| {
            let item = bounds(cx, ["turn-meta-0", "turn-meta-1", "turn-meta-2"][ix]);
            let inside = item.top() >= line.top() && item.bottom() <= line.bottom() + px(0.5);
            if inside {
                assert!(
                    item.right() <= line.right() + px(0.5),
                    "item {ix} is drawn whole: {item:?} in {line:?}"
                );
            }
            inside
        })
        .collect()
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is laid out"))
}

#[gpui::test]
fn a_narrow_turn_line_drops_whole_items_the_cost_first(cx: &mut TestAppContext) {
    let drawn = shown(330., cx);
    assert!(drawn[0], "the first item still fits: {drawn:?}");
    assert!(!drawn[2], "the cost drops first: {drawn:?}");
    // An in-order prefix: an item never shows after one that dropped.
    assert!(drawn.windows(2).all(|w| w[0] || !w[1]), "{drawn:?}");
}

#[gpui::test]
fn a_wide_turn_line_draws_every_item(cx: &mut TestAppContext) {
    assert_eq!(shown(1200., cx), [true, true, true]);
}

#[gpui::test]
fn a_side_chat_composer_has_the_short_placeholder(cx: &mut TestAppContext) {
    use crate::workspace::worktree_thread_test::{fixture, open_thread};
    let f = fixture();
    let (ws, a, cx) = open_thread(&f, cx);
    super::follow_test::with_side_chat(&ws, &a, cx);
    let side = ws.read_with(cx, |ws, cx| ws.side_chats[0].read(cx).view.clone());
    cx.run_until_parked();
    let (main, short) = (
        a.read_with(cx, |t, cx| t.prompt.read(cx).placeholder_text()),
        side.read_with(cx, |t, cx| t.prompt.read(cx).placeholder_text()),
    );
    assert_eq!(
        main.as_ref(),
        crate::workspace::thread::PLACEHOLDER,
        "the main composer keeps the full hint"
    );
    let idle = side.read_with(cx, |t, _| t.idle_placeholder());
    assert_eq!(
        short.as_ref(),
        idle,
        "the side chat shows its idle placeholder"
    );
    assert!(
        short.len() <= 20,
        "short enough for the tools panel: {short}"
    );
}
