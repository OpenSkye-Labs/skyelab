//! Acceptance (#97): rows an expansion adds fade in once, a reveal's scroll glides and then rests, collapse is
//! instant, and Reduce Motion draws every end state with no frames.

use super::tree_view_test::{open, paths, project};
use crate::test_wait::wait_until;
use gpui::{TestAppContext, VisualTestContext};
use std::time::Duration;

fn frames(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, cx| window.simulate_next_frame(cx))
}

fn offset_y(o: &super::tree_view_test::Open, cx: &mut VisualTestContext) -> f32 {
    o.tree
        .read_with(cx, |t, _| t.scroll.0.borrow().base_handle.offset().y.into())
}

/// 300 folders, then `zz/a.rs`: revealing it scrolls a long way.
fn long_root() -> (tempfile::TempDir, std::path::PathBuf) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = tmp.path().canonicalize().expect("canon");
    for i in 0..300 {
        std::fs::create_dir_all(root.join(format!("d{i:03}"))).expect("mkdir");
    }
    std::fs::create_dir_all(root.join("zz")).expect("mkdir");
    std::fs::write(root.join("zz/a.rs"), "\n").expect("write");
    (tmp, root)
}

#[gpui::test]
fn an_expansion_fades_its_rows_in_once_and_collapse_is_instant(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (_tmp, root) = project();
    let (o, cx) = open(root, cx);
    frames(cx);
    assert_eq!(frames(cx), 0, "IDLE: a settled tree asks for no frames");
    o.tree.update(cx, |t, cx| t.toggle("src", cx));
    wait_until(cx, "src listed", |cx| paths(&o, cx).len() == 7);
    assert!(frames(cx) > 0, "NO_FADE: the new rows fade in");
    cx.executor().advance_clock(Duration::from_millis(500));
    frames(cx);
    assert_eq!(frames(cx), 0, "FADE_FOREVER: the fade ends");

    o.tree.update(cx, |t, cx| t.toggle("src", cx));
    assert_eq!(paths(&o, cx).len(), 5);
    assert_eq!(frames(cx), 0, "COLLAPSE_ANIMATES: collapse is instant");
}

#[gpui::test]
fn reduce_motion_skips_the_fade(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    let (_tmp, root) = project();
    let (o, cx) = open(root, cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    frames(cx);
    o.tree.update(cx, |t, cx| t.toggle("src", cx));
    wait_until(cx, "src listed", |cx| paths(&o, cx).len() == 7);
    assert_eq!(frames(cx), 0, "REDUCE_FADE");
}

#[gpui::test]
fn a_reveal_glides_to_its_row_and_rests(cx: &mut TestAppContext) {
    let (_tmp, root) = long_root();
    let (o, cx) = open(root, cx);
    o.tree.update(cx, |t, cx| t.reveal("zz/a.rs", cx));
    wait_until(cx, "revealed", |cx| {
        o.tree
            .read_with(cx, |t, _| t.selected.as_deref() == Some("zz/a.rs"))
    });
    let start = offset_y(&o, cx);
    assert!(frames(cx) > 0, "NO_GLIDE: the scroll asks for frames");
    cx.executor().advance_clock(Duration::from_millis(80));
    frames(cx);
    let mid = offset_y(&o, cx);
    cx.executor().advance_clock(Duration::from_millis(500));
    frames(cx);
    let end = offset_y(&o, cx);
    assert!(end < -1000., "the row is far down: {end}");
    assert!(
        mid < start && mid > end,
        "POP: mid-glide offset {mid} not between {start} and {end}"
    );
    assert_eq!(frames(cx), 0, "GLIDE_FOREVER: the glide rests");
}

#[gpui::test]
fn reduce_motion_reveals_at_once(cx: &mut TestAppContext) {
    let (_tmp, root) = long_root();
    let (o, cx) = open(root, cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    o.tree.update(cx, |t, cx| t.reveal("zz/a.rs", cx));
    wait_until(cx, "revealed", |cx| {
        o.tree
            .read_with(cx, |t, _| t.selected.as_deref() == Some("zz/a.rs"))
    });
    o.tree.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let at = offset_y(&o, cx);
    assert!(at < -1000., "REDUCE_NOT_SCROLLED: {at}");
    assert_eq!(frames(cx), 0, "REDUCE_GLIDE: no frames under Reduce Motion");
}

/// A press on a row during its fade-in opens it on release after the fade: the row keeps its element ids (and with
/// them GPUI's pending press) when the fade ends.
#[gpui::test]
fn a_press_during_the_fade_opens_the_row_on_release(cx: &mut TestAppContext) {
    use gpui::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent};
    cx.executor().allow_parking();
    let (_tmp, root) = project();
    let (o, cx) = open(root, cx);
    o.tree.update(cx, |t, cx| t.toggle("src", cx));
    wait_until(cx, "src listed", |cx| paths(&o, cx).len() == 7);
    cx.run_until_parked();
    let at = cx
        .update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some("src/main.rs, modified"))
        .expect("main.rs row")
        .bounds()
        .center();
    let (button, modifiers) = (MouseButton::Left, Modifiers::none());
    cx.simulate_event(MouseDownEvent {
        position: at,
        modifiers,
        button,
        click_count: 1,
        first_mouse: false,
    });
    cx.executor().advance_clock(Duration::from_millis(500));
    o.tree.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    cx.simulate_event(MouseUpEvent {
        position: at,
        modifiers,
        button,
        click_count: 1,
    });
    assert_eq!(
        *o.opened.borrow(),
        [std::path::PathBuf::from("src/main.rs")],
        "BUG: the fade ending between press and release dropped the click"
    );
}
