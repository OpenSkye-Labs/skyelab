//! Own UI kit, stage 6c-1 (.agent/plans/2026-11-29-own-ui-kit-composer-6c1.md), criterion 5: next to a chip, or with
//! one selected, the keys a multi-line field leaves to what is around it are the ones gpui-base's field left.

use super::text_area_harness::watch;
use super::text_area_tokens_harness::{Engine, Spec, open, passed, select};
use gpui::TestAppContext;
use std::ops::Range;

fn keys() -> Vec<String> {
    let cmd = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    let plain = "escape enter shift-enter up down shift-up shift-down pageup pagedown left right home end \
                 shift-left shift-right backspace delete tab shift-tab f5";
    let with_cmd = "a c x v z f enter up down left right backspace shift-f [ ] . home end";
    plain
        .split_whitespace()
        .map(str::to_owned)
        .chain(with_cmd.split_whitespace().map(|k| format!("{cmd}-{k}")))
        .collect()
}

const TEXT: &str = "see @src/main.rs now\nsecond";

/// Which of `keys()` reach the parent, pressed one at a time in a fresh field with the selection at `at`.
fn reaching(cx: &mut TestAppContext, engine: Engine, at: Range<usize>) -> Vec<String> {
    let keys = keys();
    let names: Vec<&str> = keys.iter().map(String::as_str).collect();
    watch(cx, &names);
    let mut out = Vec::new();
    for key in &keys {
        let (view, vcx) = open(cx, Spec::new(engine, TEXT, &[(4, 16)]));
        select(&view, vcx, at.clone());
        passed(&view, vcx);
        vcx.simulate_keystrokes(key);
        if passed(&view, vcx) > 0 {
            out.push(key.clone());
        }
    }
    out
}

#[gpui::test]
fn the_keys_left_to_the_parent_next_to_a_chip_are_theirs(cx: &mut TestAppContext) {
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for at in [4..4, 16..16, 4..16] {
        let theirs = reaching(cx, Engine::Theirs, at.clone());
        let ours = reaching(cx, Engine::Ours, at.clone());
        assert!(
            theirs.iter().any(|k| k == "escape"),
            "the probe sees passed keys"
        );
        assert_eq!(ours, theirs, "selection {at:?}");
        record.check(format!("selection {at:?}"), format!("{theirs:?}"));
    }
    record.finish();
}
