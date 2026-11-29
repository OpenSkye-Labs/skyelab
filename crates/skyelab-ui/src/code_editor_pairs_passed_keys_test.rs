//! Own UI kit, stage 6d-2a, criterion 7: the pair keys and Backspace and Delete at the text's ends and inside a pair
//! reach the view around our code editor exactly when they reached it around gpui-component's, editable and
//! read-only (a palette or dialog around an editor counts on Backspace at the start reaching it).

use super::code_editor_harness::{Engine, Spec, open, passed, watch};
use super::code_editor_steps::{Step, run_step};
use super::text_area_harness::{to_end, to_start};
use gpui::TestAppContext;

const KEYS: [&str; 4] = ["backspace", "delete", "alt-backspace", "alt-delete"];

/// From the start, the end, and between `(` and `)`: whether each key reached the parent.
fn reached(
    cx: &mut TestAppContext,
    engine: Engine,
    read_only: bool,
) -> Vec<(String, String, bool)> {
    watch(cx, &KEYS);
    let mut out = Vec::new();
    for (place, moves) in [
        ("start", to_start().to_owned()),
        ("end", to_end().to_owned()),
        ("pair", "home right".to_owned()),
    ] {
        for key in KEYS {
            let mut spec = Spec::new(engine, "()");
            spec.read_only = read_only;
            let (view, vcx) = open(cx, spec);
            run_step(&view, vcx, &Step::Keys(moves.clone()));
            passed(&view, vcx);
            vcx.simulate_keystrokes(key);
            vcx.run_until_parked();
            out.push((place.to_owned(), key.to_owned(), passed(&view, vcx) > 0));
        }
    }
    out
}

#[gpui::test]
fn editable_editor_passes_the_same_keys(cx: &mut TestAppContext) {
    let theirs = reached(cx, Engine::Theirs, false);
    crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"))
        .check("theirs", format!("{theirs:?}"));
    assert_eq!(reached(cx, Engine::Ours, false), theirs);
}

#[gpui::test]
fn read_only_editor_passes_the_same_keys(cx: &mut TestAppContext) {
    let theirs = reached(cx, Engine::Theirs, true);
    crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"))
        .check("theirs", format!("{theirs:?}"));
    assert_eq!(reached(cx, Engine::Ours, true), theirs);
}
