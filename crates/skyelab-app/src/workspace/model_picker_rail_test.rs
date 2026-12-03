//! Acceptance (#252): the model picker gives no column to a provider rail. The rail only ever held the folder's one
//! bound account (a thread never switches account), took ~48 px and cut "Account default (Opus 5.5)" short.

use super::claude_folded_turns_test::one_view;
use gpui::TestAppContext;
use std::path::Path;

#[gpui::test]
fn the_model_list_starts_at_the_menus_edge(cx: &mut TestAppContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, skyelab_core::Provider::Claude, bin, None);
    cx.run_until_parked();
    one.view.update_in(cx, |v, window, cx| v.toggle_picker(window, cx));
    cx.run_until_parked();
    let menu = cx.debug_bounds("model-picker-menu").expect("the picker is open");
    let row = cx.debug_bounds("pick-model-row").expect("a model row");
    let inset = f32::from(row.left() - menu.left());
    assert!(inset <= 16., "something takes {inset} px left of the model list");
}
