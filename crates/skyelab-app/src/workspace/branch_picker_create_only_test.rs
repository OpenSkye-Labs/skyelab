//! Acceptance (#159): a typed name that matches no branch shows only the Create row, with no empty "Branches"
//! caption above it, and the Create row stays one line however long the name.

use super::git_menu_signin_test::{node, node_id};
use super::worktree_thread_test::{fixture, open_thread, wait_until};
use gpui::{Modifiers, TestAppContext, VisualTestContext};

fn create_height(cx: &mut VisualTestContext, typed: &str) -> gpui::Pixels {
    node(cx, &format!("Create branch \"{typed}\"")).bounds().size.height
}

#[gpui::test]
fn a_new_name_shows_only_the_create_row_on_one_line(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, thread, cx) = open_thread(&f, cx);
    wait_until(cx, "the branch chip", |cx| {
        thread.read_with(cx, |t, _| t.composer.footer.branch.is_some())
    });
    cx.run_until_parked();
    let chip = node_id(cx, "footer-branch-pick").bounds();
    cx.simulate_click(chip.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("branch-caption").is_some(),
        "precondition: the caption heads the branch list"
    );

    cx.simulate_input("zz");
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("branch-caption").is_none(),
        "EMPTY_CAPTION: no branch matches, so no Branches caption"
    );
    let short = create_height(cx, "zz");
    let long = "zz-a-rather-long-new-branch-name-for-the-fix-of-the-week";
    cx.simulate_input(&long[2..]);
    cx.run_until_parked();
    assert_eq!(create_height(cx, long), short, "WRAPS: the Create row grew a line");
}
