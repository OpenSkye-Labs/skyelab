use super::toast::{self, Toast};
use gpui::{
    App, Context, IntoElement, ParentElement as _, Render, Styled as _, TestAppContext,
    Window, div,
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

#[gpui::test]
fn a_stale_action_fading_out_does_not_run(cx: &mut TestAppContext) {
    cx.update(|cx| {
        super::install_theme(cx).expect("every theme file parses");
        cx.set_reduce_motion(false);
    });
    let (_, cx) = cx.add_window_view(|_, _| Host);
    cx.update(|window, _| window.activate_window());
    let live = Rc::new(Cell::new(true));
    let ran = Rc::new(Cell::new(0));
    let (l, r) = (live.clone(), ran.clone());
    cx.update(|window, cx| {
        toast::push(
            window,
            Toast::info("moved")
                .action("Undo", move |_, _| r.set(r.get() + 1))
                .live_while(move |_: &App| l.get()),
            cx,
        )
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.simulate_next_frame(cx));
    live.set(false);
    cx.executor().advance_clock(Duration::from_millis(260));
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(10));
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    assert!(cx.update(|window, cx| toast::shown(window, cx)).is_empty(), "not hidden yet");
    assert!(cx.debug_bounds("toast-1").is_some(), "the toast is still fading out");
    assert!(cx.debug_bounds("toast-action").is_none(), "a fading toast still offers its stale action");
    assert_eq!(ran.get(), 0, "a stale action ran");
}
