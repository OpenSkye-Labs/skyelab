//! Own UI kit, stage 6d-2c: the differences left between our code editor and gpui-component's, settled before the
//! file preview moves to ours. Select All after a backward selection keeps the caret at the start, as theirs. After an
//! input method commit, Down keeps the column the commit ended at; theirs reads a column from its last layout (a stale
//! one) and lands one character short, which we don't copy. Cut with nothing selected leaves the clipboard as it was;
//! theirs writes an empty string over it, which we don't copy either.

use super::code_editor_harness::{Engine, Spec, cmd, open, ours, selection, value};
use super::code_editor_steps::{keys, same, spec};
use gpui::{ClipboardItem, EntityInputHandler as _, TestAppContext};

const TEXT: &str = "fn main() {\n    let a = 1;\n}\n";

#[gpui::test]
fn select_all_after_a_backward_selection_keeps_the_caret_at_the_start(cx: &mut TestAppContext) {
    let steps = [
        keys(cmd("down")),
        keys("shift-left shift-left shift-left"),
        keys(cmd("a")),
        // Shift-Right then moves the start, not the end, when the caret is at the start.
        keys("shift-right"),
    ];
    same(cx, spec("rs", TEXT), &steps, &[]);
}

#[gpui::test]
fn select_all_after_a_forward_selection_still_ends_at_the_end(cx: &mut TestAppContext) {
    let steps = [keys("shift-right shift-right"), keys(cmd("a")), keys("shift-left")];
    same(cx, spec("rs", TEXT), &steps, &[]);
}

#[gpui::test]
fn down_after_an_input_method_commit_keeps_the_commit_s_column(cx: &mut TestAppContext) {
    let text = "ab\nabcdef\n";
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, text));
    let input = ours(&view, vcx);
    vcx.simulate_keystrokes("right");
    input.update_in(vcx, |i, window, cx| {
        i.replace_and_mark_text_in_range(None, "n", None, window, cx);
        i.replace_and_mark_text_in_range(None, "ni", None, window, cx);
        i.replace_text_in_range(None, "你", window, cx);
    });
    vcx.run_until_parked();
    assert_eq!(value(&view, vcx), "a你b\nabcdef\n");
    vcx.simulate_keystrokes("down");
    vcx.run_until_parked();
    // The caret stood after "a你", two characters in (the test text system draws every character alike): Down lands
    // two characters into the next line.
    let next = "a你b\n".len();
    assert_eq!(selection(&view, vcx), (next + 2, next + 2));
}

#[gpui::test]
fn cut_with_nothing_selected_keeps_the_clipboard(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, TEXT));
    vcx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("kept".into())));
    vcx.simulate_keystrokes(&cmd("x"));
    vcx.run_until_parked();
    let clip = vcx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(clip.as_deref(), Some("kept"));
    assert_eq!(value(&view, vcx), TEXT, "nothing was cut");
}

/// What their caret-only Cut does to the clipboard, side by side with ours (6d-2b-2's note said nothing, the source
/// read said it writes ""): the run decides, and the module doc and the plan name the difference that is kept.
#[gpui::test]
fn their_caret_only_cut_beside_ours(cx: &mut TestAppContext) {
    let mut seen = Vec::new();
    for engine in [Engine::Theirs, Engine::Ours] {
        let (view, vcx) = open(cx, Spec::new(engine, TEXT));
        vcx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("kept".into())));
        vcx.simulate_keystrokes(&cmd("x"));
        vcx.run_until_parked();
        let clip = vcx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
        seen.push((clip, value(&view, vcx)));
    }
    assert_eq!(seen[1], (Some("kept".to_owned()), TEXT.to_owned()), "ours keeps the clipboard");
    assert_eq!(seen[0].1, TEXT, "theirs cuts no text either");
    assert_ne!(seen[0].0, seen[1].0, "theirs replaces the clipboard: {:?}", seen[0].0);
}
