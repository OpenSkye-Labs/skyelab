//! Own UI kit, stage 6d-2b-1, review proof: Home over several cursors, the primary on a soft-wrapped row outside the
//! rows the last frame built: gpui-base's `start_of_line_at` reads the whole wrap map, so it goes to that row's start.

use super::code_editor_cursor_steps::add_key;
use super::code_editor_harness::Engine;
use super::code_editor_steps::{self, Step, spec};
use gpui::TestAppContext;

#[gpui::test]
fn home_off_the_built_rows_goes_to_the_wrapped_rows_start(cx: &mut TestAppContext) {
    let text: String = (0..24)
        .map(|i| format!("let value_{i:02} = alpha + beta + gamma;\n"))
        .collect();
    let mut s = spec("rs", &text);
    s.width = 180.;
    s.height = 160.;
    let mut steps = vec![
        Step::Line(0),
        Step::Keys("right".into()),
        Step::Keys("down".into()),
    ];
    steps.extend((0..30).map(|_| Step::Keys(add_key("down"))));
    steps.push(Step::Keys("home".into()));
    let theirs = code_editor_steps::run(cx, s.clone(), Engine::Theirs, &steps, &[]);
    crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"))
        .check("theirs", format!("{theirs:?}"));
    let ours = code_editor_steps::run(cx, s, Engine::Ours, &steps, &[]);
    let last = steps.len() - 1;
    assert_eq!(
        ours[last - 1].1,
        theirs[last - 1].1,
        "sanity: the primary before Home"
    );
    assert_ne!(
        theirs[last].1,
        (0, 0),
        "sanity: theirs goes to the wrapped row's start"
    );
    assert_eq!(
        ours[last].1, theirs[last].1,
        "the primary after Home (off the built rows, on a wrapped row)"
    );
}
