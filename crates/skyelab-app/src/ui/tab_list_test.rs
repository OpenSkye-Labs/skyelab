//! Own UI kit, stage 8f, criterion 5: `ui::TabList` alone is one tab stop of `Role::Tab` tabs in a `Role::TabList`,
//! named and selected as told, centering its content on a one-line box, and a pressed tab or an arrow key takes the
//! focus without its parent hearing it.

use super::TabList;
use gpui::{
    Context, FocusHandle, InteractiveElement as _, IntoElement, Modifiers,
    MouseButton, ParentElement as _, Render, Role, StatefulInteractiveElement as _, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px,
};
use gpui_base::test_support::snapshots;
use std::{cell::Cell, rc::Rc};

const NAMES: [&str; 3] = ["Alpha", "Beta", "Gamma"];

struct Harness {
    before: FocusHandle,
    after: FocusHandle,
    clicks: Rc<[Cell<usize>; 3]>,
    parent_downs: Rc<Cell<usize>>,
    parent_keys: Rc<Cell<usize>>,
    len: usize,
}

impl Render for Harness {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = TabList::new("tab-list-test", self.len, Some(1), window, cx);
        let (downs, keys) = (self.parent_downs.clone(), self.parent_keys.clone());
        let tabs = (0..self.len).map(|ix| {
            let clicks = self.clicks.clone();
            list.tab(ix, NAMES[ix], ix == 1)
                .w(px(60.))
                .h(px(30.))
                .on_click(move |_, _, _| clicks[ix].set(clicks[ix].get() + 1))
                .child(
                    div()
                        .debug_selector(move || format!("tab-text-{ix}"))
                        .child("A"),
                )
        });
        div()
            .size_full()
            .flex()
            .gap_2()
            .child(div().id("before").size_8().track_focus(&self.before))
            .child(
                div()
                    .id("parent")
                    .on_mouse_down(MouseButton::Left, move |_, _, _| {
                        downs.set(downs.get() + 1)
                    })
                    .on_key_down(move |_, _, _| keys.set(keys.get() + 1))
                    .child(list.root(div().id("tab-list-root").flex()).children(tabs)),
            )
            .child(div().id("after").size_8().track_focus(&self.after))
    }
}

fn window(cx: &mut TestAppContext) -> (gpui::Entity<Harness>, &mut VisualTestContext) {
    super::button_test::setup(cx);
    let (view, vcx) = cx.add_window_view(|_, cx| Harness {
        before: cx.focus_handle().tab_stop(true),
        after: cx.focus_handle().tab_stop(true),
        clicks: Rc::new(Default::default()),
        parent_downs: Rc::default(),
        parent_keys: Rc::default(),
        len: NAMES.len(),
    });
    vcx.run_until_parked();
    (view, vcx)
}

/// Tab (or Shift-Tab): a test window has no root to bind it, so step the window's tab stops as the app's does.
fn tab(vcx: &mut VisualTestContext, forward: bool) {
    vcx.update(|window, cx| {
        if forward {
            window.focus_next(cx)
        } else {
            window.focus_prev(cx)
        }
    });
    vcx.run_until_parked();
}

fn focused_tab(vcx: &mut VisualTestContext) -> Option<String> {
    let snaps = vcx.update(|window, _| snapshots(window));
    snaps
        .iter()
        .find(|s| s.role() == Some(Role::Tab) && s.focused() == Some(true))
        .and_then(|s| s.label().map(str::to_owned))
}

fn focused(view: &gpui::Entity<Harness>, vcx: &mut VisualTestContext, which: &str) -> bool {
    vcx.update(|window, cx| {
        let h = view.read(cx);
        let handle = if which == "before" { &h.before } else { &h.after };
        handle.is_focused(window)
    })
}

#[gpui::test]
fn the_list_and_its_tabs_read_right(cx: &mut TestAppContext) {
    let (_view, vcx) = window(cx);
    let snaps = vcx.update(|window, _| snapshots(window));
    assert!(
        snaps.iter().any(|s| s.role() == Some(Role::TabList)),
        "the root is a TabList"
    );
    let tabs: Vec<_> = snaps
        .iter()
        .filter(|s| s.role() == Some(Role::Tab))
        .collect();
    assert_eq!(tabs.len(), 3, "three tabs");
    for (ix, name) in NAMES.iter().enumerate() {
        let tab = tabs
            .iter()
            .find(|s| s.label() == Some(*name))
            .unwrap_or_else(|| panic!("a Tab named {name}"));
        assert_eq!(tab.selected(), Some(ix == 1), "{name} selected");
    }
}

