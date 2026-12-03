//! #260 item 3: a line cut at an Edit card's edge fades out there (as the Changes tab's do since #211), so a clipped
//! line never stops mid-letter with no cue. A line that fits has no fade.

use super::claude_folded_turns_test::one_view;
use super::thread_model::{Item, ToolItem};
use gpui::{TestAppContext, px, size};
use serde_json::json;
use skyelab_core::Provider;
use std::path::Path;

#[gpui::test]
fn a_cut_line_in_an_edit_card_fades_at_the_edge(cx: &mut TestAppContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    cx.simulate_resize(size(px(900.), px(700.)));
    let long = format!("let means = \"{}\";", "no time to explain ".repeat(20));
    let item = Item::Tool(ToolItem {
        id: "e1".into(),
        name: "Edit".into(),
        raw: json!({ "file_path": "/w/a.rs", "old_string": "x", "new_string": long }),
        input: String::new(),
        result: Some("ok".into()),
        is_error: false,
        edit_start: None,
    });
    one.view.update(cx, |v, cx| {
        v.items = vec![item].into();
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("edit-card").is_some(), "the card is drawn");
    let fades = cx.update(|window, _| {
        let fade = f32::from(crate::ui::edge_fade::EDGE_FADE) * window.scale_factor();
        window
            .painted_quads()
            .into_iter()
            .filter(|q| q.background.as_solid().is_none() && (q.bounds.size.width.0 - fade).abs() < 1.)
            .count()
    });
    assert_eq!(fades, 1, "NO_CUE: the cut line has one fade, the short removed line none");
}
