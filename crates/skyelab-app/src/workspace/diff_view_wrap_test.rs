//! #289.1 (after #260): a long line in an Edit card wraps, as T3 draws it, instead of being cut at the card's edge:
//! the card grows by the wrapped lines and nothing fades out unread.

use super::claude_folded_turns_test::one_view;
use super::diff_view::ROW_H;
use super::thread_model::{Item, ToolItem};
use gpui::{TestAppContext, px, size};
use serde_json::json;
use skyelab_core::Provider;
use std::path::Path;

fn edit(new: &str) -> Item {
    Item::Tool(ToolItem {
        id: "e1".into(),
        name: "Edit".into(),
        raw: json!({ "file_path": "/w/a.rs", "old_string": "x", "new_string": new }),
        input: String::new(),
        result: Some("ok".into()),
        is_error: false,
        edit_start: None,
    })
}

#[gpui::test]
fn a_long_line_in_an_edit_card_wraps(cx: &mut TestAppContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    cx.simulate_resize(size(px(900.), px(700.)));
    let mut card_height = |new: &str| {
        one.view.update(cx, |v, cx| {
            v.items = vec![edit(new)].into();
            v.lists.reset(v.items.len(), cx);
            cx.notify();
        });
        cx.run_until_parked();
        cx.debug_bounds("edit-card").expect("the card is drawn").size.height
    };
    let short = card_height("let means = 1;");
    let long = card_height(&format!("let means = \"{}\";", "no time to explain ".repeat(20)));
    assert!(
        long >= short + px(2. * ROW_H),
        "CUT: the long line wraps onto more lines ({short:?} short, {long:?} long)"
    );
    let fades = cx.update(|window, _| {
        let fade = f32::from(crate::ui::edge_fade::EDGE_FADE) * window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .filter(|q| q.background.as_solid().is_none() && (q.bounds.size.width.0 - fade).abs() < 1.)
            .count()
    });
    assert_eq!(fades, 0, "nothing is cut, so nothing fades");
}
