//! Own UI kit, stage 6d-2b-1, criterion 9 (a guard, green before the change): extra cursors are the code editor's
//! alone. In a one-line field and a text area (the composer's kind) the add-cursor keys reach the parent, an
//! Alt-click is a plain click and an Alt-Shift drag a plain drag.

use super::code_editor_cursor_steps::add_key;
use crate::{self as ui, TextField, TextInput};
use gpui::{
    AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _, IntoElement,
    KeyBinding, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, point,
    px,
};
use std::{cell::Cell, rc::Rc};

gpui::actions!(text_input_cursors_off_test, [Passed]);

struct Host {
    input: Entity<TextInput>,
    passed: Rc<Cell<usize>>,
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(14.));
        let passed = self.passed.clone();
        div()
            .key_context("OffParent")
            .on_action(move |_: &Passed, _, _| passed.set(passed.get() + 1))
            .size_full()
            .child(div().w(px(300.)).child(TextField::new(&self.input)))
    }
}

fn open(cx: &mut TestAppContext, area: bool) -> (Entity<Host>, &mut VisualTestContext) {
    ui::button_test::setup(cx);
    let keys: Vec<KeyBinding> = [add_key("up"), add_key("down")]
        .into_iter()
        .map(|k| KeyBinding::new(Box::leak(k.into_boxed_str()), Passed, Some("OffParent")))
        .collect();
    cx.update(|cx| cx.bind_keys(keys));
    let made: Rc<Cell<Option<Entity<Host>>>> = Rc::default();
    let out = made.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let input = cx.new(|cx| {
            let i = TextInput::new(window, cx);
            if area { i.auto_grow(3, 6) } else { i }
        });
        input.update(cx, |i, cx| {
            i.set_value(
                if area {
                    "one two\nthree four\nfive"
                } else {
                    "one two three"
                },
                window,
                cx,
            )
        });
        let view = cx.new(|_| Host {
            input,
            passed: Rc::default(),
        });
        out.set(Some(view.clone()));
        ui::window_root(view.into(), window, cx)
    });
    let view = made.take().expect("made with the window");
    vcx.run_until_parked();
    let focus = view.read_with(vcx, |h, cx| h.input.focus_handle(cx));
    vcx.update(|window, cx| window.focus(&focus, cx));
    vcx.run_until_parked();
    (view, vcx)
}

fn press(vcx: &mut VisualTestContext, x: f32, x2: f32, mods: Modifiers) {
    let (a, b) = (point(px(x), px(12.)), point(px(x2), px(12.)));
    vcx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: a,
        modifiers: mods,
        click_count: 1,
        first_mouse: false,
    });
    vcx.simulate_event(MouseMoveEvent {
        position: b,
        pressed_button: Some(MouseButton::Left),
        modifiers: mods,
    });
    vcx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position: b,
        modifiers: mods,
        click_count: 1,
    });
    vcx.run_until_parked();
}

#[gpui::test]
fn add_keys_pass_and_alt_presses_are_plain(cx: &mut TestAppContext) {
    for area in [false, true] {
        let (view, vcx) = open(cx, area);
        for k in [add_key("up"), add_key("down")] {
            vcx.simulate_keystrokes(&k);
        }
        assert_eq!(view.read_with(vcx, |h, _| h.passed.get()), 2, "area {area}");
        let sel = |vcx: &mut VisualTestContext| {
            view.read_with(vcx, |h, cx| h.input.read(cx).selected_range())
        };
        // Each press with Alt held selects what the same press without Alt does.
        for shift in [false, true] {
            let plain = Modifiers {
                shift,
                ..Modifiers::default()
            };
            let alt = Modifiers { alt: true, ..plain };
            for (x, x2) in [(30., 30.), (20., 60.)] {
                press(vcx, 5., 5., Modifiers::default());
                press(vcx, x, x2, plain);
                let want = sel(vcx);
                press(vcx, 5., 5., Modifiers::default());
                press(vcx, x, x2, alt);
                assert_eq!(sel(vcx), want, "shift {shift}, area {area}");
            }
        }
    }
}
