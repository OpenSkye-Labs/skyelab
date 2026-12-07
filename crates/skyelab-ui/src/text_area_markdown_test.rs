//! #330: the composer's Markdown shortcuts in a text area with `markdown` on, one test per shortcut, and the same
//! keys untouched in one without it.

use super::TextInputEvent::PressEnter;
use super::text_area_harness::{Engine, Spec, cmd, events, open, ours, passed, value, watch};
use super::text_area_harness::Area;
use gpui::{Entity, TestAppContext, VisualTestContext};

/// A Markdown field holding `text`, caret at its end, Enter sending as the composer's default.
fn md<'a>(cx: &'a mut TestAppContext, text: &str) -> (Entity<Area>, &'a mut VisualTestContext) {
    watch(cx, &["enter", "tab", "shift-tab"]);
    let mut spec = Spec::new(Engine::Ours, text);
    (spec.submit, spec.markdown) = (true, true);
    open(cx, spec)
}

#[gpui::test]
fn shift_enter_continues_a_bullet_and_exits_on_an_empty_one(cx: &mut TestAppContext) {
    let (view, vcx) = md(cx, "- milk");
    vcx.simulate_keystrokes("shift-enter");
    assert_eq!(value(&view, vcx), "- milk\n- ");
    vcx.simulate_input("eggs");
    vcx.simulate_keystrokes("shift-enter shift-enter");
    assert_eq!(value(&view, vcx), "- milk\n- eggs\n", "the empty item's marker goes");
    vcx.simulate_keystrokes("shift-enter");
    assert_eq!(value(&view, vcx), "- milk\n- eggs\n\n", "past the list a plain line");
    assert_eq!(passed(&view, vcx), 0, "no Shift-Enter sends");
}

#[gpui::test]
fn shift_enter_numbers_an_ordered_list(cx: &mut TestAppContext) {
    let (view, vcx) = md(cx, "1. one");
    vcx.simulate_keystrokes("shift-enter");
    assert_eq!(value(&view, vcx), "1. one\n2. ");
}

#[gpui::test]
fn shift_enter_adds_an_unchecked_task(cx: &mut TestAppContext) {
    let (view, vcx) = md(cx, "- [x] done");
    vcx.simulate_keystrokes("shift-enter");
    assert_eq!(value(&view, vcx), "- [x] done\n- [ ] ");
}

#[gpui::test]
fn shift_enter_continues_a_quote(cx: &mut TestAppContext) {
    let (view, vcx) = md(cx, "> said");
    vcx.simulate_keystrokes("shift-enter");
    assert_eq!(value(&view, vcx), "> said\n> ");
    vcx.simulate_keystrokes("shift-enter");
    assert_eq!(value(&view, vcx), "> said\n");
}

#[gpui::test]
fn a_continuation_is_one_undo_step(cx: &mut TestAppContext) {
    let (view, vcx) = md(cx, "- a");
    vcx.simulate_keystrokes("shift-enter");
    vcx.simulate_keystrokes(&cmd("z"));
    assert_eq!(value(&view, vcx), "- a");
}

#[gpui::test]
fn tab_and_shift_tab_indent_a_list_line(cx: &mut TestAppContext) {
    let (view, vcx) = md(cx, "- a\n- b");
    vcx.simulate_keystrokes("tab");
    assert_eq!(value(&view, vcx), "- a\n  - b");
    vcx.simulate_keystrokes("shift-tab");
    assert_eq!(value(&view, vcx), "- a\n- b");
    assert_eq!(passed(&view, vcx), 0);
}

#[gpui::test]
fn tab_on_a_plain_line_goes_on_to_the_parent(cx: &mut TestAppContext) {
    let (view, vcx) = md(cx, "plain");
    vcx.simulate_keystrokes("tab");
    assert_eq!(value(&view, vcx), "plain");
    assert_eq!(passed(&view, vcx), 1);
}

#[gpui::test]
fn a_fence_and_enter_open_a_code_block_that_keeps_indent(cx: &mut TestAppContext) {
    let (view, vcx) = md(cx, "```rust");
    vcx.simulate_keystrokes("enter");
    assert_eq!(value(&view, vcx), "```rust\n", "Enter adds a line, it doesn't send");
    let shift = PressEnter {
        secondary: false,
        shift: true,
    };
    assert_eq!(events(&view, vcx).last(), Some(&shift), "reported as a line");
    vcx.simulate_input("  let x");
    vcx.simulate_keystrokes("enter");
    assert_eq!(value(&view, vcx), "```rust\n  let x\n  ");
    vcx.simulate_keystrokes("tab");
    assert_eq!(value(&view, vcx), "```rust\n  let x\n    ", "Tab indents in a block");
    assert_eq!(passed(&view, vcx), 0);
}

