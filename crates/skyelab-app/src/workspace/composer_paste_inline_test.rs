//! #324.4: a paste of 32 KiB or more becomes a text file; Cmd/Ctrl+Shift+V puts it in the prompt instead, whole.

use gpui::{ClipboardItem, TestAppContext};

const KEY: &str = if cfg!(target_os = "macos") { "cmd-shift-v" } else { "ctrl-shift-v" };

#[gpui::test]
fn a_paste_under_32_kib_stays_text_and_one_at_32_kib_is_a_file(cx: &mut TestAppContext) {
    let (one, cx) = super::composer_image_chip_test::composer_with(vec![], cx);
    let view = one.view.clone();
    let under = "line\n".repeat(2_000); // 10 KB of short lines: the old 8 KiB / 200-line rule took it
    let taken = view.update_in(cx, |t, window, cx| t.attach_clipboard(&ClipboardItem::new_string(under), window, cx));
    assert!(!taken, "UNDER_TAKEN: a paste under 32 KiB goes into the prompt");
    let long = "x".repeat(skyelab_core::prompt::LONG_PASTE_BYTES);
    let taken = view.update_in(cx, |t, window, cx| t.attach_clipboard(&ClipboardItem::new_string(long), window, cx));
    assert!(taken, "a 32 KiB paste becomes a file");
}

#[gpui::test]
fn the_inline_key_pastes_long_text_into_the_prompt(cx: &mut TestAppContext) {
    let (one, cx) = super::composer_image_chip_test::composer_with(vec![], cx);
    let view = one.view.clone();
    let long = "word ".repeat(8_000); // 40 KB
    cx.write_to_clipboard(ClipboardItem::new_string(long.clone()));
    view.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes(KEY);
    cx.run_until_parked();
    let (prompt, files) = view.read_with(cx, |t, cx| {
        (t.prompt.read(cx).value().to_string(), t.composer.attachments.len())
    });
    assert_eq!(files, 0, "INLINE_ATTACHED: the inline paste made a file");
    assert_eq!(prompt.len(), long.len(), "INLINE_CUT: the prompt holds the whole paste");
}

#[gpui::test]
fn the_inline_key_refuses_a_paste_that_would_take_the_prompt_over_its_limit(cx: &mut TestAppContext) {
    let (one, cx) = super::composer_image_chip_test::composer_with(vec![], cx);
    let view = one.view.clone();
    let held = "y".repeat(skyelab_core::prompt::MAX_PROMPT_CHARS - 10);
    view.update_in(cx, |t, window, cx| {
        t.prompt.update(cx, |p, cx| p.set_value(held.clone(), window, cx));
        t.focus_prompt(window, cx);
    });
    cx.write_to_clipboard(ClipboardItem::new_string("z".repeat(20))); // fits alone, not with the prompt
    cx.run_until_parked();
    cx.simulate_keystrokes(KEY);
    cx.run_until_parked();
    let (prompt, notice) = view.read_with(cx, |t, cx| {
        (t.prompt.read(cx).value().to_string(), t.composer.notice.clone())
    });
    assert_eq!(prompt, held, "OVER_PASTED: nothing goes in when the prompt would pass the limit");
    assert!(notice.is_some(), "the composer says why");
}

#[gpui::test]
fn the_inline_key_counts_crlf_as_the_one_break_the_prompt_keeps(cx: &mut TestAppContext) {
    let (one, cx) = super::composer_image_chip_test::composer_with(vec![], cx);
    let view = one.view.clone();
    let crlf = "a\r\n".repeat(40_001); // 120,003 characters as copied, 80,002 once the prompt holds it
    cx.write_to_clipboard(ClipboardItem::new_string(crlf));
    view.update_in(cx, |t, window, cx| t.focus_prompt(window, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes(KEY);
    cx.run_until_parked();
    let (len, notice) = view.read_with(cx, |t, cx| (t.prompt.read(cx).value().len(), t.composer.notice.clone()));
    assert_eq!(len, 80_002, "CRLF_REFUSED: a paste that fits once its breaks are \\n was refused: {notice:?}");
}
