//! Own UI kit, stage 6d-2b-1, criterion 5: Copy with several selections puts what gpui-component's code editor puts
//! on the clipboard (every selected text in text order, joined by line breaks), and with nothing selected lets the
//! key through to the window.

use super::code_editor_cursor_steps::{Act, add_above, add_below, keys, run_act, step};
use super::code_editor_harness::{Engine, cmd, open, passed, watch};
use super::code_editor_steps::{Step, spec};
use gpui::{ClipboardItem, TestAppContext};

const TEXT: &str = "alpha beta\ngamma delta\nepsilon zeta\n";

/// The clipboard after Copy, and whether the key reached the parent.
fn copy(cx: &mut TestAppContext, engine: Engine, acts: &[Act]) -> (Option<String>, usize) {
    let mut s = spec("rs", TEXT);
    s.engine = engine;
    watch(cx, &[&cmd("c")]);
    let (view, vcx) = open(cx, s);
    for a in acts {
        run_act(&view, vcx, a);
    }
    vcx.write_to_clipboard(ClipboardItem::new_string("before".into()));
    passed(&view, vcx);
    vcx.simulate_keystrokes(&cmd("c"));
    vcx.run_until_parked();
    let text = vcx.read_from_clipboard().and_then(|c| c.text());
    (text, passed(&view, vcx))
}

/// A word selected to the right: gpui-base binds alt-shift-right on macOS and Linux, ctrl-shift-right elsewhere.
fn word_select() -> &'static str {
    if cfg!(target_os = "windows") {
        "ctrl-shift-right"
    } else {
        "alt-shift-right"
    }
}

#[gpui::test]
fn copy_joins_every_selection_in_text_order(cx: &mut TestAppContext) {
    let cases: Vec<Vec<Act>> = vec![
        // Made bottom-up, so the list order is not the text order.
        vec![
            step(Step::Line(2)),
            add_above(),
            add_above(),
            keys("shift-right shift-right"),
        ],
        // Some selected, some only carets.
        vec![
            step(Step::Line(0)),
            add_below(),
            keys(word_select()),
            add_below(),
        ],
        // Selections over line breaks.
        vec![
            step(Step::Line(0)),
            keys("end"),
            add_below(),
            keys("shift-right shift-right"),
        ],
        // Nothing selected: the window's own selection copies instead.
        vec![step(Step::Line(0)), add_below(), add_below()],
    ];
    for acts in cases {
        let ours = copy(cx, Engine::Ours, &acts);
        let theirs = copy(cx, Engine::Theirs, &acts);
        crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"))
            .check("theirs", format!("{theirs:?}"));
        assert_eq!(ours, theirs, "{acts:?}");
    }
}
