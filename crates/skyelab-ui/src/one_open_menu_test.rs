//! Opening any menu or popover closes whichever one was open (#253: Saved views stayed open under Projects).

use crate::test_support::snapshots;
use crate::{self as ui, Button, ContextMenuExt as _, Popover};
use gpui::{
    AppContext as _, Context, FocusHandle, InteractiveElement as _, IntoElement, Modifiers,
    MouseButton, ParentElement as _, Pixels, Point, Render, Role, Styled as _, TestAppContext,
    VisualTestContext, Window, div, point, px,
};

gpui::actions!(one_open_menu_test, [Act]);

struct Harness {
    focus: FocusHandle,
}

impl Render for Harness {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("area")
            .track_focus(&self.focus)
            .size_full()
            .p_4()
            .flex()
            .gap_4()
            .child(
                Button::new("views")
                    .label("Views")
                    .dropdown_menu(|m, _, _| m.menu("Views item", Box::new(Act))),
            )
            .child(
                Button::new("projects")
                    .label("Projects")
                    .dropdown_menu(|m, _, _| m.menu("Projects item", Box::new(Act))),
            )
            .child(
                Popover::new("pop")
                    .trigger(|_| Button::new("pop-trigger").label("Pop"))
                    .content(|_, _| Button::new("inside").label("Inside").on_click(|_, _, _| {})),
            )
            .context_menu(|m, _, _| m.menu("Context item", Box::new(Act)))
    }
}

fn window(cx: &mut TestAppContext) -> &mut VisualTestContext {
    ui::button_test::setup(cx);
    let focus = cx.update(|cx| cx.focus_handle());
    let content = cx.update(|cx| {
        let focus = focus.clone();
        cx.new(|_| Harness { focus })
    });
    let (_, vcx) =
        cx.add_window_view(move |window, cx| ui::window_root(content.clone().into(), window, cx));
    vcx.update(|window, cx| focus.focus(window, cx));
    draw(vcx);
    vcx
}

fn draw(vcx: &mut VisualTestContext) {
    vcx.run_until_parked();
    vcx.update(|window, cx| {
        window.draw(cx).clear(cx);
        window.draw(cx).clear(cx);
    });
}

/// The labels of every visible menu item and popover button that only an open popup draws.
fn open_popups(vcx: &mut VisualTestContext) -> Vec<String> {
    let mut shown: Vec<String> = vcx
        .update(|window, _| snapshots(window))
        .into_iter()
        .filter(|s| s.visible() && (s.role() == Some(Role::MenuItem) || s.label() == Some("Inside")))
        .filter_map(|s| s.label().map(str::to_owned))
        .collect();
    shown.sort();
    shown
}

fn at(vcx: &mut VisualTestContext, label: &str) -> Point<Pixels> {
    vcx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some(label) && s.visible())
        .unwrap_or_else(|| panic!("{label} drawn"))
        .bounds()
        .center()
}

fn click(vcx: &mut VisualTestContext, label: &str) {
    let p = at(vcx, label);
    vcx.simulate_mouse_move(p, None, Modifiers::none());
    vcx.simulate_click(p, Modifiers::none());
    draw(vcx);
}

fn right_click(vcx: &mut VisualTestContext, p: Point<Pixels>) {
    vcx.simulate_mouse_move(p, None, Modifiers::none());
    vcx.simulate_mouse_down(p, MouseButton::Right, Modifiers::none());
    vcx.simulate_mouse_up(p, MouseButton::Right, Modifiers::none());
    draw(vcx);
}

#[gpui::test]
fn opening_a_dropdown_menu_closes_the_open_one(cx: &mut TestAppContext) {
    let vcx = window(cx);
    click(vcx, "Views");
    assert_eq!(open_popups(vcx), ["Views item"]);
    click(vcx, "Projects");
    assert_eq!(open_popups(vcx), ["Projects item"], "Views closed");
    click(vcx, "Pop");
    assert_eq!(open_popups(vcx), ["Inside"], "Projects closed");
    click(vcx, "Views");
    assert_eq!(open_popups(vcx), ["Views item"], "the popover closed");
}

#[gpui::test]
fn a_context_menu_and_a_dropdown_never_stack(cx: &mut TestAppContext) {
    let vcx = window(cx);
    click(vcx, "Views");
    right_click(vcx, point(px(300.), px(300.)));
    assert_eq!(open_popups(vcx), ["Context item"], "the dropdown closed");
    click(vcx, "Projects");
    assert_eq!(open_popups(vcx), ["Projects item"], "the context menu closed");
}

/// The live repro: an accessibility press (VoiceOver, AXPress) on a second trigger never passes a press outside the
/// first menu, so only the shared record closes it.
#[gpui::test]
fn an_accessibility_press_on_another_trigger_closes_the_open_menu(cx: &mut TestAppContext) {
    let vcx = window(cx);
    let mut triggers = Vec::new();
    for _ in 0..3 {
        vcx.simulate_keystrokes("tab");
        draw(vcx);
        triggers.push(vcx.update(|window, cx| window.focused(cx)).expect("Tab focuses a trigger"));
    }
    let press = |vcx: &mut VisualTestContext, i: usize| {
        let t = triggers[i].clone();
        vcx.update(|window, cx| t.dispatch_action(&ui::button::A11yPress, window, cx));
        draw(vcx);
    };
    press(vcx, 0);
    assert_eq!(open_popups(vcx), ["Views item"]);
    press(vcx, 1);
    assert_eq!(open_popups(vcx), ["Projects item"], "Views closed");
    press(vcx, 0);
    assert_eq!(open_popups(vcx), ["Views item"], "Projects closed");
}

/// A menu opened from inside an open popover (a field's menu in a picker) keeps the popover.
#[gpui::test]
fn a_menu_opened_inside_a_popover_keeps_it(cx: &mut TestAppContext) {
    let vcx = window(cx);
    click(vcx, "Pop");
    let inside = at(vcx, "Inside");
    vcx.update(|window, cx| {
        window.dispatch_event(
            gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent {
                position: inside,
                pressed_button: None,
                modifiers: Modifiers::none(),
            }),
            cx,
        );
        let _ = ui::PopupMenu::build(window, cx, |m, _, _| m.menu("Field item", Box::new(Act)));
    });
    draw(vcx);
    assert!(open_popups(vcx).contains(&"Inside".to_owned()), "the popover stays open");
}

/// A menu opened by key (Shift-F10 on a row) is placed by its opener, not by the pointer: with the pointer resting on
/// an open popover, a keyboard menu for a row elsewhere still closes that popover.
#[gpui::test]
fn a_keyboard_menu_elsewhere_closes_a_popover_under_the_pointer(cx: &mut TestAppContext) {
    let vcx = window(cx);
    click(vcx, "Pop");
    let inside = at(vcx, "Inside");
    vcx.simulate_mouse_move(inside, None, Modifiers::none());
    vcx.update(|window, cx| {
        let _ = ui::PopupMenu::build_at(point(px(300.), px(300.)), window, cx, |m, _, _| {
            m.menu("Row item", Box::new(Act))
        });
    });
    draw(vcx);
    assert!(!open_popups(vcx).contains(&"Inside".to_owned()), "the popover closed");
}
