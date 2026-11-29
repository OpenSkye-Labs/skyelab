//! Own UI kit, stage 6b, criterion 2: Enter in a multi-line field. A plain Enter adds a line and stays in the
//! field; Shift-Enter adds a line; Cmd/Ctrl-Enter adds nothing and goes on to the parent. With `submit_on_enter`, a
//! plain Enter is a submit too: nothing typed, the parent sees it, and the keystroke is never typed as a new line
//! afterwards, even when nothing above the field handles it.

use super::TextInputEvent::{Change, PressEnter};
use super::text_area_harness::{Engine, Spec, cmd, events, open, ours, passed, value, watch};
use gpui::TestAppContext;

#[gpui::test]
fn enter_adds_a_line_and_stays_in_the_field(cx: &mut TestAppContext) {
    watch(cx, &["enter", "shift-enter", &cmd("enter")]);
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, ""));
    vcx.simulate_keystrokes("a enter b");
    assert_eq!(value(&view, vcx), "a\nb");
    let input = ours(&view, vcx);
    assert_eq!(input.read_with(vcx, |i, _| i.cursor()), 3);
    assert_eq!(
        events(&view, vcx),
        [
            Change,
            Change,
            PressEnter {
                secondary: false,
                shift: false
            },
            Change
        ]
    );
    assert_eq!(passed(&view, vcx), 0, "a new-line Enter is the field's");

    vcx.simulate_keystrokes("shift-enter");
    assert_eq!(value(&view, vcx), "a\nb\n");
    assert_eq!(
        events(&view, vcx),
        [
            Change,
            PressEnter {
                secondary: false,
                shift: true
            }
        ]
    );
    assert_eq!(passed(&view, vcx), 0);

    vcx.simulate_keystrokes(&cmd("enter"));
    assert_eq!(value(&view, vcx), "a\nb\n", "Cmd/Ctrl-Enter types nothing");
    assert_eq!(
        events(&view, vcx),
        [PressEnter {
            secondary: true,
            shift: false
        }]
    );
    assert_eq!(passed(&view, vcx), 1, "Cmd/Ctrl-Enter reaches the parent");
}

#[gpui::test]
fn a_submitting_enter_types_nothing_and_reaches_the_parent(cx: &mut TestAppContext) {
    watch(cx, &["enter"]);
    let mut spec = Spec::new(Engine::Ours, "hi");
    spec.submit = true;
    let (view, vcx) = open(cx, spec);
    vcx.simulate_keystrokes("enter");
    assert_eq!(value(&view, vcx), "hi");
    assert_eq!(
        events(&view, vcx),
        [PressEnter {
            secondary: false,
            shift: false
        }]
    );
    assert_eq!(passed(&view, vcx), 1);

    vcx.simulate_keystrokes("shift-enter");
    assert_eq!(value(&view, vcx), "hi\n", "Shift-Enter still adds a line");
    events(&view, vcx);

    let input = ours(&view, vcx);
    input.update(vcx, |i, cx| i.set_submit_on_enter(false, cx));
    vcx.simulate_keystrokes("enter");
    assert_eq!(value(&view, vcx), "hi\n\n", "back to a new line");
    assert_eq!(passed(&view, vcx), 0);
}

#[gpui::test]
fn a_submitting_enter_nobody_handles_is_not_typed(cx: &mut TestAppContext) {
    // No parent binding: the propagated Enter falls through to text input, which must not add a line.
    let mut spec = Spec::new(Engine::Ours, "hi");
    spec.submit = true;
    let (view, vcx) = open(cx, spec);
    vcx.simulate_keystrokes("enter");
    assert_eq!(value(&view, vcx), "hi");
    vcx.simulate_keystrokes(&cmd("enter"));
    assert_eq!(value(&view, vcx), "hi");
    vcx.simulate_keystrokes("x");
    assert_eq!(value(&view, vcx), "hix", "the next key types as usual");
}

#[gpui::test]
fn enter_commits_an_open_composition_before_it_submits(cx: &mut TestAppContext) {
    use gpui::EntityInputHandler as _;
    watch(cx, &["enter"]);
    let mut spec = Spec::new(Engine::Ours, "");
    spec.submit = true;
    let (view, vcx) = open(cx, spec);
    let input = ours(&view, vcx);
    vcx.update(|window, cx| {
        input.update(cx, |i, cx| {
            i.replace_and_mark_text_in_range(None, "か", None, window, cx)
        })
    });
    events(&view, vcx);
    vcx.simulate_keystrokes("enter");
    assert_eq!(value(&view, vcx), "か", "the composed text stays");
    let marked = vcx.update(|window, cx| input.update(cx, |i, cx| i.marked_text_range(window, cx)));
    assert_eq!(marked, None, "Enter committed the composition");
    assert!(
        !events(&view, vcx)
            .iter()
            .any(|e| matches!(e, PressEnter { .. })),
        "no submit mid composition"
    );
    assert_eq!(passed(&view, vcx), 0);
    vcx.simulate_keystrokes("enter");
    assert_eq!(passed(&view, vcx), 1, "the next Enter submits");
    assert_eq!(value(&view, vcx), "か");
}

#[gpui::test]
fn pasted_carriage_returns_become_line_breaks(cx: &mut TestAppContext) {
    // gpui-component's text areas kept a pasted `\r`; ours keeps it out of commit messages and PR bodies.
    let (view, vcx) = open(cx, Spec::new(Engine::Ours, ""));
    vcx.write_to_clipboard(gpui::ClipboardItem::new_string("a\r\nb\rc\td".into()));
    vcx.simulate_keystrokes(&cmd("v"));
    assert_eq!(value(&view, vcx), "a\nb\nc\td");
}
