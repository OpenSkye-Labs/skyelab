//! Cmd-Backspace in a text area deletes to the line's start, as the old kit's textarea did, not to the text's start.

use super::text_area_harness::{Engine, Spec, cmd, open, value};
use gpui::TestAppContext;

#[gpui::test]
fn delete_to_start_stops_at_the_line_start(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, "one\ntwo"));
    vcx.simulate_keystrokes(&cmd("backspace"));
    vcx.run_until_parked();
    assert_eq!(value(&view, vcx), "one\n", "only the caret's line went");
}