#[gpui::test]
fn the_list_is_one_tab_stop_entered_on_the_selected_tab(cx: &mut TestAppContext) {
    let (view, vcx) = window(cx);
    vcx.update(|window, cx| {
        let before = view.read(cx).before.clone();
        window.focus(&before, cx);
    });
    vcx.run_until_parked();
    tab(vcx, true);
    assert_eq!(
        focused_tab(vcx).as_deref(),
        Some("Beta"),
        "Tab enters on the selected tab"
    );
    tab(vcx, true);
    assert!(focused(&view, vcx, "after"), "one more Tab leaves the list");
    tab(vcx, false);
    assert_eq!(focused_tab(vcx).as_deref(), Some("Beta"), "Shift-Tab comes back in");
    tab(vcx, false);
    assert!(
        focused(&view, vcx, "before"),
        "one more Shift-Tab leaves the other way"
    );
}

#[gpui::test]
fn a_pressed_tab_takes_the_focus_and_its_parent_never_hears_it(cx: &mut TestAppContext) {
    let (view, vcx) = window(cx);
    let at = {
        let snaps = vcx.update(|window, _| snapshots(window));
        snaps
            .iter()
            .find(|s| s.role() == Some(Role::Tab) && s.label() == Some("Alpha"))
            .expect("Alpha is laid out")
            .bounds()
            .center()
    };
    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    vcx.run_until_parked();
    assert_eq!(
        focused_tab(vcx).as_deref(),
        Some("Alpha"),
        "the press focused it"
    );
    let (clicks, downs) = view.read_with(vcx, |h, _| {
        (
            [0, 1, 2].map(|ix| h.clicks[ix].get()),
            h.parent_downs.get(),
        )
    });
    assert_eq!(clicks, [1, 0, 0], "one click, on Alpha");
    assert_eq!(downs, 0, "the tab stops the press");
    // The focused tab is now the list's only stop, so one Tab leaves it.
    tab(vcx, true);
    assert!(focused(&view, vcx, "after"), "Tab leaves from the focused tab");
}

#[gpui::test]
fn a_tab_centers_its_content_on_a_one_line_box(cx: &mut TestAppContext) {
    let (_view, vcx) = window(cx);
    let tab = {
        let snaps = vcx.update(|window, _| snapshots(window));
        let found = snaps
            .iter()
            .find(|s| s.role() == Some(Role::Tab) && s.label() == Some("Alpha"));
        found.expect("Alpha is laid out").bounds()
    };
    let text = vcx.debug_bounds("tab-text-0").expect("its text is laid out");
    let rem = vcx.update(|window, _| window.rem_size());
    assert_eq!(text.size.height, rem, "one line of 1.0 line height");
    assert_eq!(text.center(), tab.center(), "centered both ways");
}

#[gpui::test]
fn arrows_stop_at_the_list(cx: &mut TestAppContext) {
    let (view, vcx) = window(cx);
    tab(vcx, true);
    tab(vcx, true);
    assert_eq!(focused_tab(vcx).as_deref(), Some("Beta"));
    vcx.simulate_keystrokes("right");
    assert_eq!(focused_tab(vcx).as_deref(), Some("Gamma"), "Right moved on");
    vcx.simulate_keystrokes("home");
    assert_eq!(focused_tab(vcx).as_deref(), Some("Alpha"), "Home went first");
    let keys = view.read_with(vcx, |h, _| h.parent_keys.get());
    assert_eq!(keys, 0, "the parent never heard the arrows");
}

#[gpui::test]
fn a_tab_that_comes_back_does_not_keep_the_old_one_s_focus(cx: &mut TestAppContext) {
    let (view, vcx) = window(cx);
    let at = {
        let snaps = vcx.update(|window, _| snapshots(window));
        let found = snaps
            .iter()
            .find(|s| s.role() == Some(Role::Tab) && s.label() == Some("Gamma"));
        found.expect("Gamma is laid out").bounds().center()
    };
    vcx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    vcx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    vcx.run_until_parked();
    assert_eq!(focused_tab(vcx).as_deref(), Some("Gamma"));
    for len in [2, 3] {
        view.update(vcx, |h, cx| {
            h.len = len;
            cx.notify();
        });
        vcx.run_until_parked();
    }
    assert_eq!(
        focused_tab(vcx),
        None,
        "the tab back at Gamma's place is a new tab, not focused"
    );
}
