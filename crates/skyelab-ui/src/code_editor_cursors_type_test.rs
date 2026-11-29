//! Own UI kit, stage 6d-2b-2, criteria 1 and 10: typing with several cursors types at each of them as in
//! gpui-component's code editor: over each selection, overlapping and touching ones merged first, no pairs or
//! skip-over, every caret after its text; an insert the platform names a range for drops the extras; and an edit at
//! more cursors than the change log holds still lays the text out right.

use super::code_editor_cursor_steps::{Act, carets, click, keys, step};
use super::code_editor_cursors::same;
use super::code_editor_harness::code_lines;
use super::code_editor_steps::{self, Step, spec};
use gpui::TestAppContext;

const TEXT: &str =
    "fn alpha(x: u32) {\n    let b = 2;\n}\nshort\nfn omega(y: u64) -> u64 {\n    y + 1\n}\n";

fn with(mut v: Vec<Act>, more: &[Act]) -> Vec<Act> {
    v.extend_from_slice(more);
    v
}

#[gpui::test]
fn typing_runs_at_every_caret_and_over_every_selection(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    same(
        cx,
        &s,
        &with(carets(0, 5, 3), &[keys("x"), keys("y z"), keys("left")]),
    );
    same(
        cx,
        &s,
        &with(
            carets(0, 5, 2),
            &[keys("shift-right shift-right"), keys("q"), keys("w")],
        ),
    );
    same(
        cx,
        &s,
        &with(
            carets(4, 6, 2),
            &[keys("shift-left shift-left shift-left"), keys("q")],
        ),
    );
    // A caret added on a selection's end stays apart until typing merges them.
    same(
        cx,
        &s,
        &[
            step(Step::Line(0)),
            keys("right right shift-right shift-right"),
            click("alt", 0, 4),
            click("alt", 1, 2),
            keys("q"),
            keys("r"),
        ],
    );
}

#[gpui::test]
fn no_pairs_with_several_cursors(cx: &mut TestAppContext) {
    let s = spec("rs", "f()\ng()\nh \"\"\n");
    same(
        cx,
        &s,
        &with(
            carets(0, 2, 1),
            &[
                step(Step::Type(")")),
                step(Step::Type("(")),
                step(Step::Type("\"")),
                keys("x"),
            ],
        ),
    );
    same(
        cx,
        &s,
        &with(
            carets(1, 1, 1),
            &[
                step(Step::Type("[")),
                step(Step::Type("'")),
                keys("backspace"),
            ],
        ),
    );
}

#[gpui::test]
fn an_insert_at_a_named_range_drops_the_extras(cx: &mut TestAppContext) {
    let s = spec("rs", TEXT);
    same(
        cx,
        &s,
        &with(carets(1, 4, 2), &[Act::Insert(0..2, "Z"), keys("x")]),
    );
}

#[gpui::test]
fn typing_on_wrapped_rows(cx: &mut TestAppContext) {
    let mut s = spec(
        "rs",
        "let first_line_is_long = alpha + beta + gamma + delta;\nnext\nlast\n",
    );
    s.width = 180.;
    same(
        cx,
        &s,
        &with(carets(0, 5, 3), &[keys("x"), keys("end"), keys("y")]),
    );
}

#[gpui::test]
fn an_edit_at_more_cursors_than_the_change_log_lays_out_right(cx: &mut TestAppContext) {
    let s = spec("rs", &code_lines(320));
    let add = super::code_editor_cursor_steps::add_key("down");
    let steps: Vec<Step> = [Step::Line(0)]
        .into_iter()
        .chain((0..300).map(|_| Step::Keys(add.clone())))
        .chain([
            Step::Keys("x".into()),
            Step::Keys("enter".into()),
            Step::Keys("escape".into()),
        ])
        .collect();
    let watched: Vec<usize> = (0..16).collect();
    code_editor_steps::same(cx, s, &steps, &watched);
}

#[gpui::test]
fn a_paste_at_several_cursors_inserts_at_most_the_cap_in_all(cx: &mut TestAppContext) {
    use super::code_editor_cursor_steps::run_act;
    use super::code_editor_harness::{Engine, cmd, open, value};
    use super::text_edit::MAX_CODE_INSERT;
    let mut s = spec("rs", "a\nb\nc\n");
    s.engine = Engine::Ours;
    let (view, vcx) = open(cx, s);
    for a in carets(0, 0, 2) {
        run_act(&view, vcx, &a);
    }
    let line = "let a = 1;\n";
    let big = line.repeat(MAX_CODE_INSERT / line.len() + 10);
    vcx.write_to_clipboard(gpui::ClipboardItem::new_string(big));
    vcx.simulate_keystrokes(&cmd("v"));
    vcx.run_until_parked();
    let added = value(&view, vcx).len() - 6;
    assert!(added <= MAX_CODE_INSERT, "{added} bytes added");
    assert!(
        added + 3 > MAX_CODE_INSERT,
        "each cursor got its share: {added} bytes added"
    );
}
