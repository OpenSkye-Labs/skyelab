//! Own UI kit, stage 6d-2b-1, criterion 8 (the interim until 6d-2b-2 edits at every cursor): an edit with several
//! cursors first drops the extras, then does exactly what it does with only the primary, and no selection is left
//! outside the text.

use super::code_editor_cursor_steps::{Act, add_below, keys, run_act, step};
use super::code_editor_harness::{Engine, cmd, open, ours, value};
use super::code_editor_steps::{Step, spec};
use gpui::{ClipboardItem, TestAppContext};

const TEXT: &str = "fn a() {\n    one(1);\n    two(2);\n}\n";

fn after(cx: &mut TestAppContext, acts: &[Act]) -> (String, Vec<(usize, usize)>) {
    let mut s = spec("rs", TEXT);
    s.engine = Engine::Ours;
    let (view, vcx) = open(cx, s);
    vcx.write_to_clipboard(ClipboardItem::new_string("pasted".into()));
    for a in acts {
        run_act(&view, vcx, a);
    }
    let all = ours(&view, vcx).read_with(vcx, |i, _| i.selections());
    (value(&view, vcx), all)
}

#[gpui::test]
fn an_edit_with_several_cursors_acts_at_the_primary_only(cx: &mut TestAppContext) {
    let alt = if cfg!(target_os = "macos") {
        "alt"
    } else {
        "ctrl"
    };
    let edits: Vec<Vec<String>> = vec![
        vec!["x".into()],
        vec!["backspace".into()],
        vec!["delete".into()],
        vec![format!("{alt}-backspace")],
        vec![format!("{alt}-delete")],
        vec![cmd("backspace")],
        vec!["enter".into()],
        vec!["tab".into()],
        vec!["shift-tab".into()],
        vec![cmd("]")],
        vec![cmd("[")],
        vec!["shift-right".into(), cmd("x")],
        vec![cmd("v")],
        vec!["x".into(), cmd("z")],
        vec!["x".into(), cmd("z"), cmd("shift-z")],
        // Edits that change nothing drop the extras too: nothing to undo or redo.
        vec![cmd("z")],
        vec![cmd("shift-z")],
    ];
    // Line 0 has no indent, so Shift-Tab there changes nothing.
    let cases = edits
        .into_iter()
        .map(|e| (1, e))
        .chain([(0, vec!["shift-tab".to_owned()])]);
    for (line, edit) in cases {
        let start = [step(Step::Line(line)), keys("right right right right right")];
        let mut several = start.to_vec();
        several.extend([add_below(), add_below()]);
        several.extend(edit.iter().map(|k| keys(k.as_str())));
        let mut one = start.to_vec();
        one.extend(edit.iter().map(|k| keys(k.as_str())));
        let (text, all) = after(cx, &several);
        assert_eq!((text.clone(), all.clone()), after(cx, &one), "{edit:?}");
        assert_eq!(all.len(), 1, "one selection left after {edit:?}");
        assert!(all.iter().all(|&(a, h)| a.max(h) <= text.len()), "{edit:?}");
    }
}
