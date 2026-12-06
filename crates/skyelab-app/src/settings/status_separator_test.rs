//! #300: a sign-in status too long for the card's meta line wrapped alone, leaving the line above ending on a bare
//! "·". A separator travels with the item after it, so a wrapped status starts its line with its own "·".

use super::*;
use crate::workspace::login_status::{LoginStatus, Status};
use gpui::TestAppContext;

#[gpui::test]
fn a_wrapped_status_takes_its_separator_along(cx: &mut TestAppContext) {
    cx.update(init);
    let home = tempfile::tempdir().expect("tempdir");
    let account = Account {
        id: "acme".into(),
        label: "Acme".into(),
        provider: Provider::Claude,
        config_dir: home.path().join(".claude-acme"),
        gh_config_dir: None,
        ssh_agent: false,
    };
    let mut config = AccountsConfig::default();
    config.add_account(account.clone()).expect("add");
    let (_view, cx) =
        cx.add_window_view(|window, cx| Settings::new(None, config, None, window, cx));
    cx.update(|_, cx| {
        LoginStatus::shared(cx).update(cx, |l, _| {
            l.set_for_test(
                &account,
                Status::SignedIn(Some(
                    "someone.with.a.long.name@a-very-long-company-domain.example.com".into(),
                )),
            )
        });
    });
    cx.simulate_resize(gpui::size(gpui::px(900.), gpui::px(900.)));
    cx.run_until_parked();
    let line = cx.debug_bounds("provider-acme").expect("meta line drawn");
    let provider = cx
        .debug_bounds("provider-label-acme")
        .expect("provider name drawn");
    let status = cx.debug_bounds("login-status-acme").expect("status drawn");
    assert!(
        status.top() > provider.top(),
        "the long status should wrap at this width: provider {provider:?}, status {status:?}"
    );
    assert!(
        status.left() > line.left() + gpui::px(0.5),
        "the wrapped status starts its line, so its \"·\" was left ending the line above: line {line:?}, status {status:?}"
    );
}
