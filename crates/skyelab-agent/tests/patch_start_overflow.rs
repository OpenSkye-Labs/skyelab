//! The place comes from the agent's output and from stored rows: a huge line number drops the numbers, never panics.

use serde_json::json;
use skyelab_agent::timeline::ToolItem;
use skyelab_agent::timeline::cards::{edit_lines, patch_start};

#[test]
fn a_huge_old_start_never_panics() {
    let r = json!({"oldString":"a","structuredPatch":[{"oldStart":4294967295u64,"lines":[" a","-b","+c"]}]});
    let _ = patch_start(&r);
    let tool = ToolItem {
        id: "e".into(),
        name: "Edit".into(),
        input: String::new(),
        raw: json!({"file_path":"/w/a","old_string":"a\nb","new_string":"a\nc"}),
        result: Some("ok".into()),
        is_error: false,
        edit_start: Some(u32::MAX),
    };
    let _ = edit_lines(&tool);
}
