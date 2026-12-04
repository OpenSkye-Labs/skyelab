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
        spend: &[],
        versions: &[Some("2.1.0 (Claude Code)".into()), None, None, None],
        codex_models: &[],
        listed: &Default::default(),
        now_ms: 1000,
        secret: Some(""),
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

/// QA (R3): a serving machine nobody looks at (a headless Mac mini) checks sign-in and asks for limits while another
/// machine watches it, on the local Usage view's schedule: a second round right after asks the CLI nothing more.
#[cfg(unix)] // the fake agent is a shell script
#[gpui::test]
fn a_watched_machine_keeps_sign_in_and_limits_fresh(cx: &mut gpui::TestAppContext) {
    cx.executor().allow_parking(); // the fake CLI runs on background threads
    let cx = cx.add_empty_window();
    let dir = tempfile::tempdir().expect("dir");
    let config_dir = dir.path().join(".claude-work");
    std::fs::create_dir_all(&config_dir).expect("account dir");
    std::fs::write(config_dir.join("fake-login"), "someone@example.com").expect("login");
    std::fs::write(
        config_dir.join("fake-usage.json"),
        r#"{"rate_limits_available":true,"rate_limits":{"five_hour":{"utilization":42,"resets_at":"2099-01-01T00:00:00Z"}}}"#,
    )
    .expect("usage");
    let accounts = [Account {
        config_dir: config_dir.clone(),
        gh_config_dir: None,
        ..account("work", Provider::Claude)
    }];
    let fake = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake-claude.sh");
    let bins = Bins {
        claude: fake,
        codex: "/nonexistent/codex".into(),
        cursor: "/nonexistent/cursor-agent".into(),
        antigravity: "/nonexistent/antigravity".into(),
    };
    let store: crate::workspace::SharedStore = Arc::new(Mutex::new(
        skyelab_store::Store::open_in_memory().expect("store"),
    ));
    cx.update(|_, cx| keep_fresh(&accounts, &bins, &store, cx));
    crate::test_wait::wait_until(cx, "sign-in and limits", |cx| {
        let signed = cx.update(|_, cx| {
            signed_in(LoginStatus::shared(cx).read(cx).get(&accounts[0])) == Some(true)
        });
        let read = !store
            .lock()
            .expect("store")
            .usage_readings("work")
            .expect("readings")
            .is_empty();
        signed && read
    });
    cx.update(|_, cx| keep_fresh(&accounts, &bins, &store, cx));
    cx.run_until_parked();
    let calls = std::fs::read_to_string(config_dir.join("fake-usage.calls")).expect("asked");
    assert_eq!(
        calls.lines().count(),
        1,
        "asked once, not again right after"
    );
}

/// QA (R3): a watched machine checks sign-in at most every 5 minutes (the usage poll's cadence), not on every 15 s
/// tick past the 60 s an open Settings page allows: a tick two minutes after the last answer asks nothing.
#[gpui::test]
fn a_watched_tick_soon_after_asks_no_sign_in_again(cx: &mut gpui::TestAppContext) {
    let accounts = [account("work", Provider::Claude)];
    let bins = Bins {
        claude: "/nonexistent/claude".into(),
        codex: "/nonexistent/codex".into(),
        cursor: "/nonexistent/cursor-agent".into(),
        antigravity: "/nonexistent/antigravity".into(),
    };
    cx.update(|cx| {
        let login = LoginStatus::shared(cx);
        login.update(cx, |l, _| {
            l.set_for_test(&accounts[0], Status::SignedIn(None));
            l.age_for_test(&accounts[0], Duration::from_secs(120));
        });
        refresh_logins(&accounts, &bins, cx);
        assert!(
            !login.read(cx).checking(&accounts[0]),
            "two minutes old: not asked again"
        );
        login.update(cx, |l, _| {
            l.age_for_test(&accounts[0], Duration::from_secs(6 * 60))
        });
        refresh_logins(&accounts, &bins, cx);
        assert!(
            login.read(cx).checking(&accounts[0]),
            "past five minutes: asked"
        );
    });
}

/// What another machine sends is cleaned of every character this app treats as hidden text anywhere else.
#[test]
fn bounded_strips_every_hidden_character() {
    let hidden = (0..=0x10FFFF_u32)
        .filter_map(char::from_u32)
        .filter(|&c| skyelab_core::hidden_text::invisible(c));
    for c in hidden {
        let one = MachineResources {
            accounts: vec![AccountInfo {
                label: format!("a{c}b"),
                ..AccountInfo::default()
            }],
            ..MachineResources::default()
        };
        assert_eq!(
            one.bounded().accounts[0].label,
            "ab",
            "U+{:04X} survived",
            c as u32
        );
    }
}

/// Security first: a label that holds an email address never leaves this machine; its id goes in its place.
#[test]
fn a_label_with_an_email_goes_out_as_the_account_id() {
    let mut a = account("work", Provider::Claude);
    a.label = "someone@example.com".into();
    let r = build(&Inputs {
        accounts: &[a],
        signed_in: &|_| None,
        usage: &[],
        spend: &[],
        versions: &[],
        codex_models: &[],
        listed: &Default::default(),
        now_ms: 0,
        secret: Some(""),
    });
    assert_eq!(r.accounts[0].label, "work");
    let wire = serde_json::to_string(&r).expect("serializes");
    assert!(!wire.contains('@'), "{wire}");
}

