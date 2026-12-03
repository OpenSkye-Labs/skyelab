//! Two follow-ups to a closed thread, the second arriving while the first is still opening it in the background.

use super::threads_test::resume::stopped_thread;
use super::threads_test::{fixture, setup, wait_until};
use gpui::TestAppContext;
use skyelab_protocol::RpcError;

#[gpui::test]
fn a_second_follow_up_while_the_background_view_loads_is_not_refused(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let (row, ws, cx) = stopped_thread(&f, cx);
    let view = ws.read_with(cx, |ws, cx| ws.open_view(row.id, cx)).expect("its tab");
    ws.update_in(cx, |ws, window, cx| ws.close_thread(&view, window, cx));
    cx.run_until_parked();
    let id = row.id;
    let (r1, a1) = flume::bounded::<Result<(), RpcError>>(1);
    let (r2, a2) = flume::bounded::<Result<(), RpcError>>(1);
    ws.update_in(cx, |ws, window, cx| {
        ws.remote_send(id, "first", (r1, Default::default()), window, cx);
        ws.remote_send(id, "second", (r2, Default::default()), window, cx);
    });
    wait_until(cx, "both answers", |_| !a1.is_empty() && !a2.is_empty());
    assert_eq!(a1.try_recv().expect("answered"), Ok(()), "first");
    let second = a2.try_recv().expect("answered");
    assert!(second.is_ok(), "second follow-up refused: {second:?}");
}
