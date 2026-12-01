//! Acceptance (#157): every Settings page reads to a screen reader as it reads on screen.
//! - A section's and a row's description is a node of its own (Privacy's consent text was missing from the tree).
//! - With a Claude and a Codex account and two connected apps, no two controls share a role and a name, and no
//!   dropdown is named only by its value ("Default model" twice, "Ask", "Enter", "Every 5 minutes").

use super::*;
use crate::ui::test_support::snapshots;
use crate::workspace::outside_mcp::OutsideLive;
use gpui::TestAppContext;
use skyelab_core::outside_clients::{Kind, OutsideClient, OutsideSettings};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

fn account(id: &str, provider: Provider, dir: &Path) -> Account {
    Account {
        id: id.into(),
        label: id.to_uppercase(),
        config_dir: dir.join(format!(".config-{id}")),
        provider,
        gh_config_dir: Some(dir.join(format!(".gh-{id}"))),
        ssh_agent: false,
    }
}

fn client(id: &str, name: &str, account: &str, approved: bool) -> OutsideClient {
    OutsideClient {
        id: id.into(),
        name: name.into(),
        kind: Kind::Other,
        account: account.into(),
        token_hash: String::new(),
        approved,
        created_ms: 0,
    }
}

fn open(cx: &mut TestAppContext) -> (Entity<Settings>, &mut gpui::VisualTestContext) {
    cx.update(|cx| {
        init(cx);
    });
    let dir = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(dir.keep()).expect("canon");
    let config = AccountsConfig {
        accounts: vec![
            account("work", Provider::Claude, &root),
            account("lab", Provider::Codex, &root),
        ],
        ..Default::default()
    };
    let path = root.join("accounts.toml");
    config.save(&path).expect("save");
    let clients = OutsideSettings {
        clients: vec![
            client("skyc_aaaa", "Editor One", "work", true),
            client("skyc_bbbb", "Editor Two", "work", true),
            client("skyc_cccc", "Editor Three", "lab", false),
        ],
    };
    cx.update(|cx| {
        cx.set_global(OutsideLive {
            clients: Arc::new(Mutex::new(clients)),
            settings: root.join("settings.toml"),
            data: root.clone(),
        })
    });
    cx.add_window_view(|window, cx| {
        Settings::new(Some(path.clone()), config.clone(), None, window, cx)
    })
}

fn show(view: &Entity<Settings>, section: Section, cx: &mut gpui::VisualTestContext) {
    view.update_in(cx, |v, window, _| {
        v.section = section;
        window.refresh();
    });
    cx.run_until_parked();
}

#[gpui::test]
fn privacy_consent_text_is_in_the_tree(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    show(&view, Section::Privacy, cx);
    let snaps = cx.update(|window, _| snapshots(window));
    for text in [
        "Off unless you turn it on. Agents you run get DO_NOT_TRACK=1 either way.",
        crate::analytics::WHAT_IS_SENT,
    ] {
        assert!(
            snaps
                .iter()
                .any(|s| s.role() == Some(gpui::accesskit::Role::Label) && s.label() == Some(text)),
            "no text node reads {text:?}"
        );
    }
}

#[gpui::test]
fn no_settings_control_is_named_only_by_its_value_or_twice(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let mut problems = Vec::new();
    for section in Section::ALL {
        show(&view, section, cx);
        let snaps = cx.update(|window, _| snapshots(window));
        let mut seen: BTreeMap<(String, String), usize> = BTreeMap::new();
        for s in &snaps {
            let (Some(role), Some(label)) = (s.role(), s.label()) else {
                continue;
            };
            // Text nodes may repeat (two rows can share a hint); a control may not.
            if role != gpui::accesskit::Role::Label {
                *seen
                    .entry((format!("{role:?}"), label.to_owned()))
                    .or_default() += 1;
            }
            // A dropdown trigger (it reports open or closed) names what it sets, not only its value.
            if role == gpui::accesskit::Role::Button
                && s.expanded().is_some()
                && !label.contains(':')
            {
                problems.push(format!("{section:?}: dropdown named only {label:?}"));
            }
        }
        problems.extend(
            seen.into_iter()
                .filter(|(_, n)| *n > 1)
                .map(|((role, label), n)| format!("{section:?}: {n}× {role} {label:?}")),
        );
        if section == Section::ConnectedApps {
            for want in [
                "Revoke: Editor One for WORK",
                "Revoke: Editor Two for WORK",
                "Deny: Editor Three for LAB",
            ] {
                assert!(
                    snaps.iter().any(|s| s.label() == Some(want)),
                    "Connected apps: no control named {want:?}"
                );
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
