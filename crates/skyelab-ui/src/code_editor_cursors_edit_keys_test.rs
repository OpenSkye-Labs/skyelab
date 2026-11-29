//! Own UI kit, stage 6d-2b-2, criterion 8: with several cursors the edit keys reach the view around our code editor
//! exactly when they reach it around gpui-component's, editable and read-only (Backspace at the text's start stays
//! with several carets; read-only, Enter and Tab pass on).

use super::code_editor_cursor_steps::{Act, add_key, carets, keys, run_act, step};
use super::code_editor_harness::{Engine, Spec, cmd, open, passed, watch};
use super::code_editor_steps::{Step, spec};
use gpui::TestAppContext;

const TEXT: &str = "fn a() {\n    one();\n}\nend";

fn passed_after(
    cx: &mut TestAppContext,
    s: &Spec,
    engine: Engine,
    acts: &[Act],
    key: &str,
) -> bool {
    let mut s = s.clone();
    s.engine = engine;
    watch(cx, &[key]);
    let (view, vcx) = open(cx, s);
    for a in acts {
        run_act(&view, vcx, a);
    }
    passed(&view, vcx);
    vcx.simulate_keystrokes(key);
    vcx.run_until_parked();
    passed(&view, vcx) > 0
}

#[gpui::test]
fn edit_keys_pass_as_theirs_with_several_cursors(cx: &mut TestAppContext) {
    let at_start = carets(0, 0, 1);
    let at_end = vec![step(Step::Line(3)), keys("end"), keys(add_key("up"))];
    let middle = carets(1, 4, 1);
    let undo = cmd("z");
    let cut = cmd("x");
    let paste = cmd("v");
    let cases: Vec<(&Vec<Act>, &str)> = vec![
        (&at_start, "backspace"),
        (&at_end, "delete"),
        (&middle, "enter"),
        (&middle, "shift-enter"),
        (&middle, "tab"),
        (&middle, "shift-tab"),
        (&middle, cut.as_str()),
        (&middle, paste.as_str()),
        (&middle, undo.as_str()),
    ];
    for read_only in [false, true] {
        let mut s = spec("rs", TEXT);
        s.read_only = read_only;
        for (acts, key) in &cases {
            cx.write_to_clipboard(gpui::ClipboardItem::new_string(String::new()));
            let ours = passed_after(cx, &s, Engine::Ours, acts, key);
            let theirs = passed_after(cx, &s, Engine::Theirs, acts, key);
            crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"))
                .check("theirs", format!("{theirs:?}"));
            assert_eq!(ours, theirs, "{key} after {acts:?}, read-only {read_only}");
        }
    }
}
