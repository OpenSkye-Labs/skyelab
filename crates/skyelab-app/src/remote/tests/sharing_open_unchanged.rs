//! Acceptance (#235): landing on the sharing switch never toggles it. Neither the click nor the key that opened Sharing
//! acts on the switch; only a later, deliberate press does.

use super::calls::sharing_workspace;
use super::sharing_open_focus::{click_sharing, focused_switch};
use super::*;

fn enabled(f: &super::calls::Fixture, cx: &mut VisualTestContext) -> bool {
    f.remote.read_with(cx, |r, _| r.enabled)
}

fn return_key(cx: &mut VisualTestContext) -> gpui::Keystroke {
    cx.update(|_, cx| {
        gpui::Keystroke::parse_with_os("enter", cx.platform_info().os).expect("parses")
    })
}

#[gpui::test]
fn opening_sharing_leaves_the_switch_as_it_was(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, fake_bin(), cx);
    cx.update(|window, _| window.activate_window());
    if enabled(&f, cx) {
        f.remote.update(cx, |r, cx| r.toggle(cx));
        cx.run_until_parked();
    }
    assert!(!enabled(&f, cx), "precondition: sharing is off");

    // By mouse.
    click_sharing(cx);
    assert!(focused_switch(cx), "precondition: the switch has the keys");
    assert!(
        !enabled(&f, cx),
        "TOGGLED: the click that opened Sharing turned it on"
    );
    cx.dispatch_action(crate::ui::DismissDialog);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();

    // By keyboard: the Return that opened it ends (its key-up) with the keys already on the switch.
    cx.dispatch_action(crate::remote::OpenRemote);
    cx.run_until_parked();
    assert!(focused_switch(cx), "precondition: the switch has the keys");
    let key = return_key(cx);
    // Still held from the palette: auto-repeat reaches the switch before the release.
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: key.clone(),
        is_held: true,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent {
        keystroke: key.clone(),
    });
    cx.run_until_parked();
    assert!(
        !enabled(&f, cx),
        "TOGGLED: the opening key's release turned sharing on"
    );

    // A deliberate press does toggle it.
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: key.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui::KeyUpEvent { keystroke: key });
    cx.run_until_parked();
    assert!(
        enabled(&f, cx),
        "a deliberate press on the focused switch turns sharing on"
    );
}
