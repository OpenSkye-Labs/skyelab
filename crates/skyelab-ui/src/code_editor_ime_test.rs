//! Own UI kit, stage 6d-1, criterion 9: the platform's input method works in our code editor as in gpui-component's,
//! far down a long file where only the rows around the view are built: the marked text, the value after the commit,
//! and the box the candidate window is placed at are theirs (to half a pixel).

use super::code_editor_harness::{
    Engine, Field, Host, Spec, bounds_of, code_lines, go_to_line, open, value,
};
use gpui::{Entity, EntityInputHandler as _, TestAppContext, VisualTestContext};
use std::ops::Range;

fn input_method(
    view: &Entity<Host>,
    vcx: &mut VisualTestContext,
    step: impl Fn(&mut dyn FnMut(Option<Range<usize>>, &str, bool)),
) {
    let field = view.read_with(vcx, |h, _| match &h.field {
        Field::Ours(i) => Field::Ours(i.clone()),
    });
    vcx.update(|window, cx| {
        let mut call = |range: Option<Range<usize>>, text: &str, marked: bool| match &field {
            Field::Ours(i) => i.update(cx, |i, cx| match marked {
                true => i.replace_and_mark_text_in_range(range, text, None, window, cx),
                false => i.replace_text_in_range(range, text, window, cx),
            }),
        };
        step(&mut call);
    });
    vcx.run_until_parked();
}

fn marked(view: &Entity<Host>, vcx: &mut VisualTestContext) -> Option<Range<usize>> {
    let field = view.read_with(vcx, |h, _| match &h.field {
        Field::Ours(i) => Field::Ours(i.clone()),
    });
    vcx.update(|window, cx| match field {
        Field::Ours(i) => i.update(cx, |i, cx| i.marked_text_range(window, cx)),
    })
}

/// (marked range, its box) mid-composition, then the value after the commit.
type Seen = (
    Option<Range<usize>>,
    Option<gpui::Bounds<gpui::Pixels>>,
    String,
);

fn run(cx: &mut TestAppContext, engine: Engine) -> Seen {
    let (view, vcx) = open(cx, Spec::new(engine, &code_lines(2000)));
    go_to_line(&view, vcx, 1500);
    input_method(&view, vcx, |call| {
        call(None, "n", true);
        call(None, "ni", true);
    });
    let range = marked(&view, vcx);
    let place = range.clone().and_then(|r| bounds_of(&view, vcx, r));
    input_method(&view, vcx, |call| call(None, "你", false));
    (range, place, value(&view, vcx))
}

#[gpui::test]
fn composing_on_line_1500_is_theirs(cx: &mut TestAppContext) {
    let ours = run(cx, Engine::Ours);
    assert!(ours.1.is_some(), "our box");
    // The marked range and the value exactly, the candidate box within half a pixel.
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    record.check("marked range", format!("{:?}", ours.0));
    record.check_close("box", format!("{:?}", ours.1), 0.5);
    record.check("value after the commit", &ours.2);
    record.finish();
}
