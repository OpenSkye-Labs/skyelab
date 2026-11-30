//! Stage 5c acceptance: a drag whose release never reached the window (the button came up over another app) ends at
//! the next move that arrives with no button held. On the old kit's handle the dock kept following the pointer until
//! some later click.

use super::dock_engine_test::{RIGHT, rig};
use gpui::{Modifiers, MouseButton, TestAppContext, point, px};

#[gpui::test]
fn a_lost_release_stops_the_resize_and_saves(cx: &mut TestAppContext) {
    let mut rig = rig(cx);
    let r = rig.fix("R", false, false);
    rig.dock(RIGHT, &[&r], 400.);
    rig.events();
    let none = Modifiers::none();
    rig.vcx
        .simulate_mouse_down(point(px(650.), px(100.)), MouseButton::Left, none);
    for x in [653., 600.] {
        rig.vcx
            .simulate_mouse_move(point(px(x), px(103.)), MouseButton::Left, none);
    }
    rig.drain();
    for x in [400., 300.] {
        rig.vcx
            .simulate_mouse_move(point(px(x), px(103.)), None, none);
    }
    rig.drain();
    let size = rig.area.read_with(rig.vcx, |a, _| a.dock_size(RIGHT));
    assert_eq!(
        size,
        Some(px(448.)),
        "the dock stays where the drag left it"
    );
    assert_eq!(rig.events(), 1, "the size it ended at is saved once");
}
