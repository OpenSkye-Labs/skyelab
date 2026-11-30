//! Acceptance (#67): every toast has a lifetime. One with an action (Undo, Restart) stays 10 s of the window being in
//! front, a plain one 5 s; time with the window behind doesn't count; a toast whose action no longer applies closes.

use super::toast::{self, Toast};
use gpui::{
    Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div,
};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

struct Host;
impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().children(toast::layer(window, cx))
    }
}

fn host(cx: &mut TestAppContext) -> &mut VisualTestContext {
    cx.update(|cx| {
        gpui_component::init(cx);
        super::install_theme(cx).expect("every theme file parses");
    });
    let (_, cx) = cx.add_window_view(|_, _| Host);
    // In front, as a window the user is looking at: a toast's time counts only then.
    cx.update(|window, _| window.activate_window());
    cx
}

fn push(cx: &mut VisualTestContext, t: Toast) {
    cx.update(|window, cx| toast::push(window, t, cx));
    cx.run_until_parked();
}

fn shown(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, cx| toast::shown(window, cx))
        .iter()
        .map(|m| m.to_string())
        .collect()
}

fn wait(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.run_until_parked();
}

#[gpui::test]
fn an_action_toast_lives_ten_seconds_and_a_plain_one_five(cx: &mut TestAppContext) {
    let cx = host(cx);
    push(cx, Toast::new("plain"));
    push(cx, Toast::new("restart").action("Restart", |_, _| {}));
    wait(cx, 5_100);
    assert_eq!(shown(cx), ["restart"], "a plain toast still goes at 5 s");
    wait(cx, 4_700);
    assert_eq!(shown(cx), ["restart"], "EARLY: an action toast keeps 10 s");
    wait(cx, 400);
    assert!(shown(cx).is_empty(), "NEVER_EXPIRES: {:?}", shown(cx));
}

#[gpui::test]
fn time_behind_other_windows_does_not_count(cx: &mut TestAppContext) {
    let cx = host(cx);
    push(cx, Toast::new("undo").action("Undo", |_, _| {}));
    wait(cx, 4_000);
    cx.deactivate_window();
    wait(cx, 30_000);
    assert_eq!(
        shown(cx),
        ["undo"],
        "EXPIRED_UNSEEN: it ran out while the window was behind"
    );
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    wait(cx, 5_500);
    assert_eq!(
        shown(cx),
        ["undo"],
        "the 4 s seen before still count, not more"
    );
    wait(cx, 1_000);
    assert!(shown(cx).is_empty(), "NEVER_EXPIRES: {:?}", shown(cx));
}

#[gpui::test]
fn a_toast_closes_once_its_action_no_longer_applies(cx: &mut TestAppContext) {
    let cx = host(cx);
    let live = Rc::new(Cell::new(true));
    let check = live.clone();
    push(
        cx,
        Toast::new("undo")
            .action("Undo", |_, _| {})
            .live_while(move |_| check.get()),
    );
    wait(cx, 1_000);
    assert_eq!(shown(cx), ["undo"], "still applies");
    live.set(false);
    wait(cx, 300);
    assert!(shown(cx).is_empty(), "STALE: {:?}", shown(cx));
}
