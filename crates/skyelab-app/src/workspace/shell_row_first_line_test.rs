//! Acceptance (#261): a collapsed shell row whose command spans lines keeps its icon and `$` on the first line, not
//! centered on the block.

use super::claude_folded_turns_test::one_view;
use super::thread_model::{Item, ToolItem};
use serde_json::json;
use std::path::Path;

#[gpui::test]
fn a_multi_line_command_keeps_its_prompt_on_the_first_line(cx: &mut gpui::TestAppContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, skyelab_core::Provider::Claude, bin, None);
    let command = "node -e '\nconsole.log(1)\nconsole.log(2)'";
    let raw = json!({ "command": command });
    one.view.update(cx, |v, cx| {
        v.items = vec![Item::Tool(ToolItem {
            id: "toolu_1".into(),
            name: "Bash".into(),
            input: raw.to_string(),
            raw,
            result: Some("1\n2".into()),
            is_error: false,
            edit_start: None,
        })]
        .into();
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    super::shown_text::clear();
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let (_, text) = super::shown_text::shown_at("bash-command-toolu_1")
        .into_iter()
        .next()
        .expect("the command is drawn");
    let prompt = cx.debug_bounds("bash-prompt").expect("the $ is drawn");
    let icon = cx.debug_bounds("bash-icon").expect("the icon is drawn");
    assert!(text.size.height > prompt.size.height * 2., "precondition: the command spans lines: {text:?}");
    for (what, b) in [("$", prompt), ("icon", icon)] {
        let first_line_mid = text.top() + prompt.size.height / 2.;
        let mid = b.top() + b.size.height / 2.;
        assert!(
            (mid - first_line_mid).abs() < gpui::px(2.),
            "PROMPT_OFF_FIRST_LINE: the {what} centers at {mid:?}, the first line at {first_line_mid:?}"
        );
    }
}
