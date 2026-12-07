//! #323: the strip under the card reads as T3's: where it runs (checkout) and the account on the left, the branch and
//! then the permissions on the right.

use super::composer_layout_test::{button, node};
use super::worktree_thread_test::{fixture, open_thread};
use gpui::TestAppContext;

#[gpui::test]
fn the_strip_puts_checkout_then_account_left_and_branch_then_permissions_right(
    cx: &mut TestAppContext,
) {
    let f = fixture();
    let (_ws, _thread, cx) = open_thread(&f, cx);
    cx.run_until_parked();
    let footer = cx.debug_bounds("composer-footer").expect("footer drawn");
    let checkout = button(cx, "Checkout: ").bounds();
    let account = node(cx, "account chip", |s| {
        s.label().is_some_and(|l| l.starts_with("Account: "))
    })
    .bounds();
    let branch = button(cx, "Branch: ").bounds();
    let perms = button(cx, "Permissions: ").bounds();
    for b in [checkout, account, branch, perms] {
        assert!(
            b.top() >= footer.top() && b.bottom() <= footer.bottom() + gpui::px(1.),
            "{b:?} in the strip {footer:?}"
        );
    }
    assert!(
        checkout.right() <= account.left(),
        "checkout, then the account: {checkout:?} {account:?}"
    );
    assert!(
        account.right() < branch.left(),
        "the account on the left, the branch on the right"
    );
    assert!(
        branch.right() <= perms.left(),
        "the branch, then the permissions last: {branch:?} {perms:?}"
    );
}
