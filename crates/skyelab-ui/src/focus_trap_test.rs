//! `ui::focus_trap` under our window root: the old kit's own trap cases, plus the real Tab key.

use super::FocusTrapExt as _;
use super::window_root::{Tab, TabPrev, WindowRoot};
use super::{focus_trap, test_support};
use gpui::{
    AnyView, App, AppContext as _, Context, Element as _, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, Role, StatefulInteractiveElement as _, Styled as _,
    Subscription, TestAppContext, VisualTestContext, Window, accesskit, div, px,
};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

struct TrapContent {
    background: Vec<FocusHandle>,
    container: FocusHandle,
    controls: Vec<FocusHandle>,
    _focus_subscriptions: Vec<Subscription>,
}

impl Render for TrapContent {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .tab_group()
            .size_full()
            .children(self.background.iter().enumerate().map(|(index, handle)| {
                div()
                    .id(("background", index))
                    .track_focus(handle)
                    .tab_index(0)
                    .size(px(1.))
            }))
            .child(
                div()
                    .id("trap")
                    .tab_stop(false)
                    .children(self.controls.iter().enumerate().map(|(index, handle)| {
                        div()
                            .id(("control", index))
                            .track_focus(handle)
                            .tab_index(0)
                            .size(px(1.))
                    }))
                    .focus_trap("modal", &self.container),
            )
    }
}

fn root_window<V: 'static + Render>(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut Window, &mut Context<WindowRoot>) -> Entity<V> + 'static,
) -> (Entity<WindowRoot>, &mut VisualTestContext) {
    test_support::setup(cx);
    cx.add_window_view(move |window, cx| {
        let content = build(window, cx);
        super::window_root(AnyView::from(content), window, cx)
    })
}

struct Harness<'a> {
    cx: &'a mut VisualTestContext,
    container: FocusHandle,
    controls: Vec<FocusHandle>,
    background: Vec<FocusHandle>,
    background_focuses: Rc<Cell<usize>>,
}

fn trap_harness(cx: &mut TestAppContext, control_count: usize) -> Harness<'_> {
    let (container, controls, background) = cx.update(|cx| {
        (
            cx.focus_handle(),
            (0..control_count)
                .map(|_| cx.focus_handle().tab_stop(true))
                .collect::<Vec<_>>(),
            // More stops behind the trap than the 100 an older scan capped at.
            (0..256)
                .map(|_| cx.focus_handle().tab_stop(true))
                .collect::<Vec<_>>(),
        )
    });
    let background_focuses = Rc::new(Cell::new(0));
    let (_, cx) = root_window(cx, {
        let (container, controls, background) =
            (container.clone(), controls.clone(), background.clone());
        let background_focuses = background_focuses.clone();
        move |window, cx| {
            cx.new(|cx| {
                let subscriptions = background
                    .iter()
                    .map(|handle| {
                        let focuses = background_focuses.clone();
                        cx.on_focus(handle, window, move |_, _, _| focuses.set(focuses.get() + 1))
                    })
                    .collect();
                TrapContent {
                    background,
                    container,
                    controls,
                    _focus_subscriptions: subscriptions,
                }
            })
        }
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    Harness {
        cx,
        container,
        controls,
        background,
        background_focuses,
    }
}

fn focus(cx: &mut VisualTestContext, handle: &FocusHandle) {
    cx.update(|window, cx| {
        handle.focus(window, cx);
        window.draw(cx).clear(cx);
    });
}

fn assert_trapped(cx: &mut VisualTestContext, container: &FocusHandle, expected: &FocusHandle) {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        assert_eq!(window.focused(cx).as_ref(), Some(expected));
        assert!(container.contains_focused(window, cx));
    });
}

#[gpui::test]
fn tab_wraps_forward_past_more_than_100_background_stops(cx: &mut TestAppContext) {
    let h = trap_harness(cx, 2);
    focus(h.cx, &h.controls[1]);
    h.cx.dispatch_action(Tab);
    assert_trapped(h.cx, &h.container, &h.controls[0]);
    h.cx.dispatch_action(Tab);
    assert_trapped(h.cx, &h.container, &h.controls[1]);
    assert_eq!(h.background_focuses.get(), 0);
}

#[gpui::test]
fn shift_tab_wraps_backward_past_more_than_100_background_stops(cx: &mut TestAppContext) {
    let h = trap_harness(cx, 2);
    focus(h.cx, &h.controls[0]);
    h.cx.dispatch_action(TabPrev);
    assert_trapped(h.cx, &h.container, &h.controls[1]);
    h.cx.dispatch_action(TabPrev);
    assert_trapped(h.cx, &h.container, &h.controls[0]);
    assert_eq!(h.background_focuses.get(), 0);
}

#[gpui::test]
fn the_tab_keys_themselves_wrap_inside_the_trap(cx: &mut TestAppContext) {
    let h = trap_harness(cx, 2);
    focus(h.cx, &h.controls[1]);
    h.cx.simulate_keystrokes("tab");
    assert_trapped(h.cx, &h.container, &h.controls[0]);
    h.cx.simulate_keystrokes("shift-tab");
    assert_trapped(h.cx, &h.container, &h.controls[1]);
    h.cx.simulate_keystrokes("shift-tab");
    assert_trapped(h.cx, &h.container, &h.controls[0]);
    assert_eq!(h.background_focuses.get(), 0);
}

