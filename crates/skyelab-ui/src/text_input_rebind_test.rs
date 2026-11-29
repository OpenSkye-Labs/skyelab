//! Own UI kit, stage 6c-1 (.agent/plans/2026-11-29-own-ui-kit-composer-6c1.md), criterion 9: a text input moves to
//! another window with its text, chips, selection and undo history (the composer when its thread moves to a side
//! chat or its owner window closes). The move runs after the old window is gone, as `thread_window::attach` does.

use super::text_area_harness::redo;
use super::text_area_harness::cmd;
use crate::{self as ui, TextContent, TextField, TextInput, TextInputEvent, Token};
use gpui::{
    AppContext as _, Context, Entity, Focusable as _, IntoElement, ParentElement as _, Render,
    Styled as _, Subscription, TestAppContext, Window, div, px,
};
use std::{cell::RefCell, rc::Rc};

struct Host {
    input: Entity<TextInput>,
    _sub: Subscription,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        div().w(px(300.)).child(TextField::new(&self.input).accessibility_label("Prompt"))
    }
}

fn host(
    input: Entity<TextInput>,
    log: Rc<RefCell<Vec<TextInputEvent>>>,
    window: &mut Window,
    cx: &mut Context<Host>,
) -> Host {
    let sub = cx.subscribe_in(&input, window, move |_, _, e: &TextInputEvent, _, _| {
        log.borrow_mut().push(e.clone());
    });
    Host { input, _sub: sub }
}

#[gpui::test]
fn the_input_moves_windows_with_its_history(cx: &mut TestAppContext) {
    ui::button_test::setup(cx);
    let log: Rc<RefCell<Vec<TextInputEvent>>> = Rc::default();
    let made: Rc<RefCell<Option<Entity<TextInput>>>> = Rc::default();
    let (out, first_log) = (made.clone(), log.clone());
    let (_, a) = cx.add_window_view(move |window, cx| {
        let input = cx.new(|cx| TextInput::new(window, cx).auto_grow(2, 6));
        let content = TextContent::new("@a ")
            .with_token(0..2, Token::new("@a"))
            .expect("valid");
        input.update(cx, |i, cx| i.set_content(content, window, cx));
        *out.borrow_mut() = Some(input.clone());
        host(input, first_log, window, cx)
    });
    let input = made.take().expect("made with the window");
    a.update(|window, cx| window.focus(&input.focus_handle(cx), cx));
    a.simulate_keystrokes("o n e left right t w o");
    assert_eq!(input.read_with(a, |i, _| i.value().to_string()), "@a onetwo");
    let selection = input.read_with(a, |i, _| i.selected_range());
    let tokens = input.read_with(a, |i, _| i.tokens().to_vec());

    a.update(|window, _| window.remove_window());
    a.run_until_parked();

    let (second, second_log) = (input.clone(), log.clone());
    let (_, b) = cx.add_window_view(move |window, cx| {
        second.update(cx, |i, cx| i.rebind(window, cx));
        host(second, second_log, window, cx)
    });
    b.run_until_parked();
    assert_eq!(input.read_with(b, |i, _| i.value().to_string()), "@a onetwo");
    assert_eq!(input.read_with(b, |i, _| i.selected_range()), selection);
    assert_eq!(input.read_with(b, |i, _| i.tokens().to_vec()), tokens);

    log.borrow_mut().clear();
    b.update(|window, cx| {
        window.activate_window();
        window.focus(&input.focus_handle(cx), cx);
    });
    b.run_until_parked();
    b.simulate_keystrokes(&cmd("z"));
    assert_eq!(input.read_with(b, |i, _| i.value().to_string()), "@a one");
    b.simulate_keystrokes(redo());
    assert_eq!(input.read_with(b, |i, _| i.value().to_string()), "@a onetwo");
    b.simulate_keystrokes("x");
    assert_eq!(input.read_with(b, |i, _| i.value().to_string()), "@a onetwox");
    b.update(|window, cx| window.blur(cx));
    b.run_until_parked();
    let seen = log.borrow().clone();
    assert_eq!(seen.first(), Some(&TextInputEvent::Focus), "{seen:?}");
    assert!(seen.contains(&TextInputEvent::Change), "{seen:?}");
    assert_eq!(seen.last(), Some(&TextInputEvent::Blur), "{seen:?}");
}

/// The field's right-click menu held the focus when its window closed: the next window's focus is still a Focus.
#[gpui::test]
fn a_menu_open_in_the_closed_window_doesnt_eat_the_next_focus(cx: &mut TestAppContext) {
    ui::button_test::setup(cx);
    let log: Rc<RefCell<Vec<TextInputEvent>>> = Rc::default();
    let made: Rc<RefCell<Option<Entity<TextInput>>>> = Rc::default();
    let (out, first_log) = (made.clone(), log.clone());
    let (_, a) = cx.add_window_view(move |window, cx| {
        let input = cx.new(|cx| TextInput::new(window, cx).auto_grow(2, 6));
        input.update(cx, |i, cx| i.set_value("one", window, cx));
        *out.borrow_mut() = Some(input.clone());
        host(input, first_log, window, cx)
    });
    let input = made.take().expect("made with the window");
    a.update(|window, cx| {
        window.activate_window();
        window.focus(&input.focus_handle(cx), cx);
    });
    a.run_until_parked();
    let at = input.read_with(a, |i, _| i.text_bounds().expect("drawn").origin);
    a.simulate_mouse_down(at, gpui::MouseButton::Right, gpui::Modifiers::none());
    a.simulate_mouse_up(at, gpui::MouseButton::Right, gpui::Modifiers::none());
    a.run_until_parked();
    a.update(|window, _| window.remove_window());
    a.run_until_parked();

    let (second, second_log) = (input.clone(), log.clone());
    let (_, b) = cx.add_window_view(move |window, cx| {
        second.update(cx, |i, cx| i.rebind(window, cx));
        host(second, second_log, window, cx)
    });
    log.borrow_mut().clear();
    b.update(|window, cx| {
        window.activate_window();
        window.focus(&input.focus_handle(cx), cx);
    });
    b.run_until_parked();
    assert_eq!(log.borrow().first(), Some(&TextInputEvent::Focus));
}
