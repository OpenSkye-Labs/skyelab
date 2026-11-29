//! Own UI kit, stage 6d-2b-1, criterion 11: with several cursors the editor's accessibility node is what it is with
//! the primary alone (gpui-component's code editor gives assistive clients the primary selection only).

use super::code_editor_cursor_steps::{Act, add_above, add_below, keys, run_act, step};
use super::code_editor_harness::{Engine, open};
use super::code_editor_steps::{Step, spec};
use gpui::{Role, TestAppContext};
use gpui_base::test_support::snapshots;

const TEXT: &str = "let a = 1;\nlet b = 2;\nlet c = 3;\n";

/// (role, value, the text runs' selection as (anchor, focus) characters).
type Node = (Option<Role>, Option<String>, (usize, usize));

/// The node named "Code": its role and value, the text runs' selection (anchor, focus in characters), and how many
/// selections the editor holds.
fn node(
    cx: &mut TestAppContext,
    acts: &[Act],
) -> (Node, usize) {
    let mut s = spec("rs", TEXT);
    s.engine = Engine::Ours;
    let (view, vcx) = open(cx, s);
    for a in acts {
        run_act(&view, vcx, a);
    }
    let input = super::code_editor_harness::ours(&view, vcx);
    let (runs, count) = input.read_with(vcx, |i, _| {
        (
            super::text_input_a11y::runs_of(i, 1.).selection(),
            i.selections().len(),
        )
    });
    let snaps = vcx.update(|window, _| snapshots(window));
    let n = snaps
        .iter()
        .find(|s| s.label() == Some("Code"))
        .expect("a node named Code");
    ((n.role(), n.value().map(str::to_owned), runs), count)
}

#[gpui::test]
fn the_node_follows_the_primary(cx: &mut TestAppContext) {
    let primary = [step(Step::Line(1)), keys("right right shift-right")];
    let mut several = primary.to_vec();
    several.extend([add_below(), add_above(), add_above()]);
    let (with_extras, count) = node(cx, &several);
    assert!(count > 1, "extra cursors were added: {count}");
    assert_eq!(with_extras, node(cx, &primary).0);
}