/// Security first: an account whose id is an email goes out with an opaque keyed id and a neutral name, so nothing in
/// the set carries an address.
#[test]
fn an_email_id_goes_out_opaque() {
    let mut a = account("someone@example.com", Provider::Codex);
    a.label = "someone@example.com".into();
    let r = build(&Inputs {
        accounts: &[a],
        signed_in: &|_| None,
        usage: &[],
        spend: &[],
        versions: &[],
        codex_models: &[],
        listed: &Default::default(),
        now_ms: 0,
        secret: Some("test-secret-test-secret-test-sec"),
    });
    let wire = serde_json::to_string(&r).expect("serializes");
    assert!(!wire.contains('@'), "{wire}");
    assert!(
        r.accounts[0].id.starts_with("acct-"),
        "{:?}",
        r.accounts[0].id
    );
    assert_eq!(r.accounts[0].label, "Codex account");
}

/// Fail closed: with no secret to key it (no system randomness), an email-shaped account is left out, never sent.
#[test]
fn with_no_secret_an_email_id_is_left_out() {
    let accounts = [
        account("someone@example.com", Provider::Claude),
        account("work", Provider::Claude),
    ];
    let r = build(&Inputs {
        accounts: &accounts,
        signed_in: &|_| None,
        usage: &[],
        spend: &[],
        versions: &[],
        codex_models: &[],
        listed: &Default::default(),
        now_ms: 0,
        secret: None,
    });
    let ids: Vec<&str> = r.accounts.iter().map(|a| a.id.as_str()).collect();
    assert_eq!(ids, ["work"]);
    assert!(!serde_json::to_string(&r).expect("serializes").contains('@'));
}

/// What each account's turns cost here goes out per day (today as 0), so another machine's Usage page shows it.
#[test]
fn each_account_publishes_its_daily_spend_today_first() {
    use skyelab_store::usage::{DAYS, UsageDay};
    let accounts = [
        account("work", Provider::Claude),
        account("idle", Provider::Claude),
    ];
    let day = |day, cost_usd, turns| UsageDay {
        account_id: "work".into(),
        project_id: 1,
        day,
        cost_usd,
        input: 10,
        output: 5,
        turns,
    };
    // Two projects today, one turn three days ago.
    let spend = [
        day(DAYS - 1, 0.1246, 1),
        day(DAYS - 1, 0.5, 2),
        day(DAYS - 4, 1.0, 1),
    ];
    let r = build(&Inputs {
        accounts: &accounts,
        signed_in: &|_| None,
        usage: &[],
        spend: &spend,
        versions: &[],
        codex_models: &[],
        listed: &Default::default(),
        now_ms: 0,
        secret: Some(""),
    });
    let work = &r.accounts[0].spend;
    assert_eq!(work.len(), 2, "{work:?}");
    assert_eq!(
        (work[0].days_ago, work[0].cost_micros, work[0].turns),
        (0, 624_600, 3)
    );
    assert_eq!(
        (work[1].days_ago, work[1].cost_micros, work[1].tokens),
        (3, 1_000_000, 15)
    );
    assert!(
        r.accounts[1].spend.is_empty(),
        "an account with no turns sends none"
    );
}

/// Account B's Cursor listing is pending (or failed) while A's is in: neither the provider-wide list nor B's own
/// thread offers A's models, which B would refuse on submit. Only "Account default" (no named model) is left.
#[test]
fn b_pending_a_listed_offers_b_only_the_default() {
    let accounts = [
        account("a", Provider::Cursor),
        account("b", Provider::Cursor),
    ];
    let mut listed = crate::machine_models::KnownListed::default();
    let auto = ModelInfo {
        id: "auto".into(),
        label: "Auto".into(),
        efforts: vec![],
        default_effort: None,
        is_default: true,
    };
    listed.listed("a", Provider::Cursor, Ok(vec![auto]));
    let r = build(&Inputs {
        accounts: &accounts,
        signed_in: &|_| None,
        usage: &[],
        spend: &[],
        versions: &[],
        codex_models: &[],
        listed: &listed,
        now_ms: 0,
        secret: Some(""),
    });
    let cursor = r
        .providers
        .iter()
        .find(|p| p.kind == "cursor")
        .expect("cursor");
    assert!(
        cursor.models.is_empty(),
        "provider-wide: {:?}",
        cursor.models
    );
    let b = r.accounts.iter().find(|x| x.label == "b label").expect("b");
    let ids = |m: Vec<ModelInfo>| m.into_iter().map(|m| m.id).collect::<Vec<_>>();
    assert!(
        ids(thread_models(
            Some(&r),
            Some(&b.id),
            Some(Provider::Cursor),
            true
        ))
        .is_empty()
    );
    // Even if the provider's list names a model, B's own (pending) list is what its thread offers.
    let mut r2 = r.clone();
    let i = r2
        .providers
        .iter()
        .position(|p| p.kind == "cursor")
        .expect("cursor");
    r2.providers[i].models = r2
        .accounts
        .iter()
        .find(|x| x.label == "a label")
        .expect("a")
        .models
        .clone();
    assert!(thread_models(Some(&r2), Some(&b.id), Some(Provider::Cursor), true).is_empty());
    // An older machine (no per-account lists) still offers its provider's.
    assert_eq!(
        ids(thread_models(
            Some(&r2),
            Some(&b.id),
            Some(Provider::Cursor),
            false
        )),
        ["auto"]
    );
    // A's own thread still offers A's list.
    let a = r.accounts.iter().find(|x| x.label == "a label").expect("a");
    assert_eq!(
        ids(thread_models(
            Some(&r),
            Some(&a.id),
            Some(Provider::Cursor),
            true
        )),
        ["auto"]
    );
}
