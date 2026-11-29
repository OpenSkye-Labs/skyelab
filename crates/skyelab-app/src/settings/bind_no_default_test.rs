//! Acceptance (#30): "Bind a folder to" never picks an account for the user, before or after a save; a pick the
//! user made survives saves while its account exists.

use super::*;
use crate::ui::test_support::snapshots;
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
fn no_account_is_picked_until_the_user_picks_one(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        init(cx);
    });
    let dir = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(dir.path()).expect("canon");
    let path = root.join("accounts.toml");
    let config = AccountsConfig {
        accounts: vec![account("first", &root), account("second", &root)],
        ..Default::default()
    };
    config.save(&path).expect("save");
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut v = Settings::new(Some(path.clone()), config.clone(), None, window, cx);
        v.section = Section::Projects;
        v
    });
    cx.run_until_parked();
    view.read_with(cx, |v, _| assert_eq!(v.binding_account, None, "on open"));

    let drawn = |cx: &mut gpui::VisualTestContext| {
        cx.run_until_parked();
        let snaps = cx.update(|window, _| snapshots(window));
        let find = |id: &str| {
            snaps
                .iter()
                .find(|s| {
                    s.path()
                        .last()
                        .is_some_and(|e| format!("{e:?}").contains(id))
                })
                .cloned()
                .unwrap_or_else(|| panic!("no {id} drawn"))
        };
        let menu = find("binding-account");
        let choose = find("bind-folder");
        (menu.label().map(str::to_owned), choose.disabled())
    };
    let (label, disabled) = drawn(cx);
    assert_eq!(
        label.as_deref(),
        Some("Account for new binding: Pick an account")
    );
    assert_eq!(disabled, Some(true), "Choose folder… waits for a pick");

    // A save (here: re-reading the file) still picks nothing.
    view.update_in(cx, |v, window, cx| v.set_config(config.clone(), window, cx));
    view.read_with(cx, |v, _| {
        assert_eq!(v.binding_account, None, "after a save")
    });

    // The user's pick survives a save while the account exists, and enables Choose folder….
    view.update(cx, |v, _| v.binding_account = Some("second".into()));
    view.update_in(cx, |v, window, cx| v.set_config(config.clone(), window, cx));
    view.read_with(cx, |v, _| {
        assert_eq!(v.binding_account.as_deref(), Some("second"))
    });
    assert_ne!(drawn(cx).1, Some(true), "a pick enables Choose folder…");
    let only_first = AccountsConfig {
        accounts: vec![account("first", &root)],
        ..Default::default()
    };
    view.update_in(cx, |v, window, cx| v.set_config(only_first, window, cx));
    view.read_with(cx, |v, _| {
        assert_eq!(v.binding_account, None, "its account is gone: no fallback")
    });
}