#[gpui::test]
fn a_closing_fence_and_enter_leave_the_block(cx: &mut TestAppContext) {
    let (view, vcx) = md(cx, "```\na\n```");
    vcx.simulate_keystrokes("enter");
    assert_eq!(value(&view, vcx), "```\na\n```\n");
    assert_eq!(passed(&view, vcx), 0);
    vcx.simulate_input("b");
    vcx.simulate_keystrokes("enter");
    assert_eq!(value(&view, vcx), "```\na\n```\nb", "outside the block Enter sends");
    assert_eq!(passed(&view, vcx), 1);
}

#[gpui::test]
fn two_blank_lines_in_a_block_close_it(cx: &mut TestAppContext) {
    let (view, vcx) = md(cx, "```\na");
    vcx.simulate_keystrokes("enter enter");
    assert_eq!(value(&view, vcx), "```\na\n\n");
    vcx.simulate_keystrokes("enter");
    assert_eq!(value(&view, vcx), "```\na\n```\n");
    let caret = ours(&view, vcx).read_with(vcx, |i, _| i.cursor());
    assert_eq!(caret, "```\na\n```\n".len(), "the caret below the block");
    assert_eq!(passed(&view, vcx), 0);
}

#[gpui::test]
fn without_markdown_the_keys_are_the_text_area_s(cx: &mut TestAppContext) {
    watch(cx, &["enter", "tab"]);
    let mut spec = Spec::new(Engine::Ours, "- a");
    spec.submit = true;
    let (view, vcx) = open(cx, spec);
    vcx.simulate_keystrokes("shift-enter");
    assert_eq!(value(&view, vcx), "- a\n");
    vcx.simulate_keystrokes("tab");
    assert_eq!(passed(&view, vcx), 1, "Tab goes on");
    vcx.simulate_input("```");
    vcx.simulate_keystrokes("enter");
    assert_eq!(value(&view, vcx), "- a\n```", "a fence's Enter sends");
    assert_eq!(passed(&view, vcx), 1);
}

#[gpui::test]
fn markdown_is_off_until_turned_on(cx: &mut TestAppContext) {
    let (view, vcx) = md(cx, "**b**");
    let input = ours(&view, vcx);
    assert!(input.read_with(vcx, |i, _| !i.md_styles().is_empty()));
    input.update(vcx, |i, cx| i.set_markdown(false, cx));
    assert!(input.read_with(vcx, |i, _| i.md_styles().is_empty()));
}

#[gpui::test]
fn the_input_method_composes_inside_styled_text_and_enter_commits(cx: &mut TestAppContext) {
    use gpui::EntityInputHandler as _;
    let (view, vcx) = md(cx, "- **粗体** ");
    let input = ours(&view, vcx);
    let end = "- **粗体** ".encode_utf16().count();
    vcx.update(|window, cx| {
        input.update(cx, |i, cx| {
            i.replace_and_mark_text_in_range(None, "ni", None, window, cx);
            i.replace_and_mark_text_in_range(Some(end..end + 2), "你", None, window, cx);
            assert_eq!(i.marked_text_range(window, cx), Some(end..end + 1));
        })
    });
    vcx.run_until_parked();
    vcx.simulate_keystrokes("enter");
    assert_eq!(value(&view, vcx), "- **粗体** 你", "Enter commits, no new item");
    assert_eq!(passed(&view, vcx), 0, "and sends nothing");
    vcx.simulate_keystrokes("shift-enter");
    assert_eq!(value(&view, vcx), "- **粗体** 你\n- ");
}

#[gpui::test]
fn two_blank_lines_mid_block_are_kept(cx: &mut TestAppContext) {
    // PEP 8's two blank lines between functions: Enter there adds a third, the block stays whole.
    let (view, vcx) = md(cx, "```\na\n\n\nb\n```");
    vcx.simulate_keystrokes("up up enter");
    assert_eq!(value(&view, vcx), "```\na\n\n\n\nb\n```");
    assert_eq!(passed(&view, vcx), 0);
}

#[gpui::test]
fn inline_triple_backticks_are_no_fence(cx: &mut TestAppContext) {
    let (view, vcx) = md(cx, "```ls``` fails");
    vcx.simulate_keystrokes("enter");
    assert_eq!(value(&view, vcx), "```ls``` fails", "Enter sends");
    assert_eq!(passed(&view, vcx), 1);
}

#[gpui::test]
fn two_blank_lines_before_a_closing_fence_are_kept(cx: &mut TestAppContext) {
    let (view, vcx) = md(cx, "```\na\n\n\n```");
    vcx.simulate_keystrokes("up enter");
    assert_eq!(value(&view, vcx), "```\na\n\n\n\n```");
    assert_eq!(passed(&view, vcx), 0);
}

#[gpui::test]
fn shift_enter_before_the_marker_adds_no_second_marker(cx: &mut TestAppContext) {
    let (view, vcx) = md(cx, "- milk");
    vcx.simulate_keystrokes("left left left left left left shift-enter");
    assert_eq!(value(&view, vcx), "\n- milk");
    vcx.simulate_keystrokes("right shift-enter");
    assert_eq!(value(&view, vcx), "\n-\n milk", "in the marker: a plain break");
}
