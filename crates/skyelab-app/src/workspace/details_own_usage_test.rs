//! #128: a thread's details card shows only that thread's own account usage. Other accounts' usage (their 5h and
//! weekly meters, even their names) never shows there; with no thread shown, the card shows no account's usage.

use super::details_panel::{AccountUsage, UsageWindow};
use super::*;
use crate::workspace::layout::ToggleThreadDetails;
use gpui::{px, size};
use skyelab_core::Provider;

fn usage(id: &str, label: &str, provider: Provider, now_ms: i64) -> AccountUsage {
    AccountUsage {
        id: id.into(),
        label: label.into(),
        provider,
        windows: vec![UsageWindow {
            label: "5h",
            used: 0.4,
            resets_at: Some(now_ms / 1000 + 3600),
            at_ms: now_ms,
        }],
        limited: None,
        limited_ms: None,
        refresh_error: None,
    }
}

const OTHERS: [(&str, &str, Provider); 3] = [
    ("beta", "beta", Provider::Claude),
    ("work", "Work", Provider::Codex),
    ("personal", "Personal", Provider::Codex),
];

fn all_rows() -> Vec<AccountUsage> {
    let now = crate::ui::now_ms();
    let mut rows: Vec<_> = OTHERS
        .iter()
        .map(|(id, label, p)| usage(id, label, *p, now))
        .collect();
    rows.push(usage("acme", "alpha", Provider::Claude, now));
    rows
}

#[gpui::test]
fn the_details_card_shows_only_the_threads_own_account(cx: &mut TestAppContext) {
    setup(cx);
    let f = fixture(true);
    let mut config = AccountsConfig::load(&f.accounts_path).expect("load");
    config.accounts[0].label = "alpha".into();
    for (id, label, provider) in OTHERS {
        config
            .add_account(Account {
                id: id.into(),
                label: label.into(),
                config_dir: f.account_dir.with_file_name(format!(".acct-{id}")),
                provider,
                gh_config_dir: None,
                ssh_agent: false,
            })
            .expect("add account");
    }
    config.save(&f.accounts_path).expect("save");
    let (ws, cx) = open_workspace(&f, cx);
    cx.simulate_resize(size(px(1600.), px(900.)));

    // No thread shown: no account's usage.
    cx.dispatch_action(ToggleThreadDetails);
    cx.run_until_parked();
    ws.update(cx, |ws, cx| {
        ws.details.update(cx, |d, cx| d.set_usage(all_rows(), cx))
    });
    cx.run_until_parked();
    for key in [
        "usage-name-acme",
        "usage-name-beta",
        "usage-name-work",
        "usage-name-personal",
    ] {
        assert!(
            cx.debug_bounds(key).is_none(),
            "OTHER_USAGE_SHOWN with no thread: {key}"
        );
    }

    let _thread = project_thread(&f, &ws, cx);
    if cx.debug_bounds("thread-details-card").is_none() {
        cx.dispatch_action(ToggleThreadDetails);
    }
    cx.run_until_parked();
    ws.update(cx, |ws, cx| {
        ws.details.update(cx, |d, cx| d.set_usage(all_rows(), cx))
    });
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("thread-details-card").is_some(),
        "precondition: the card is open"
    );
    assert!(
        cx.debug_bounds("usage-name-acme").is_some(),
        "the thread's own account shows"
    );
    for key in ["usage-name-beta", "usage-name-work", "usage-name-personal"] {
        assert!(cx.debug_bounds(key).is_none(), "OTHER_USAGE_SHOWN: {key}");
    }
}
