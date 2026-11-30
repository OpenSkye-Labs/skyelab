//! Own UI kit, stage 8j (.agent/plans/2026-11-30-own-ui-kit-window-root.md), criteria 2 and 3: our window root walks
//! the tab stops on Tab and Shift-Tab, also while nothing in the window is focused, as the old kit's `Root` did.

use crate as ui;
use gpui::{
    AppContext as _, Context, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, Styled as _, TestAppContext, VisualTestContext, Window, div, px,
};

struct Stops {
    stops: Vec<FocusHandle>,
}

impl Render for Stops {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().children(
            self.stops
                .iter()
                .enumerate()
                .map(|(i, stop)| div().id(("stop", i)).track_focus(stop).size(px(10.))),
        )
    }
}

fn window(cx: &mut TestAppContext) -> (Vec<FocusHandle>, &mut VisualTestContext) {
    ui::test_support::setup(cx);
    let stops: Vec<FocusHandle> =
        cx.update(|cx| (0..3).map(|_| cx.focus_handle().tab_stop(true)).collect());
    let content = stops.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let view = cx.new(|_| Stops {
            stops: content.clone(),
        });
        ui::window_root(view.into(), window, cx)
    });
    vcx.update(|window, _| window.activate_window());
    vcx.run_until_parked();
    (stops, vcx)
}

fn focused(vcx: &mut VisualTestContext, stops: &[FocusHandle]) -> Option<usize> {
    vcx.update(|window, cx| {
        let focused = window.focused(cx)?;
        stops.iter().position(|s| *s == focused)
    })
}

#[gpui::test]
fn tab_and_shift_tab_walk_the_stops(cx: &mut TestAppContext) {
    let (stops, vcx) = window(cx);
    vcx.update(|window, cx| stops[0].focus(window, cx));
    vcx.run_until_parked();
    vcx.simulate_keystrokes("tab");
    assert_eq!(focused(vcx, &stops), Some(1), "Tab from the first stop");
    vcx.simulate_keystrokes("tab");
    assert_eq!(focused(vcx, &stops), Some(2), "Tab from the second stop");
    vcx.simulate_keystrokes("shift-tab");
    assert_eq!(
        focused(vcx, &stops),
        Some(1),
        "Shift-Tab from the third stop"
    );
    vcx.simulate_keystrokes("shift-tab");
    assert_eq!(
        focused(vcx, &stops),
        Some(0),
        "Shift-Tab from the second stop"
    );
}

#[gpui::test]
fn tab_with_nothing_focused_starts_the_walk(cx: &mut TestAppContext) {
    let (stops, vcx) = window(cx);
    assert_eq!(
        vcx.update(|window, cx| window.focused(cx)),
        None,
        "nothing is focused at the start"
    );
    vcx.simulate_keystrokes("tab");
    assert_eq!(focused(vcx, &stops), Some(0), "Tab with no focus");

    vcx.update(|window, cx| window.blur(cx));
    vcx.run_until_parked();
    vcx.simulate_keystrokes("shift-tab");
    assert_eq!(focused(vcx, &stops), Some(2), "Shift-Tab with no focus");
}

#[gpui::test]
fn a_taken_key_or_another_window_moves_nothing(cx: &mut TestAppContext) {
    ui::test_support::setup(cx);
    let open = |cx: &mut TestAppContext| {
        let stops: Vec<FocusHandle> =
            cx.update(|cx| (0..3).map(|_| cx.focus_handle().tab_stop(true)).collect());
        let content = stops.clone();
        let handle = cx.add_window(move |window, cx| {
            let view = cx.new(|_| Stops {
                stops: content.clone(),
            });
            ui::window_root(view.into(), window, cx)
        });
        (stops, handle)
    };
    let (stops, first) = open(cx);
    let (other_stops, other) = open(cx);
    let focus_in =
        |handle: gpui::WindowHandle<_>, stops: &[FocusHandle], cx: &mut TestAppContext| {
            handle
                .update(cx, |_, window, cx| {
                    let focused = window.focused(cx)?;
                    stops.iter().position(|s| *s == focused)
                })
                .expect("the window is open")
        };

    // A key no root binding names, with nothing focused.
    let mut vcx = VisualTestContext::from_window(first.into(), cx);
    vcx.run_until_parked();
    vcx.simulate_keystrokes("a");
    assert_eq!(
        focus_in(first, &stops, cx),
        None,
        "a plain key moved the focus"
    );

    // The other window gets the Tab: this one's hook must not walk its own stops.
    let mut ovcx = VisualTestContext::from_window(other.into(), cx);
    ovcx.run_until_parked();
    ovcx.simulate_keystrokes("tab");
    assert_eq!(
        focus_in(other, &other_stops, cx),
        Some(0),
        "the other window walks its own stops"
    );
    assert_eq!(
        focus_in(first, &stops, cx),
        None,
        "a Tab in another window moved this one's focus"
    );
}
