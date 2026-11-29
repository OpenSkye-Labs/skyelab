//! Own UI kit, stage 6d-1, criterion 4: the keys our code editor leaves to the view around it are the ones
//! gpui-component's code editor left, editable and read-only. The file preview hangs find (mod+F), save (mod+S),
//! leaving editing (Esc) and the tab's close on them, so one the editor kept would silently stop working.

use super::code_editor_harness::{Engine, Spec, cmd, open, passed, watch};
use gpui::TestAppContext;

fn keys() -> Vec<String> {
    let mut k: Vec<String> = ["f", "s", "w", "shift-f", "enter", "k", "g", "p", "t"]
        .iter()
        .map(|k| cmd(k))
        .collect();
    k.extend(
        ["escape", "tab", "shift-tab", "enter", "f3", "alt-enter"]
            .iter()
            .map(|k| k.to_string()),
    );
    k
}

/// For each key, whether it reached the parent.
fn reached(cx: &mut TestAppContext, engine: Engine, read_only: bool) -> Vec<(String, bool)> {
    let keys = keys();
    watch(cx, &keys.iter().map(String::as_str).collect::<Vec<_>>());
    let mut spec = Spec::new(engine, "fn main() {\n    let a = 1;\n}\n");
    spec.read_only = read_only;
    let (view, vcx) = open(cx, spec);
    keys.into_iter()
        .map(|k| {
            vcx.simulate_keystrokes(&k);
            vcx.run_until_parked();
            let went = passed(&view, vcx) > 0;
            (k, went)
        })
        .collect()
}

#[gpui::test]
fn editable_editor_passes_the_same_keys(cx: &mut TestAppContext) {
    let theirs = reached(cx, Engine::Theirs, false);
    crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"))
        .check("theirs", format!("{theirs:?}"));
    let ours = reached(cx, Engine::Ours, false);
    assert_eq!(ours, theirs);
}

#[gpui::test]
fn read_only_editor_passes_the_same_keys(cx: &mut TestAppContext) {
    let theirs = reached(cx, Engine::Theirs, true);
    crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"))
        .check("theirs", format!("{theirs:?}"));
    let ours = reached(cx, Engine::Ours, true);
    assert_eq!(ours, theirs);
}
