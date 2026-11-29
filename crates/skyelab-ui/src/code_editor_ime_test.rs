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
        Field::Theirs(s) => Field::Theirs(s.clone()),
    });
    vcx.update(|window, cx| {
        let mut call = |range: Option<Range<usize>>, text: &str, marked: bool| match &field {
            Field::Ours(i) => i.update(cx, |i, cx| match marked {
                true => i.replace_and_mark_text_in_range(range, text, None, window, cx),
                false => i.replace_text_in_range(range, text, window, cx),
            }),
            Field::Theirs(s) => s.update(cx, |s, cx| match marked {
                true => s.replace_and_mark_text_in_range(range, text, None, window, cx),
                false => s.replace_text_in_range(range, text, window, cx),
            }),
        };
        step(&mut call);
    });
    vcx.run_until_parked();
}

fn marked(view: &Entity<Host>, vcx: &mut VisualTestContext) -> Option<Range<usize>> {
    let field = view.read_with(vcx, |h, _| match &h.field {
        Field::Ours(i) => Field::Ours(i.clone()),
        Field::Theirs(s) => Field::Theirs(s.clone()),
    });
    vcx.update(|window, cx| match field {
        Field::Ours(i) => i.update(cx, |i, cx| i.marked_text_range(window, cx)),
        Field::Theirs(s) => s.update(cx, |s, cx| s.marked_text_range(window, cx)),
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
    let theirs = run(cx, Engine::Theirs);
    let mut record = crate::test_support::frozen::Record::for_test(env!("CARGO_MANIFEST_DIR"));
    record.check("marked range", format!("{:?}", theirs.0));
    record.check("box", format!("{:?}", theirs.1));
    record.check("value after the commit", &theirs.2);
    record.finish();
    let ours = run(cx, Engine::Ours);
    assert_eq!(ours.0, theirs.0, "marked range");
    assert_eq!(ours.2, theirs.2, "value after the commit");
    let (o, t) = (ours.1.expect("our box"), theirs.1.expect("their box"));
    let near = |a: gpui::Pixels, b: gpui::Pixels| (f32::from(a) - f32::from(b)).abs() <= 0.5;
    assert!(
        near(o.left(), t.left()) && near(o.top(), t.top()) && near(o.size.height, t.size.height),
        "ours {o:?}, theirs {t:?}"
    );
}
