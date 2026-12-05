//! #252 item 5, before the first send: the checkout menu showed only its folder icon on a narrow footer. It now shows
//! "Local checkout" or moves into the footer's "…" menu, and the machine gives way before it does (#287).

use super::composer_footer_overflow_test::{MACHINE, docks, more_name, names, redraw};
use super::worktree_thread_test::{fixture, open_thread, wait_until};
use gpui::{Modifiers, px, size};

#[gpui::test]
fn the_drafts_checkout_shows_its_label_or_moves_into_the_overflow(cx: &mut gpui::TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    wait_until(cx, "the branch chip", |cx| {
        thread.read_with(cx, |t, _| t.composer.footer.branch.is_some())
    });
    let id = thread.entity_id();
    let mut moved = 0;
    for (sidebar, tools) in [(true, false), (false, false), (true, true)] {
        docks(&ws, sidebar, tools, cx);
        for w in (860..=1300).step_by(20) {
            cx.simulate_resize(size(px(w as f32), px(800.)));
            redraw(&thread, cx);
            let at = format!("{w} pt, sidebar {sidebar}, tools panel {tools}");
            let menu = names(cx).iter().any(|n| n == "Checkout: Local checkout");
            let label = super::shown_text::shown("button:checkout-mode");
            assert!(
                !menu || label.iter().any(|(t, _)| t == "Local checkout"),
                "BARE_ICON: the checkout menu draws without its label at {at}: {label:?}"
            );
            let machine = cx
                .debug_bounds(Box::leak(format!("footer-machine-{id}").into_boxed_str()))
                .is_some();
            assert!(
                menu || !machine,
                "ORDER: the machine keeps its label while the checkout went into the \"…\" at {at}"
            );
            if !menu {
                moved += 1;
                let more = more_name(cx);
                assert!(
                    more.as_deref().is_some_and(|n| n.contains("Checkout: Local checkout")),
                    "the checkout is neither in the footer nor named by its \"…\" at {at}: {more:?}"
                );
            }
        }
    }
    assert!(moved > 0, "precondition: some widths have no room for the checkout's label");
    // In the "…" menu the checkout is still picked: "New worktree" switches the draft to a worktree.
    docks(&ws, true, true, cx);
    cx.simulate_resize(size(px(1100.), px(800.)));
    redraw(&thread, cx);
    let more = cx
        .debug_bounds(Box::leak(format!("footer-more-{id}").into_boxed_str()))
        .expect("the footer's \"…\" at 1100 pt");
    cx.simulate_click(more.center(), Modifiers::none());
    cx.run_until_parked();
    let row = cx
        .update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .find(|s| s.label() == Some("New worktree"))
        .map(|s| s.bounds())
        .expect("the \"…\" menu offers New worktree");
    assert!(
        names(cx).iter().any(|n| n == &format!("Machines ({MACHINE})")) || {
            cx.debug_bounds(Box::leak(format!("footer-machine-{id}").into_boxed_str())).is_some()
        },
        "the machine is in the footer or in the menu"
    );
    cx.simulate_click(row.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(
        thread.read_with(cx, |t, _| t.wt.use_worktree),
        "picking New worktree in the \"…\" menu switches the draft's checkout"
    );
}
