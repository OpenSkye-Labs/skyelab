//! #142: the composer footer's Branch chip opens the branch picker in a popover on the chip, never through the thread
//! details card, and creating a branch from it leaves the details card off. The card's own branch row still opens the
//! picker in the card.

use super::git_menu_signin_test::{node, node_id};
use super::worktree_thread_test::{fixture, open_thread, wait_until};
use super::*;
use gpui::{Modifiers, TestAppContext, VisualTestContext};

fn details_on(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> bool {
    ws.read_with(cx, |ws, cx| layout::docks_of(ws.window_handle, cx).details)
}

/// The picker drawn in a popover (its root, inside the popover's 12 px padding), not in the card.
fn popover(cx: &mut VisualTestContext) -> Option<gpui::Bounds<gpui::Pixels>> {
    let picker = cx
        .update(|window, _| crate::ui::test_support::snapshots(window))
        .into_iter()
        .find(|s| s.path().last() == Some(&gpui::ElementId::Name("branch-picker".into())))?;
    let in_popover = picker.path().iter().any(|e| format!("{e:?}").contains("dropdown-popover"));
    in_popover.then(|| picker.bounds())
}

#[gpui::test]
fn the_branch_chip_opens_its_picker_on_the_chip(cx: &mut TestAppContext) {
    let f = fixture();
    let (ws, thread, cx) = open_thread(&f, cx);
    wait_until(cx, "the branch chip", |cx| {
        thread.read_with(cx, |t, _| t.composer.footer.branch.is_some())
    });
    cx.run_until_parked();
    let chip = node_id(cx, "footer-branch-pick").bounds();
    cx.simulate_click(chip.center(), Modifiers::none());
    cx.run_until_parked();

    let card = popover(cx).expect("the picker opened");
    assert!(
        card.bottom() <= chip.top() && chip.top() - card.bottom() <= gpui::px(24.),
        "PICKER_NOT_ON_CHIP: picker {card:?}, chip {chip:?}"
    );
    assert!(card.left() < chip.right() && card.right() > chip.left(), "over the chip: {card:?} {chip:?}");
    assert!(!details_on(&ws, cx), "the details card stays off");
    assert!(cx.debug_bounds("thread-details-card").is_none());

    let field = node(cx, "Filter branches").bounds().center();
    cx.simulate_click(field, Modifiers::none());
    cx.simulate_input("feature/from-chip");
    cx.run_until_parked();
    let create = node(cx, "Create branch \"feature/from-chip\"").bounds().center();
    cx.simulate_click(create, Modifiers::none());
    let dir = f.project.clone();
    wait_until(cx, "the branch made", |_| {
        skyelab_git::branches(&dir).ok().and_then(|b| b.current).as_deref() == Some("feature/from-chip")
    });
    cx.run_until_parked();
    assert!(popover(cx).is_none(), "the picker closed");
    assert!(!details_on(&ws, cx), "DETAILS_LEFT_ON: creating a branch left the details card on");

    // The card's own branch row still opens the picker inside the card.
    cx.dispatch_action(layout::ToggleThreadDetails);
    cx.run_until_parked();
    let row = cx.debug_bounds("details-branch").expect("the card's branch row");
    cx.simulate_click(row.center(), Modifiers::none());
    cx.run_until_parked();
    let picker = thread.read_with(cx, |t, _| t.branch_picker.clone());
    picker.read_with(cx, |p, _| assert!(p.open && p.anchored.is_none(), "open in the card"));
    assert!(popover(cx).is_none(), "not in a popover");
    // #285: the name typed in the chip's search is gone, so the card lists every branch again.
    assert_eq!(node(cx, "Filter branches").value(), Some(""), "STALE_FILTER");
}
