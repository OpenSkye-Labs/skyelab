//! #124 review: the Connect dialog's Allow arms only after ARM, even when another client already holds the prompt.

use super::connect_flow_test::press;
use super::outside_cli_test::run;
use super::outside_harness::open;
use super::outside_prompt::{Asking, OutsidePrompt};
use super::outside_ui::open_connect;
use crate::ui::test_support::snapshots;
use gpui::TestAppContext;
use skyelab_agent::mcp::cli;

#[gpui::test]
fn allow_is_not_armed_at_once_while_another_client_is_asked(cx: &mut TestAppContext) {
    let (o, cx) = open("fake-claude.sh", cx);
    o.ws.update_in(cx, |ws, window, cx| {
        ws.open_settings_at(crate::settings::Section::ConnectedApps, window, cx)
    });
    let path = o.ws.read_with(cx, |ws, _| ws.accounts_path.clone()).expect("the rig's accounts.toml");
    cx.update(|_, cx| cx.set_global(super::AccountsFile(path)));
    cx.update(open_connect);
    press("Terminal (skyelab CLI)", cx);
    press("work account", cx);
    press("Connect", cx);

    // Another app's approval is pending (its prompt open elsewhere).
    cx.update(|_, cx| {
        cx.default_global::<OutsidePrompt>().asking = Some(Asking {
            id: "other-client".into(),
            name: "Other app".into(),
            account: "work".into(),
            reported: String::new(),
            shown_at: std::time::Instant::now(),
        })
    });

    let (code, _, err) = run(&o, cx, &["project", "list", "--account", "work"]);
    assert_eq!(code, cli::exit::WAITING, "{err}");
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let snaps = cx.update(|window, _| snapshots(window));
    let status = snaps
        .iter()
        .find(|s| s.path().last() == Some(&"connect-status".into()))
        .and_then(|s| s.label().map(str::to_owned))
        .unwrap_or_default();
    assert!(status.starts_with("Waiting for your approval"), "WAITING: {status:?}");
    let allow = snaps
        .iter()
        .find(|s| s.label() == Some("Allow") && s.visible() && !s.hidden())
        .expect("the dialog's Allow");
    assert_eq!(
        allow.disabled(),
        Some(true),
        "ARMED_AT_ONCE: Allow is pressable the moment the dialog says Waiting"
    );
}
