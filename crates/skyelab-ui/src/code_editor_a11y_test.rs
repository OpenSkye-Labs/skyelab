//! Own UI kit, stage 6d-1, criterion 8: our code editor exposes what gpui-component's code editor exposed to
//! assistive clients: the named node's role, value (line breaks and CRLF kept), focus and disabled state, editable
//! and read-only, and an accessibility `SetValue` is an undoable edit that emits `Change`, refused while read-only.

use super::code_editor_harness::{Engine, Spec, cmd, events, open, ours, value};
use crate::TextInputEvent;
use crate::test_support::reference::snapshots;
use gpui::{Role, TestAppContext};

const TEXT: &str = "fn main() {\r\n    let a = 1;\r\n}\r\n";

/// The node named "Code": (role, value, focused, disabled).
type Node = (Option<Role>, Option<String>, Option<bool>, Option<bool>);

fn node(cx: &mut TestAppContext, engine: Engine, read_only: bool) -> Node {
    let mut spec = Spec::new(engine, TEXT);
    spec.read_only = read_only;
    let (_, vcx) = open(cx, spec);
    let snaps = vcx.update(|window, _| snapshots(window));
    let n = snaps
        .iter()
        .find(|s| s.label() == Some("Code"))
        .expect("a node named Code");
    (
        n.role(),
        n.value().map(str::to_owned),
        n.focused(),
        n.disabled(),
    )
}

#[gpui::test]
fn the_node_is_theirs_editable_and_read_only(cx: &mut TestAppContext) {
    for read_only in [false, true] {
        let theirs = node(cx, Engine::Theirs, read_only);
        crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"))
            .check("theirs", format!("{theirs:?}"));
        let ours = node(cx, Engine::Ours, read_only);
        assert_eq!(ours, theirs, "read-only {read_only}");
    }
}

#[gpui::test]
fn set_value_is_an_edit_and_read_only_refuses_it(cx: &mut TestAppContext) {
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, TEXT));
    let input = ours(&view, vcx);
    input.update_in(vcx, |i, window, cx| {
        i.accessibility_set_value("a\r\nb", window, cx)
    });
    vcx.run_until_parked();
    assert_eq!(value(&view, vcx), "a\r\nb");
    assert_eq!(events(&view, vcx), [TextInputEvent::Change]);
    vcx.simulate_keystrokes(&cmd("z"));
    assert_eq!(value(&view, vcx), TEXT);

    let mut spec = Spec::new(Engine::Ours, TEXT);
    spec.read_only = true;
    let (view, vcx) = open(cx, spec);
    let input = ours(&view, vcx);
    input.update_in(vcx, |i, window, cx| {
        i.accessibility_set_value("b", window, cx)
    });
    vcx.run_until_parked();
    assert_eq!(value(&view, vcx), TEXT);
}
