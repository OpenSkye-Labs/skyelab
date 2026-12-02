//! Own UI kit, stage 7d-2 (.agent/plans/2026-11-29-own-ui-kit-markdown-swap.md), criterion 3: the replies the engine
//! panicked on (a line break before an inline code chip that starts with a closing mark and a space, with wide text
//! after it) draw, select and copy in the timeline on the one path left.

use super::claude_folded_turns_test::one_view;
use super::thread_model::Item;
use gpui::{ClipboardItem, Modifiers, MouseButton, TestAppContext, point, px};
use skyelab_core::Provider;
use std::path::Path;

#[gpui::test]
fn a_chip_before_wide_text_draws_selects_and_copies(cx: &mut TestAppContext) {
    let bin = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let (one, cx) = one_view(cx, Provider::Claude, bin, None);
    let tail = "一二三四五六七八九十".repeat(12);
    // Every line-break position before the chip: one of them hangs the `;` and the space into it.
    let texts: Vec<String> = (0..60)
        .map(|k| {
            let prefix: String = (0..k).map(|i| if i % 6 == 5 { ' ' } else { 'a' }).collect();
            format!("{prefix} `; ls` {tail}")
        })
        .collect();
    for text in texts {
        one.view.update(cx, |v, cx| {
            v.items = vec![Item::Text(text.clone())].into();
            v.lists.reset(1, cx);
            cx.notify();
        });
        cx.run_until_parked();
        one.view.update_in(cx, |v, window, cx| v.focus_prompt(window, cx));
        let r = cx.debug_bounds("reply-text").expect("the reply is drawn");
        let (from, to) = (r.origin + point(px(2.), px(6.)), point(r.right() - px(2.), r.bottom() - px(4.)));
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        // Through the text: a drag that touches no glyph selects nothing.
        for step in 1..=4 {
            let at = from + (to - from) * (step as f32 / 4.);
            cx.simulate_mouse_move(at, Some(MouseButton::Left), Modifiers::none());
            cx.run_until_parked();
        }
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(String::new())));
        cx.simulate_keystrokes(if cfg!(target_os = "macos") { "cmd-c" } else { "ctrl-c" });
        cx.run_until_parked();
        let copied = cx.read_from_clipboard().and_then(|c| c.text()).unwrap_or_default();
        assert!(copied.contains("; ls") && copied.contains("一二三"), "{text:?} copied {copied:?}");
        cx.update(crate::ui::selection::clear);
    }
}
