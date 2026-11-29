//! Acceptance (#31): Test a folder's "No account" result binds the tested path in place, to the account picked from
//! its Bind to… menu, and an unbindable path shows the core's error and saves nothing.

use super::*;
use crate::ui::test_support::snapshots;
use gpui::{TestAppContext, VisualTestContext};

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

fn type_path(view: &Entity<Settings>, text: &str, cx: &mut VisualTestContext) {
    let input = view.read_with(cx, |v, _| v.test_input.clone());
    let text = text.to_string();
    input.update_in(cx, |s, window, cx| s.set_value(text, window, cx));
    // A programmatic set_value sends no change event: refresh as a keystroke would.
    view.update(cx, |v, cx| {
        v.refresh_fs(cx);
        cx.notify();
    });
    cx.run_until_parked();
}

#[gpui::test]
fn the_tested_path_binds_in_place(cx: &mut TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        init(cx);
    });
    let dir = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(dir.path()).expect("canon");
    let path = root.join("accounts.toml");
    let api = root.join("api");
    std::fs::create_dir_all(&api).expect("mkdir");
    let config = AccountsConfig {
        accounts: vec![account("work", &root), account("home", &root)],
        ..Default::default()
    };
    config.save(&path).expect("save");
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut v = Settings::new(Some(path.clone()), config, None, window, cx);
        v.section = Section::Projects;
        v
    });
    type_path(&view, api.to_str().expect("utf-8"), cx);
    view.read_with(cx, |v, _| {
        assert_eq!(v.test_path.as_deref(), Some(api.as_path()));
        assert_eq!(v.test_result, Some(None), "precondition: No account");
    });
    let drawn = cx.update(|window, _| snapshots(window));
    assert!(
        drawn
            .iter()
            .any(|s| s.label() == Some("Bind this folder to an account")),
        "a Bind to… menu next to the No account result"
    );

    view.update_in(cx, |v, window, cx| {
        v.bind_tested(
            &BindTested {
                path: api.clone(),
                real: api.clone(),
                account: "home".into(),
            },
            window,
            cx,
        )
    });
    cx.run_until_parked();
    let saved = AccountsConfig::load(&path).expect("load");
    assert_eq!(saved.resolve(&api).map(|a| a.id.as_str()), Some("home"));
    view.read_with(cx, |v, _| {
        assert_eq!(
            v.test_result
                .as_ref()
                .and_then(|r| r.as_ref())
                .map(|a| a.id.as_str()),
            Some("home"),
            "the result now reads Runs as HOME"
        );
        assert_eq!(v.error, None);
    });

    // A relative path can't be bound: the core's error shows, nothing is saved.
    view.update_in(cx, |v, window, cx| {
        v.bind_tested(
            &BindTested {
                path: "relative/dir".into(),
                real: "relative/dir".into(),
                account: "work".into(),
            },
            window,
            cx,
        )
    });
    assert!(view.read_with(cx, |v, _| v.error.is_some()));
    assert_eq!(AccountsConfig::load(&path).expect("load"), saved);
}
