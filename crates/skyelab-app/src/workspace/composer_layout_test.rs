//! #323: the composer card holds attach on the left and the model chip, the mic and Send on the right; the
//! permission chip is no longer in it (it moved to the strip under the card).

use super::worktree_thread_test::{fixture, open_thread};
use crate::ui::test_support::{ElementSnapshot, snapshots};
use gpui::accesskit::Role;
use gpui::{Bounds, Pixels, TestAppContext, VisualTestContext};

pub(super) fn node(
    cx: &mut VisualTestContext,
    what: &str,
    ok: impl Fn(&ElementSnapshot) -> bool,
) -> ElementSnapshot {
    cx.update(|window, _| snapshots(window))
        .into_iter()
        .find(|s| s.visible() && ok(s))
        .unwrap_or_else(|| panic!("no visible {what}"))
}

pub(super) fn button(cx: &mut VisualTestContext, prefix: &str) -> ElementSnapshot {
    node(cx, prefix, |s| {
        s.role() == Some(Role::Button) && s.label().is_some_and(|l| l.starts_with(prefix))
    })
}

fn inside(b: Bounds<Pixels>, outer: Bounds<Pixels>) -> bool {
    b.origin.y >= outer.origin.y && b.bottom() <= outer.bottom()
}

#[gpui::test]
fn the_card_holds_attach_then_model_then_send(cx: &mut TestAppContext) {
    let f = fixture();
    let (_ws, _thread, cx) = open_thread(&f, cx);
    cx.run_until_parked();
    let card = cx.debug_bounds("composer-card").expect("card drawn");
    let attach = button(cx, "Attach").bounds();
    let model = button(cx, "Model: ").bounds();
    let send = button(cx, "Send").bounds();
    for (name, b) in [("attach", attach), ("model", model), ("send", send)] {
        assert!(inside(b, card), "{name} sits in the card: {b:?} vs {card:?}");
    }
    assert!(
        attach.right() < model.left() && model.right() <= send.left(),
        "attach, then the model chip, then Send: {attach:?} {model:?} {send:?}"
    );
    assert!(
        attach.left() - card.left() < card.right() - send.right() + gpui::px(40.),
        "attach hugs the left edge, Send the right"
    );
    let perms = button(cx, "Permissions: ").bounds();
    assert!(
        perms.top() >= card.bottom(),
        "PERMISSIONS_IN_CARD: the permission chip left the card for the strip ({perms:?}, card {card:?})"
    );
}
