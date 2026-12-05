//! #286: Settings → Machines lists the machine menu's groups in the menu's order: This machine, Your machines (only
//! saved ones, with the menu's note when there are none), then Online, not added. It used to repeat this machine as
//! the first row of Your machines and mix devices not added into it.

use super::calls::sharing_workspace;
use super::*;
use skyelab_daemon::testing::{FakeTailnet as Tailnet, ME as OWNER, node};

/// The name every test sees for this machine (`composer_machine::TEST_MACHINE`).
const THIS: &str = "Continuous-Integration-Runner-macOS-arm64-Build-Host-07";

#[gpui::test]
fn settings_machines_shows_the_menus_groups_in_its_order(cx: &mut TestAppContext) {
    let (f, cx) = sharing_workspace(true, fake_bin(), cx);
    let tailnet = Tailnet {
        peers: vec![node("nLaptop", "laptop.example.ts.net", OWNER, true, &[])],
        ..Tailnet::default()
    };
    f.ws.update_in(cx, |ws, window, cx| {
        ws.set_environments(
            Arc::new(tailnet),
            None,
            skyelab_client::Options::default(),
            window,
            cx,
        )
    });
    cx.dispatch_action(crate::workspace::OpenSettingsSection {
        section: crate::settings::Section::Machines,
    });
    let picker = f.ws.read_with(cx, |ws, _| ws.env_picker().expect("picker"));
    wait_until(cx, "the online device", |cx| {
        picker.read_with(cx, |p, _| !p.peers.is_empty())
    });
    cx.run_until_parked();
    let mut top = |selector: &'static str| {
        cx.debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector} is drawn"))
            .top()
    };
    let order = [
        top("machines-section-this"),
        top("machines-section-yours"),
        top("machines-yours-empty"),
        top("machines-section-online"),
        top("machine-row-laptop.example.ts.net"),
    ];
    assert!(
        order.windows(2).all(|w| w[0] < w[1]),
        "This machine, Your machines (empty), Online not added, then the device: {order:?}"
    );
    assert!(
        cx.debug_bounds(Box::leak(format!("machine-row-{THIS}").into_boxed_str()))
            .is_none(),
        "this machine is not repeated under Your machines"
    );
}
