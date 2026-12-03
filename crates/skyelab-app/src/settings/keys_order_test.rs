//! #254: Keybindings opened on a wall of unbound commands sorted A–Z. Inside each area (keys_areas_test), bound
//! commands list first, A–Z, then the unbound ones, A–Z.

use super::*;
use gpui::TestAppContext;

#[gpui::test]
fn bound_commands_list_before_unbound_ones(cx: &mut TestAppContext) {
    cx.update(|cx| {
        init(cx);
        crate::keymap::init(None, cx);
    });
    let rows = cx.update(|cx| keys::rows(cx));
    let mut checked = 0;
    for area in rows.chunk_by(|a, b| a.area == b.area) {
        let first_unbound = area
            .iter()
            .position(|r| r.binds.is_empty())
            .unwrap_or(area.len());
        if first_unbound > 0 && first_unbound < area.len() {
            checked += 1;
        }
        assert!(
            area[first_unbound..].iter().all(|r| r.binds.is_empty()),
            "a bound command lists after an unbound one"
        );
        for part in [&area[..first_unbound], &area[first_unbound..]] {
            assert!(
                part.windows(2).all(|w| w[0].name() <= w[1].name()),
                "each part is A–Z"
            );
        }
    }
    assert!(checked > 0, "no area has both bound and unbound commands");
}
