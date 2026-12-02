//! Acceptance (#238.3): at 1100 × 1000 pt with Changes docked, the composer footer's branch keeps at least six letters
//! of its name's end (it drew "…6-dur"); its floor is measured from the name, not a fixed 60 px.

use super::thread_worktree::OpenChanges;
use super::worktree_thread_test::{fixture_named, open_thread, send, wait_until};
use crate::ui::shown_text::{self, is_stub};
use gpui::{px, size};

/// Wide letters at its end, where a fixed floor holds the fewest.
const BRANCH: &str = "feature/plan-WMWMWMWM";

#[gpui::test]
fn a_wide_branch_name_keeps_six_letters(cx: &mut gpui::TestAppContext) {
    let f = fixture_named("orbit-planner");
    let (ws, thread, cx) = open_thread(&f, cx);
    send(cx);
    wait_until(cx, "the turn ends", |cx| thread.read_with(cx, |t, _| t.thread.is_some() && !t.turn_running()));
    let id = thread.read_with(cx, |t, _| t.thread.as_ref().map(|t| t.id)).expect("row");
    f.store.lock().expect("lock").set_thread_branch(id, BRANCH).expect("branch");
    thread.update(cx, |v, cx| {
        v.context.tokens = Some(24_000);
        v.context.windows = vec![(None, 200_000)];
        cx.notify();
    });
    ws.update(cx, |ws, cx| ws.refresh_sidebar(cx));
    cx.simulate_resize(size(px(1100.), px(1000.)));
    cx.dispatch_action(OpenChanges);
    cx.run_until_parked();
    let key = format!("footer-branch-{}", thread.entity_id());
    // The reporter's 1100 pt, and the widths around it where the branch reaches its floor.
    let (mut stubs, mut cut, mut seen) = (Vec::new(), 0, 0);
    for w in (1000..=1400).step_by(20) {
        cx.simulate_resize(size(px(w as f32), px(1000.)));
        let mut drawn = Vec::new();
        for _ in 0..2 {
            shown_text::clear();
            cx.update(|window, _| window.refresh());
            cx.run_until_parked();
            drawn = shown_text::shown(&key);
        }
        // Under the width where the panel floats as a sheet the footer is covered.
        seen += usize::from(!drawn.is_empty());
        for (text, _) in drawn {
            cut += usize::from(text != BRANCH);
            if is_stub(&text) {
                stubs.push(format!("{w} pt: {text:?}"));
            }
        }
    }
    assert!(seen > 0, "precondition: the footer draws the branch");
    assert!(cut > 0, "precondition: some width cuts the branch");
    assert!(stubs.is_empty(), "STUB: the branch drew {stubs:?}");
}
