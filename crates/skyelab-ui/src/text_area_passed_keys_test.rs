//! Own UI kit, stage 6b, criterion 4: the keys a multi-line field leaves to what is around it (a dialog's
//! Cmd-Enter, Tab to the next control, Escape to close, a page's own keys) are the ones gpui-component's `Textarea`
//! left, with submit-on-enter off and on, the caret at the text's start, middle and end.

use super::text_area_harness::{Engine, Spec, open, passed, to_end, to_start, watch};
use gpui::TestAppContext;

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

#[derive(Clone, Copy, Debug)]
enum At {
    Start,
    Middle,
    End,
}

/// Which of `keys()` reach the parent, pressed one at a time in a fresh field.
fn reaching(cx: &mut TestAppContext, engine: Engine, submit: bool, at: At) -> Vec<String> {
    let keys = keys();
    let names: Vec<&str> = keys.iter().map(String::as_str).collect();
    watch(cx, &names);
    let mut out = Vec::new();
    for key in &keys {
        let mut spec = Spec::new(engine, "first line\nsecond line\nthird");
        spec.submit = submit;
        let (view, vcx) = open(cx, spec);
        match at {
            At::Start => vcx.simulate_keystrokes(to_start()),
            At::Middle => vcx.simulate_keystrokes(&format!("{} down right right", to_start())),
            At::End => vcx.simulate_keystrokes(to_end()),
        }
        passed(&view, vcx);
        vcx.simulate_keystrokes(key);
        if passed(&view, vcx) > 0 {
            out.push(key.clone());
        }
    }
    out
}

#[gpui::test]
fn the_keys_left_to_the_parent_are_theirs(cx: &mut TestAppContext) {
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    for submit in [false, true] {
        for at in [At::Start, At::Middle, At::End] {
            let theirs = reaching(cx, Engine::Theirs, submit, at);
            let ours = reaching(cx, Engine::Ours, submit, at);
            assert!(
                theirs.iter().any(|k| k == "escape"),
                "the probe sees passed keys"
            );
            assert_eq!(ours, theirs, "submit {submit}, caret {at:?}");
            record.check(
                format!("submit {submit}, caret {at:?}"),
                format!("{theirs:?}"),
            );
        }
    }
    record.finish();
}
