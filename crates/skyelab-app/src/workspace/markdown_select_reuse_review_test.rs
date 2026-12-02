//! Review finding C1: a frame that reuses the cached timeline's prepaint (a composer-only redraw) must not drop the
//! replies from the window's selection.

use super::claude_folded_turns_test::one_view;
use super::thread_model::Item;
use gpui::{Modifiers, MouseButton, TestAppContext, point, px};
use skyelab_core::Provider;
use std::path::Path;

#[gpui::test]
fn a_press_after_a_composer_only_redraw_still_selects_reply_text(cx: &mut TestAppContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    one.view.update(cx, |v, cx| {
        v.items = vec![Item::Text("The first reply has plain words to select here.".into())].into();
        v.lists.reset(v.items.len(), cx);
        cx.notify();
    });
    cx.run_until_parked();
    one.view.update_in(cx, |v, window, cx| v.focus_prompt(window, cx));
    cx.run_until_parked();
    let r = cx.debug_bounds("reply-text").expect("a reply drawn");
    let from = r.origin + point(px(4.), px(8.));
    let to = from + point(px(200.), px(0.));
    cx.simulate_mouse_move(from, None, Modifiers::none());
    cx.run_until_parked();
    // A redraw of the composer alone (as its caret blink makes): the cached timeline is reused.
    let prompt = one.view.read_with(cx, |v, _| v.prompt.clone());
    prompt.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    let text = cx.update(crate::ui::selection::selected_text);
    assert!(text.contains("first reply"), "REUSED_FRAME_DROPPED_REPLY: {text:?}");
}
