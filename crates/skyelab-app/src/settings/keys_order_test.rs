//! #254: Keybindings opened on a wall of unbound commands sorted A–Z. Bound commands list first, A–Z, then the
//! unbound ones, A–Z.

use super::*;
use gpui::TestAppContext;

#[gpui::test]
fn bound_commands_list_before_unbound_ones(cx: &mut TestAppContext) {
    cx.update(|cx| {
        init(cx);
        crate::keymap::init(None, cx);
    });
    let rows = cx.update(|cx| keys::rows(cx));
    let first_unbound = rows
        .iter()
        .position(|r| r.binds.is_empty())
        .expect("some command is unbound");
    assert!(first_unbound > 0, "no bound command lists first");
    assert!(
        rows[first_unbound..].iter().all(|r| r.binds.is_empty()),
        "a bound command lists after an unbound one"
    );
    for part in [&rows[..first_unbound], &rows[first_unbound..]] {
        assert!(
            part.windows(2).all(|w| w[0].name() <= w[1].name()),
            "each part is A–Z"
        );
    }
}
