//! Acceptance (#36): with two accounts and two folder bindings, no two controls on any Settings page share a role and
//! a name, so a screen reader user can tell which folder "Remove binding" removes and which account "Edit" edits.

use super::*;
use crate::ui::test_support::snapshots;
use gpui::TestAppContext;
use std::collections::BTreeMap;

fn account(id: &str, dir: &Path) -> Account {
    Account {
        id: id.into(),
        label: id.to_uppercase(),
        config_dir: dir.join(format!(".claude-{id}")),
        provider: skyelab_core::Provider::Claude,
        gh_config_dir: Some(dir.join(format!(".gh-{id}"))),
        ssh_agent: false,
    }
}

#[gpui::test]
fn no_two_settings_controls_share_a_name(cx: &mut TestAppContext) {
    cx.update(|cx| {
        init(cx);
    });
    let dir = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(dir.path()).expect("canon");
    let mut config = AccountsConfig {
        accounts: vec![account("first", &root), account("second", &root)],
        ..Default::default()
    };
    for (name, id) in [("alpha", "first"), ("beta", "second")] {
        let folder = root.join(name);
        std::fs::create_dir_all(&folder).expect("folder");
        skyelab_core::onboarding::bind_project(&mut config, &folder, id).expect("bind");
    }
    let path = root.join("accounts.toml");
    config.save(&path).expect("save");
    let (view, cx) = cx.add_window_view(|window, cx| {
        Settings::new(Some(path.clone()), config.clone(), None, window, cx)
    });
    let mut dupes = Vec::new();
    for section in Section::ALL {
        view.update_in(cx, |v, window, _| {
            v.section = section;
            window.refresh();
        });
        cx.run_until_parked();
        let mut seen: BTreeMap<(String, String), usize> = BTreeMap::new();
        let snaps = cx.update(|window, _| snapshots(window));
        if section == Section::Projects {
            // Unique is not enough: each row's button names its own folder.
            for folder in ["alpha", "beta"] {
                assert!(
                    snaps.iter().any(|s| s
                        .label()
                        .is_some_and(|l| l.starts_with("Remove binding") && l.contains(folder))),
                    "no Remove binding naming {folder}"
                );
            }
        }
        for s in snaps {
            if let (Some(role), Some(label)) = (s.role(), s.label()) {
                *seen
                    .entry((format!("{role:?}"), label.to_owned()))
                    .or_default() += 1;
            }
        }
        dupes.extend(
            seen.into_iter()
                .filter(|(_, n)| *n > 1)
                .map(|((role, label), n)| format!("{section:?}: {n}× {role} {label:?}")),
        );
    }
    assert!(
        dupes.is_empty(),
        "controls sharing a name:\n{}",
        dupes.join("\n")
    );
}
