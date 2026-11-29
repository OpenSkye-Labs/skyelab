//! Acceptance (#31, criterion 4): Bind to… refuses a tested path that isn't an existing folder (missing, a file), and
//! one that leads to another folder than when it was tested; each shows an error and saves nothing.

use super::*;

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
fn a_missing_tested_path_is_not_bound(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        init(cx);
    });
    let dir = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(dir.path()).expect("canon");
    let path = root.join("accounts.toml");
    let file = root.join("a-file");
    std::fs::write(&file, "x").expect("file");
    let config = AccountsConfig {
        accounts: vec![account("work", &root)],
        ..Default::default()
    };
    config.save(&path).expect("save");
    let (view, cx) = cx.add_window_view(|window, cx| {
        let mut v = Settings::new(Some(path.clone()), config, None, window, cx);
        v.section = Section::Projects;
        v
    });
    for bad in [root.join("typo"), file] {
        view.update_in(cx, |v, window, cx| {
            v.error = None;
            v.bind_tested(
                &BindTested {
                    path: bad.clone(),
                    real: bad.clone(),
                    account: "work".into(),
                },
                window,
                cx,
            )
        });
        cx.run_until_parked();
        let saved = AccountsConfig::load(&path).expect("load");
        assert!(
            saved.bindings.is_empty(),
            "MISSING_FOLDER_WAS_BOUND: {:?}",
            saved.bindings
        );
        assert!(
            view.read_with(cx, |v, _| v.error.is_some()),
            "the refusal shows"
        );
    }
}

/// A link tested while it led to `a`, then pointed at `b`: Bind to… refuses instead of binding `b` unseen.
#[cfg(unix)]
#[gpui::test]
fn a_tested_link_that_now_leads_elsewhere_is_not_bound(cx: &mut gpui::TestAppContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        init(cx);
    });
    let dir = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(dir.path()).expect("canon");
    let path = root.join("accounts.toml");
    let (a, b, link) = (root.join("a"), root.join("b"), root.join("link"));
    std::fs::create_dir_all(&a).expect("mkdir");
    std::fs::create_dir_all(&b).expect("mkdir");
    std::os::unix::fs::symlink(&a, &link).expect("link");
    let config = AccountsConfig {
        accounts: vec![account("work", &root)],
        ..Default::default()
    };
    config.save(&path).expect("save");
    let (view, cx) = cx
        .add_window_view(|window, cx| Settings::new(Some(path.clone()), config, None, window, cx));
    std::fs::remove_file(&link).expect("unlink");
    std::os::unix::fs::symlink(&b, &link).expect("relink");
    view.update_in(cx, |v, window, cx| {
        v.bind_tested(
            &BindTested {
                path: link.clone(),
                real: a.clone(),
                account: "work".into(),
            },
            window,
            cx,
        )
    });
    cx.run_until_parked();
    assert!(
        AccountsConfig::load(&path)
            .expect("load")
            .bindings
            .is_empty(),
        "RETARGETED_LINK_WAS_BOUND"
    );
    assert!(view.read_with(cx, |v, _| v.error.is_some()));
}