#[gpui::test]
fn a_trap_without_tab_stops_keeps_its_own_handle_focused(cx: &mut TestAppContext) {
    let h = trap_harness(cx, 0);
    focus(h.cx, &h.container);
    h.cx.dispatch_action(Tab);
    assert_trapped(h.cx, &h.container, &h.container);
    h.cx.dispatch_action(TabPrev);
    assert_trapped(h.cx, &h.container, &h.container);
    assert_eq!(h.background_focuses.get(), 0);
}

thread_local! {
    static SCRIPTED_STOPS: RefCell<Vec<FocusHandle>> = const { RefCell::new(Vec::new()) };
}

/// Moves to the next scripted stop in place of `focus_next`; running out fails, so a scan that never ends can't hang.
fn scripted_advance(window: &mut Window, cx: &mut App) {
    SCRIPTED_STOPS
        .with(|stops| stops.borrow_mut().pop())
        .expect("the scan kept advancing after a stop repeated")
        .focus(window, cx);
}

#[gpui::test]
fn a_tab_order_that_repeats_a_stop_ends_the_scan_on_the_trap(cx: &mut TestAppContext) {
    let h = trap_harness(cx, 2);
    focus(h.cx, &h.controls[0]);
    // The second stop is its own neighbor, so the order never comes back to the first. Popped from the end.
    let (first, second) = (h.background[0].clone(), h.background[1].clone());
    SCRIPTED_STOPS.with(|stops| *stops.borrow_mut() = vec![second.clone(), second, first]);
    h.cx.update(|window, cx| focus_trap::advance(window, cx, scripted_advance));
    assert_trapped(h.cx, &h.container, &h.container);
    assert!(SCRIPTED_STOPS.with(|stops| stops.borrow().is_empty()));
}

#[gpui::test]
fn a_trap_that_does_not_hold_the_focus_does_not_capture_tab(cx: &mut TestAppContext) {
    let h = trap_harness(cx, 2);
    focus(h.cx, &h.background[0]);
    assert_eq!(h.background_focuses.get(), 1, "the focus observers see real focus changes");
    h.cx.dispatch_action(Tab);
    h.cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        assert_eq!(window.focused(cx), Some(h.background[1].clone()));
    });
    h.cx.dispatch_action(TabPrev);
    h.cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        assert_eq!(window.focused(cx), Some(h.background[0].clone()));
    });
    assert_eq!(h.background_focuses.get(), 3);
}

struct NestedTraps {
    containers: Vec<FocusHandle>,
    controls: Vec<[FocusHandle; 2]>,
    depth: usize,
}

impl Render for NestedTraps {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let mut child = div().into_any_element();
        for index in (0..self.depth).rev() {
            let control = |side: usize| {
                div()
                    .id(("nested-control", index * 2 + side))
                    .track_focus(&self.controls[index][side])
                    .tab_index(0)
                    .size(px(10.))
            };
            child = div()
                .tab_stop(false)
                .child(control(0))
                .child(child)
                .child(control(1))
                .focus_trap(("nested-trap", index), &self.containers[index])
                .into_any_element();
        }
        div().tab_group().size_full().child(child)
    }
}

#[gpui::test]
fn nested_traps_keep_the_innermost_one_shown_across_close_and_reopen(cx: &mut TestAppContext) {
    let (containers, controls) = cx.update(|cx| {
        (
            (0..6).map(|_| cx.focus_handle()).collect::<Vec<_>>(),
            (0..6)
                .map(|_| [cx.focus_handle().tab_stop(true), cx.focus_handle().tab_stop(true)])
                .collect::<Vec<_>>(),
        )
    });
    let view = Rc::new(RefCell::new(None));
    let (_, cx) = root_window(cx, {
        let (containers, controls, view) = (containers.clone(), controls.clone(), view.clone());
        move |_, cx| {
            let v = cx.new(|_| NestedTraps {
                containers,
                controls,
                depth: 6,
            });
            *view.borrow_mut() = Some(v.clone());
            v
        }
    });
    let view = view.borrow().clone().expect("built");
    // Every handle stays alive while inner traps go and come back: what is drawn decides, not registration order.
    for depth in [6, 5, 4, 3, 2, 1, 2, 3, 4, 5, 6] {
        view.update(cx, |view, cx| {
            view.depth = depth;
            cx.notify();
        });
        let index = depth - 1;
        focus(cx, &controls[index][1]);
        cx.dispatch_action(Tab);
        assert_trapped(cx, &containers[index], &controls[index][0]);
        cx.dispatch_action(TabPrev);
        assert_trapped(cx, &containers[index], &controls[index][1]);
    }
}

#[gpui::test]
fn the_trap_gives_gpui_the_wrapped_elements_role_and_label_under_its_own_id(cx: &mut TestAppContext) {
    cx.update(|cx| {
        for (role, name) in [
            (Role::Dialog, "Edit server"),
            (Role::AlertDialog, "Delete server?"),
        ] {
            let trap = div()
                .id("inner-host")
                .role(role)
                .aria_label(name)
                .aria_description("Server settings")
                .focus_trap("outer-trap", &cx.focus_handle());
            // GPUI calls these hooks on the outer element: check that boundary itself.
            assert_eq!(gpui::Element::id(&trap), Some("outer-trap".into()));
            assert_eq!(trap.a11y_role(), Some(role));
            let mut node = accesskit::Node::new(role);
            trap.write_a11y_info(&mut node);
            assert_eq!(node.label(), Some(name));
            assert_eq!(node.description(), Some("Server settings"));
        }
    });
}
