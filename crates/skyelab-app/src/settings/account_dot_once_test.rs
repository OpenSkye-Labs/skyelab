//! #254: an account card drew the account's color dot twice (on the provider tile and again before the provider name).
//! The tile keeps it; the meta line starts with the provider name.

use super::*;
use gpui::TestAppContext;

#[gpui::test]
fn the_card_draws_the_account_dot_once(cx: &mut TestAppContext) {
    cx.update(init);
    let home = tempfile::tempdir().expect("tempdir");
    let mut config = AccountsConfig::default();
    config
        .add_account(Account {
            id: "acme".into(),
            label: "Acme".into(),
            provider: Provider::Claude,
            config_dir: home.path().join(".claude-acme"),
            gh_config_dir: None,
            ssh_agent: false,
        })
        .expect("add");
    let (_view, cx) =
        cx.add_window_view(|window, cx| Settings::new(None, config, None, window, cx));
    cx.run_until_parked();
    let line = cx
        .debug_bounds("provider-acme")
        .expect("the card's meta line is drawn");
    let name = cx
        .debug_bounds("provider-label-acme")
        .expect("the provider's name is drawn on the meta line");
    assert!(
        (name.left() - line.left()).abs() < gpui::px(0.5),
        "something (a second account dot) is drawn before the provider name: line {line:?}, name {name:?}"
    );
}
