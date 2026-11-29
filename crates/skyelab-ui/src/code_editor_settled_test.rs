//! Own UI kit, stage 6d-2c: the differences left between our code editor and gpui-component's, settled before the
//! file preview moves to ours. Select All after a backward selection keeps the caret at the start, as theirs. After an
//! input method commit, Down keeps the column the commit ended at; theirs reads a column from its layout while the
//! text was still marked and lands past it, which we don't copy. Cut with nothing selected leaves the clipboard as it was,
//! in both (a side-by-side run settled it: theirs writes nothing either).

use super::code_editor_harness::{Engine, Field, Spec, cmd, open, ours, selection, value};
use super::code_editor_steps::{keys, same, spec};
use super::text_area_harness::to_end;
use gpui::{ClipboardItem, EntityInputHandler as _, TestAppContext};

const TEXT: &str = "fn main() {\n    let a = 1;\n}\n";

#[gpui::test]
fn select_all_after_a_backward_selection_keeps_the_caret_at_the_start(cx: &mut TestAppContext) {
    let steps = [
        keys(to_end()),
        keys("shift-left shift-left shift-left"),
        keys(cmd("a")),
        // Shift-Right then moves the start, not the end, when the caret is at the start.
        keys("shift-right"),
    ];
    same(cx, spec("rs", TEXT), &steps, &[]);
}

#[gpui::test]
fn select_all_after_a_forward_selection_still_ends_at_the_end(cx: &mut TestAppContext) {
    let steps = [
        keys("shift-right shift-right"),
        keys(cmd("a")),
        keys("shift-left"),
    ];
    same(cx, spec("rs", TEXT), &steps, &[]);
}

/// The caret (anchor, head) after an input method commits `你` four characters in and Down is pressed.
fn down_after_commit(cx: &mut TestAppContext, engine: Engine) -> (usize, usize) {
    let (view, vcx) = open(cx, Spec::new(engine, "let a = 1;\nlet b = 2;\n"));
    vcx.simulate_keystrokes("right right right right");
    let field = view.read_with(vcx, |h, _| h.field.clone_handle());
    vcx.update(|window, cx| match field {
        Field::Ours(i) => i.update(cx, |i, cx| {
            i.replace_and_mark_text_in_range(None, "n", None, window, cx);
            i.replace_and_mark_text_in_range(None, "ni", None, window, cx);
            i.replace_text_in_range(None, "你", window, cx);
        }),
        Field::Theirs(s) => s.update(cx, |s, cx| {
            s.replace_and_mark_text_in_range(None, "n", None, window, cx);
            s.replace_and_mark_text_in_range(None, "ni", None, window, cx);
            s.replace_text_in_range(None, "你", window, cx);
        }),
    });
    vcx.run_until_parked();
    assert_eq!(
        value(&view, vcx),
        "let 你a = 1;\nlet b = 2;\n",
        "{engine:?}"
    );
    vcx.simulate_keystrokes("down");
    vcx.run_until_parked();
    selection(&view, vcx)
}

#[gpui::test]
fn down_after_an_input_method_commit_keeps_the_commit_s_column(cx: &mut TestAppContext) {
    // The caret stands after "let 你", five characters in (the test text system draws every character alike): Down
    // lands five characters into the next line.
    let next = "let 你a = 1;\n".len();
    assert_eq!(down_after_commit(cx, Engine::Ours), (next + 5, next + 5));
    // Theirs takes the column from its layout while "ni" was marked, two characters past: kept different on purpose.
    assert_eq!(down_after_commit(cx, Engine::Theirs), (next + 7, next + 7));
}

/// Their caret-only Cut beside ours: neither touches the clipboard or the text.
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
    crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"))
        .check("theirs", format!("{:?}", seen[0]));
    assert_eq!(
        seen[1],
        (Some("kept".to_owned()), TEXT.to_owned()),
        "ours keeps the clipboard"
    );
    assert_eq!(seen[0], seen[1], "theirs does the same");
}

/// Only the code editor keeps a backward selection backward: a text field still selects forward (orchestrator,
/// 2026-11-29: code editor only).
#[gpui::test]
fn a_text_field_s_select_all_still_selects_forward(cx: &mut TestAppContext) {
    use super::text_input_harness as h;
    let (view, vcx) = h::focused(cx, 300., "hello");
    vcx.simulate_keystrokes("end shift-left shift-left");
    vcx.simulate_keystrokes(&h::cmd("a"));
    vcx.run_until_parked();
    assert_eq!(h::selection(&view, vcx), 0..5);
    assert_eq!(h::cursor(&view, vcx), 5, "the caret at the end");
}

/// The code editor colors with gpui-component's table: an `impl`'s name stays plain (diff rows keep theirs).
#[gpui::test]
fn the_editor_leaves_an_impl_s_name_plain(cx: &mut TestAppContext) {
    let text = "struct Counter {}\nimpl Counter {}\n";
    let (view, vcx) = open(cx, spec("rs", text));
    let input = ours(&view, vcx);
    let names = |line: usize| input.read_with(vcx, |i, _| i.painted_spans(line));
    let at = "impl ".len(); // spans are by byte range of the line
    assert!(
        names(1).iter().all(|(r, _)| !r.contains(&at)),
        "impl's name unnamed: {:?}",
        names(1)
    );
    assert!(
        names(0).iter().any(|(_, n)| *n == "type"),
        "the struct's name is a type"
    );
}
