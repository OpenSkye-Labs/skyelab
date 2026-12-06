//! #254: an account card drew the account's color dot twice (on the provider tile and again before the provider name).
//! On Providers the row's tile keeps it, and the name follows the tile with nothing drawn between.

use super::providers::rig;
use gpui::TestAppContext;

#[gpui::test]
fn the_row_draws_the_account_dot_once(cx: &mut TestAppContext) {
    let (_rig, cx) = rig::open(&["acme"], 1200., 900., cx);
    let tile = rig::bounds(cx, "providers-row-dot-acme");
    let name = rig::bounds(cx, "providers-row-name-acme");
    assert!(
        name.left() - tile.right() < gpui::px(13.),
        "something (a second account dot) is drawn between the tile and the name: tile {tile:?}, name {name:?}"
    );
}
