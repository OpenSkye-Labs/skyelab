use super::*;
use crate::workspace::details_panel::UsageWindow;

fn account(id: &str, provider: Provider) -> Account {
    Account {
        id: id.into(),
        label: format!("{id} label"),
        provider,
        config_dir: PathBuf::from("/Users/someone/.claude-secret-dir"),
        gh_config_dir: Some(PathBuf::from("/Users/someone/gh-secret-dir")),
        ssh_agent: false,
    }
}

#[test]
fn the_set_names_accounts_sign_in_and_limits_but_no_paths_or_emails() {
    let accounts = [
        account("work", Provider::Claude),
        account("codex", Provider::Codex),
    ];
    let usage = [AccountUsage {
        id: "work".into(),
        label: "work label".into(),
        provider: Provider::Claude,
        windows: vec![UsageWindow {
            label: "5h",
            used: 0.426,
            resets_at: Some(99),
            at_ms: 5,
        }],
        limited: Some(Some(1234)),
        limited_ms: Some(1),
        refresh_error: None,
    }];
    let login = |a: &Account| {
        signed_in(Some(&match a.provider {
            Provider::Claude => Status::SignedIn(Some("someone@example.com".into())),
            _ => Status::SignedOut,
        }))
    };
    let r = build(&Inputs {
        accounts: &accounts,
        signed_in: &login,
        usage: &usage,
        versions: &[Some("2.1.0 (Claude Code)".into()), None, None, None],
        codex_models: &[],
        now_ms: 1000,
    });

    let work = &r.accounts[0];
    assert_eq!(
        (work.id.as_str(), work.provider.as_str()),
        ("work", "claude")
    );
    assert_eq!(work.signed_in, Some(true));
    assert_eq!(work.usage[0].label, "5h");
    assert_eq!(work.usage[0].used_percent, 43);
    assert!(work.limited);
    assert_eq!(work.limited_until, Some(1234));
    assert_eq!(r.accounts[1].signed_in, Some(false));
    assert!(r.accounts[1].usage.is_empty());

    let claude = &r.providers[0];
    assert_eq!(claude.kind, "claude");
    assert_eq!(claude.version.as_deref(), Some("2.1.0 (Claude Code)"));
    assert!(
        claude
            .models
            .iter()
            .any(|m| m.id == "opus" && !m.efforts.is_empty())
    );
    assert!(claude.permission_modes.contains(&"plan".to_owned()));
    assert_eq!(r.providers[1].version, None, "codex not installed");

    let wire = serde_json::to_string(&r).expect("serializes");
    for secret in ["/Users/someone", "secret-dir", "someone@example.com"] {
        assert!(!wire.contains(secret), "{secret} went out: {wire}");
    }
}

#[test]
fn an_unfinished_sign_in_check_is_unknown() {
    assert_eq!(signed_in(None), None);
    assert_eq!(signed_in(Some(&Status::Checking)), None);
    assert_eq!(signed_in(Some(&Status::Unknown("boom".into()))), None);
}
