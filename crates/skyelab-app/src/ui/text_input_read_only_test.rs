//! Own UI kit, stage 6c-1 (.agent/plans/2026-11-29-own-ui-kit-composer-6c1.md), criterion 7: a read-only field (the
//! composer while dictating) refuses every edit the user or the platform makes, keeps the caret, selection and copy,
//! still reports Enter and Cmd/Ctrl-Enter, and takes the program's own edits. Read-only is read from the field's
//! builder each frame, so it can't be undone by a render.

use super::TextInputEvent::PressEnter;
use super::text_area_harness::{cmd, redo, to_end};
use super::text_area_tokens_harness::{Engine, Spec, events, open, ours, selection, value};
use gpui::{
    ClipboardItem, Element as _, EntityInputHandler as _, Modifiers, MouseButton, MouseDownEvent,
    MouseUpEvent, TestAppContext, VisualTestContext, accesskit, point, px,
};

fn read_only(cx: &mut TestAppContext) -> (gpui::Entity<super::text_area_tokens_harness::Area>, &mut VisualTestContext) {
    let mut spec = Spec::new(Engine::Ours, "hello", &[]);
    spec.read_only = true;
    open(cx, spec)
}

fn right_click(vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    let b = vcx.debug_bounds("area-field").expect("drawn");
    let at = point(b.left() + px(12.), b.top() + px(10.));
    for down in [true, false] {
        if down {
            vcx.simulate_event(MouseDownEvent {
                button: MouseButton::Right,
                position: at,
                modifiers: Modifiers::none(),
                click_count: 1,
                first_mouse: false,
            });
        } else {
            vcx.simulate_event(MouseUpEvent {
                button: MouseButton::Right,
                position: at,
                modifiers: Modifiers::none(),
                click_count: 1,
            });
        }
    }
    vcx.run_until_parked();
}

#[gpui::test]
fn the_user_cannot_edit_a_read_only_field(cx: &mut TestAppContext) {
    let (view, vcx) = read_only(cx);
    let input = ours(&view, vcx);
    vcx.write_to_clipboard(ClipboardItem::new_string("P".into()));
    for keys in [
        "x".to_owned(),
        "backspace".into(),
        format!("{} delete", super::text_area_harness::to_start()),
        cmd("v"),
        format!("{} {}", cmd("a"), cmd("x")),
        cmd("z"),
        redo().to_owned(),
    ] {
        vcx.simulate_keystrokes(&keys);
        assert_eq!(value(&view, vcx), "hello", "after {keys}");
    }
    // Every row of the right-click menu, with the text selected.
    for downs in 0..4 {
        vcx.simulate_keystrokes(&cmd("a"));
        right_click(vcx);
        vcx.simulate_keystrokes(&format!("{}enter", "down ".repeat(downs)));
        vcx.run_until_parked();
        assert_eq!(value(&view, vcx), "hello", "menu row {downs}");
    }
    input.update_in(vcx, |i, window, cx| i.replace_text_in_range(None, "IME", window, cx));
    input.update_in(vcx, |i, window, cx| {
        i.replace_and_mark_text_in_range(None, "か", None, window, cx)
    });
    assert_eq!(value(&view, vcx), "hello", "no composition starts");
    input.update_in(vcx, |i, window, cx| i.accessibility_set_value("a11y", window, cx));
    assert_eq!(value(&view, vcx), "hello", "platform and accessibility edits");
    assert!(
        !events(&view, vcx).contains(&super::TextInputEvent::Change),
        "no Change"
    );
    let node = input.update_in(vcx, |i, window, cx| {
        let el = i.element(window, cx);
        let mut node = accesskit::Node::new(el.a11y_role().expect("a role"));
        el.write_a11y_info(&mut node);
        node
    });
    assert!(!node.supports_action(accesskit::Action::SetValue));
}

#[gpui::test]
fn a_read_only_field_still_moves_selects_copies_and_reports_enter(cx: &mut TestAppContext) {
    let (view, vcx) = read_only(cx);
    let input = ours(&view, vcx);
    vcx.simulate_keystrokes("left");
    assert_eq!(selection(&view, vcx), (4, 4));
    vcx.simulate_keystrokes("shift-left");
    assert_eq!(selection(&view, vcx), (4, 3));
    vcx.simulate_keystrokes(&format!("{} {}", cmd("a"), cmd("c")));
    let copied = vcx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(copied.as_deref(), Some("hello"));
    vcx.simulate_keystrokes(to_end());
    vcx.run_until_parked();
    assert!(input.read_with(vcx, |i, _| i.caret_bounds().is_some()), "the caret is drawn");

    events(&view, vcx);
    vcx.simulate_keystrokes(&format!("enter {}", cmd("enter")));
    assert_eq!(value(&view, vcx), "hello");
    assert_eq!(
        events(&view, vcx),
        [
            PressEnter {
                secondary: false,
                shift: false
            },
            PressEnter {
                secondary: true,
                shift: false
            }
        ]
    );
}

#[gpui::test]
fn the_program_still_edits_and_read_only_follows_the_builder(cx: &mut TestAppContext) {
    let (view, vcx) = read_only(cx);
    let input = ours(&view, vcx);
    input.update_in(vcx, |i, window, cx| i.set_value("set", window, cx));
    assert_eq!(value(&view, vcx), "set");
    input.update_in(vcx, |i, window, cx| i.replace("!", window, cx));
    assert_eq!(value(&view, vcx), "set!");

    view.update(vcx, |a, cx| {
        a.spec.read_only = false;
        cx.notify();
    });
    vcx.run_until_parked();
    vcx.simulate_keystrokes("x");
    assert_eq!(value(&view, vcx), "set!x", "editable again the next frame");
}

#[gpui::test]
fn read_only_looks_like_editable(cx: &mut TestAppContext) {
    let look = |cx: &mut TestAppContext, read_only: bool| {
        let mut spec = Spec::new(Engine::Ours, "hello world", &[]);
        spec.read_only = read_only;
        let (view, vcx) = open(cx, spec);
        let input = ours(&view, vcx);
        vcx.run_until_parked();
        let b = vcx.debug_bounds("area-field").expect("drawn");
        let text = input.read_with(vcx, |i, cx| (i.text_bounds(), i.drawn_color(cx)));
        let _ = view;
        (b, text)
    };
    assert_eq!(look(cx, true), look(cx, false));
}

#[gpui::test]
fn a_read_only_field_takes_clicks_drags_and_the_programs_content(cx: &mut TestAppContext) {
    let (view, vcx) = read_only(cx);
    let input = ours(&view, vcx);
    vcx.run_until_parked();
    let origin = input.read_with(vcx, |i, _| i.text_bounds().expect("drawn").origin);
    let at = |x: f32| point(origin.x + px(x), origin.y + px(8.));
    vcx.simulate_click(at(1.), Modifiers::none());
    assert_eq!(selection(&view, vcx), (0, 0), "a click puts the caret");
    vcx.simulate_mouse_down(at(1.), MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_move(at(200.), Some(MouseButton::Left), Modifiers::none());
    vcx.simulate_mouse_up(at(200.), MouseButton::Left, Modifiers::none());
    assert_eq!(selection(&view, vcx), (0, 5), "a drag selects");
    let content = crate::ui::TextContent::new("@a b")
        .with_token(0..2, crate::ui::Token::new("@a"))
        .expect("valid");
    input.update_in(vcx, |i, window, cx| i.set_content(content, window, cx));
    assert_eq!(value(&view, vcx), "@a b");
    assert_eq!(input.read_with(vcx, |i, _| i.tokens().len()), 1);
}
