//! #286: what Settings → Machines' This machine card and Sharing & access say matches the real state: "Turn it on"
//! only while sharing is off, a description under each scope (Add projects names Browse folders), "a device" in the
//! Terminal note outside any one device's card, and Revoke as an outline, not a solid pink fill.

use super::calls::sharing_workspace;
use super::*;

fn open(section: crate::settings::Section, cx: &mut VisualTestContext) {
    cx.dispatch_action(crate::workspace::OpenSettingsSection { section });
    cx.run_until_parked();
}

#[gpui::test]
fn the_this_machine_note_follows_sharing(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, fake_bin(), cx); // sharing on
    f.ws.update_in(cx, |ws, window, cx| {
        ws.set_environments(
            Arc::new(FakeTailnet::default()),
            None,
            skyelab_client::Options::default(),
            window,
            cx,
        )
    });
    open(crate::settings::Section::Machines, cx);
    assert!(
        cx.debug_bounds("machines-sharing-note-on").is_some(),
        "sharing on: no \"Turn it on\""
    );
    assert!(cx.debug_bounds("machines-sharing-note-off").is_none());
    f.remote.update(cx, |r, cx| r.set_sharing(false, cx));
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("machines-sharing-note-off").is_some(),
        "sharing off: says how to turn it on"
    );
    assert!(cx.debug_bounds("machines-sharing-note-on").is_none());
}

#[gpui::test]
fn sharing_and_access_explains_each_scope(cx: &mut TestAppContext) {
    let (_f, cx) = sharing_workspace(true, fake_bin(), cx); // the phone is allowed
    open(crate::settings::Section::Sharing, cx);
    for scope in skyelab_core::DeviceScope::ALL {
        let selector = Box::leak(format!("scope-hint-nPhone-{scope:?}").into_boxed_str());
        assert!(
            cx.debug_bounds(selector).is_some(),
            "{scope:?} has a description under it"
        );
    }
    assert!(
        skyelab_core::DeviceScope::AddProjects
            .hint()
            .contains("Browse folders"),
        "Add projects says it needs Browse folders"
    );
    assert!(!crate::remote::panel::TERMINAL_NOTE.contains("that device"));
    assert!(crate::remote::panel::REVOKE == crate::ui::Variant::DangerOutline);
}

#[test]
fn the_certificate_time_never_wraps_apart() {
    let status = crate::remote::Status::Sharing {
        name: "this-mac.example.ts.net".into(),
        port: 7443,
        cert_until: "2027-03-01 12:00 UTC".into(),
    };
    let details = status.details().expect("details").to_string();
    assert!(
        details.contains("2027-03-01\u{a0}12:00\u{a0}UTC"),
        "{details:?}"
    );
}
