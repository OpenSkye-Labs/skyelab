//! Own UI kit, stage 6b, criterion 8: a multi-line field is a named `MultilineTextInput` whose value keeps its line
//! breaks, whose `SetValue` keeps them, and whose text runs are one per line with the selection placed by line.

use super::text_area_harness::{Engine, Spec, events, open, ours};
use super::text_input_a11y;
use crate::ui::TextInputEvent;
use gpui::{Role, TestAppContext};
use gpui_base::test_support::snapshots;

#[gpui::test]
fn a_text_area_is_a_named_multiline_input(cx: &mut TestAppContext) {
    let mut spec = Spec::new(Engine::Ours, "one\ntwo");
    spec.label = "Task prompt";
    let (view, vcx) = open(cx, spec);
    let snaps = vcx.update(|window, _| snapshots(window));
    let node = snaps
        .iter()
        .find(|s| s.label() == Some("Task prompt"))
        .expect("a node named Task prompt");
    assert_eq!(node.role(), Some(Role::MultilineTextInput));
    assert_eq!(node.value(), Some("one\ntwo"));

    let input = ours(&view, vcx);
    input.update_in(vcx, |i, window, cx| {
        i.accessibility_set_value("a\nb", window, cx)
    });
    vcx.run_until_parked();
    assert_eq!(input.read_with(vcx, |i, _| i.value().to_string()), "a\nb");
    assert_eq!(events(&view, vcx), [TextInputEvent::Change]);
}

#[test]
fn runs_are_one_per_line_with_the_selection_by_line() {
    // From after "o" in "one" (byte 1) to after "t" in "two" (byte 5).
    let runs = text_input_a11y::runs("one\ntwo", 1, 5);
    assert_eq!(runs.run_texts(), ["one\n", "two"]);
    assert_eq!(runs.selection_by_run(), ((0, 1), (1, 1)));
}
