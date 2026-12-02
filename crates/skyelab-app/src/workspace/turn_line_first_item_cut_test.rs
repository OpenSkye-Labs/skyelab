//! The turn line's first item, too, drops whole when the lane can't fit it beside "Worked for".

use crate::workspace::claude_folded_turns_test::one_view;
use crate::workspace::thread_model::Item;
use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext, px, size};
use skyelab_core::Provider;

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is laid out"))
}

#[gpui::test]
fn a_very_narrow_turn_line_never_cuts_its_first_item(cx: &mut TestAppContext) {
    let bin = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    cx.simulate_resize(size(px(160.), px(700.)));
    one.view.update(cx, |v, cx| {
        v.items = vec![
            Item::Prompt("go".into()),
            Item::Thinking { id: "think".into(), text: "hmm".into() },
            Item::Text("done".into()),
            Item::Done {
                is_error: false,
                duration_ms: 5900,
                cost_usd: 0.0421,
                total_usd: 0.0421,
                usage: Some(skyelab_agent::Usage { input: 65_300, output: 486 }),
                at_ms: Some(1),
                error: None,
                copied: false,
            },
        ]
        .into();
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    let line = bounds(cx, "turn-meta");
    for sel in ["turn-meta-0", "turn-meta-1", "turn-meta-2"] {
        let item = bounds(cx, sel);
        let inside = item.top() >= line.top() && item.bottom() <= line.bottom() + px(0.5);
        if inside {
            assert!(item.right() <= line.right() + px(0.5), "CUT_ITEM {sel} drawn past the line's edge: {item:?} in {line:?}");
        }
    }
}
