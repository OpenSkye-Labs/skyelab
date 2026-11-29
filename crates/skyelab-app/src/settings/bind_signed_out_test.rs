//! Acceptance (#30): the account menus on Folder bindings mark an account whose sign-in check said "signed out".

use super::*;
use crate::workspace::login_status::{LoginStatus, Status};
use gpui::TestAppContext;

fn account(id: &str, dir: &Path) -> Account {
    Account {
        id: id.into(),
        label: id.to_uppercase(),
        config_dir: dir.join(format!(".claude-{id}")),
        provider: skyelab_core::Provider::Claude,
        gh_config_dir: None,
        ssh_agent: false,
    }
}

#[gpui::test]
fn a_signed_out_account_is_marked_in_the_menu(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        init(cx);
    });
    let dir = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(dir.path()).expect("canon");
    let (out, ok, unchecked) = (
        account("out", &root),
        account("ok", &root),
        account("new", &root),
    );
    let config = AccountsConfig {
        accounts: vec![out.clone(), ok.clone(), unchecked],
        ..Default::default()
    };
    let (view, cx) = cx.add_window_view(|window, cx| {
        Settings::new(Some(root.join("accounts.toml")), config, None, window, cx)
    });
    cx.update(|_, cx| {
        let login = LoginStatus::shared(cx);
        login.update(cx, |l, _| {
            l.set_for_test(&out, Status::SignedOut);
            l.set_for_test(&ok, Status::SignedIn(Some("me@example.com".into())));
        });
    });
    let choices = view.read_with(cx, |v, cx| v.binding_choices(cx));
    let shown: Vec<_> = choices
        .iter()
        .map(|(label, id)| (label.to_string(), id.to_string()))
        .collect();
    assert_eq!(
        shown,
        [
            ("OUT · Not signed in".to_string(), "out".to_string()),
            ("OK".to_string(), "ok".to_string()),
            ("NEW".to_string(), "new".to_string()),
        ]
    );
}
