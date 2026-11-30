use super::*;
use crate::{Binding, Provider};

fn account(id: &str) -> Account {
    Account {
        id: id.into(),
        label: id.into(),
        config_dir: PathBuf::from(format!("/cfg/{id}")),
        provider: Provider::Claude,
        gh_config_dir: None,
        ssh_agent: false,
    }
}

#[test]
fn a_made_client_waits_and_keeps_only_the_hash() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let c = make(
        tmp.path(),
        "Claude\u{202e}Code",
        Kind::ClaudeCode,
        "work",
        7,
    )
    .expect("made");
    assert!(valid_id(&c.id), "{}", c.id);
    assert!(!c.approved);
    assert_eq!(c.name, "ClaudeCode", "bidi characters are cleaned");
    let token = read_token(&token_path(tmp.path(), &c.id)).expect("token");
    assert!(token.starts_with("skyc_") && token.len() == 69);
    assert!(same(&hash(&token), &c.token_hash));
    let saved = toml::to_string(&OutsideSettings {
        clients: vec![c.clone()],
    })
    .expect("toml");
    assert!(!saved.contains(&token), "settings never hold the token");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = |p: &Path| std::fs::metadata(p).expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode(&token_path(tmp.path(), &c.id)), 0o600);
        assert_eq!(mode(&tmp.path().join("outside")), 0o700);
    }
    remove_token(tmp.path(), &c.id);
    assert!(read_token(&token_path(tmp.path(), &c.id)).is_err());
}

#[test]
fn ids_names_and_token_files_are_checked() {
    assert!(valid_id("skyc_0123456789abcdef"));
    for bad in [
        "skyc_0123",
        "skyc_../../etc/pass",
        "SKYC_0123456789abcdef",
        "skyc_0123456789abcdeg",
    ] {
        assert!(!valid_id(bad), "{bad}");
    }
    assert_eq!(clean_name(&"x".repeat(200)).chars().count(), MAX_NAME);
    let tmp = tempfile::tempdir().expect("tempdir");
    let big = tmp.path().join("big.token");
    std::fs::write(&big, "skyc_".to_owned() + &"a".repeat(400)).expect("write");
    assert!(read_token(&big).is_err());
    #[cfg(unix)]
    {
        let real = tmp.path().join("real");
        std::fs::write(&real, "skyc_abc").expect("write");
        let link = tmp.path().join("link.token");
        std::os::unix::fs::symlink(&real, &link).expect("link");
        assert!(
            read_token(&link).is_err(),
            "a symlinked token file is refused"
        );
    }
}

#[test]
fn proof_needs_the_hash_and_the_nonce() {
    let p = proof("abc", "n1");
    assert_eq!(p.len(), 64);
    assert!(same(&p, &proof("abc", "n1")));
    assert!(!same(&p, &proof("abd", "n1")));
    assert!(!same(&p, &proof("abc", "n2")));
    assert!(!same("ab", "abc"));
}

#[test]
fn the_list_is_capped_approved_removed_and_pruned() {
    let mut s = OutsideSettings::default();
    for n in 0..MAX_CLIENTS {
        s.add(OutsideClient {
            id: format!("c{n}"),
            account: "work".into(),
            ..Default::default()
        })
        .expect("add");
    }
    assert!(s.add(OutsideClient::default()).is_err());
    assert!(s.approve("c1") && s.find("c1").expect("c1").approved);
    assert!(!s.approve("nope"));
    assert_eq!(s.remove("c1").map(|c| c.id), Some("c1".into()));
    s.clients[0].account = "gone".into();
    let gone = s.prune(&[account("work")]);
    assert_eq!(gone.len(), 1);
    assert!(s.clients.iter().all(|c| c.account == "work"));
}

#[test]
fn a_target_must_be_bound_to_the_clients_account() {
    // Real absolute folders (`/code/x` has no drive on Windows, and a relative path never resolves).
    let tmp = tempfile::tempdir().expect("tempdir");
    let root = std::fs::canonicalize(tmp.path()).expect("canonical");
    for d in ["work/app", "me", "loose"] {
        std::fs::create_dir_all(root.join(d)).expect("mkdir");
    }
    let config = AccountsConfig {
        accounts: vec![account("work"), account("me")],
        bindings: vec![
            Binding::new(root.join("work"), "work".into()),
            Binding::new(root.join("me"), "me".into()),
        ],
    };
    assert_eq!(
        check_target(&config, "work", &root.join("work/app")).map(|a| &a.id),
        Ok(&"work".to_owned())
    );
    let other = check_target(&config, "work", &root.join("me")).expect_err("other");
    assert!(other.contains("another account"), "{other}");
    let loose = check_target(&config, "work", &root.join("loose")).expect_err("unbound");
    assert!(loose.contains("never picks"), "{loose}");
}

#[test]
fn snippets_name_the_client_never_a_token() {
    for kind in Kind::ALL {
        let s = snippet(
            kind,
            "skyelab-work",
            "/bin/skyelab",
            "skyc_0123456789abcdef",
        );
        assert!(
            s.contains("mcp") && s.contains("--client") && s.contains("skyc_0123456789abcdef"),
            "{s}"
        );
    }
    assert!(
        snippet(Kind::ClaudeCode, "s", "/b", "i").starts_with("claude mcp add -s user s -- /b mcp")
    );
    assert!(snippet(Kind::Codex, "s", "/b", "i").starts_with("codex mcp add s -- /b mcp"));
}

#[test]
fn snippet_words_are_safe_in_a_shell() {
    assert_eq!(server_name("work"), "skyelab-work");
    assert_eq!(server_name("a;touch x$(id)"), "skyelab-a-touch-x--id-");
    assert_eq!(
        shell_word("/usr/local/bin/skyelab"),
        "/usr/local/bin/skyelab"
    );
    #[cfg(unix)]
    {
        assert_eq!(
            shell_word("/Users/Jo Smith/skyelab"),
            "'/Users/Jo Smith/skyelab'"
        );
        assert_eq!(
            shell_word("/Users/O'Neil/skyelab"),
            r"'/Users/O'\''Neil/skyelab'"
        );
    }
    let s = snippet(
        Kind::Codex,
        &server_name("a;b"),
        "/x y/skyelab",
        "skyc_0123456789abcdef",
    );
    assert!(!s.contains(';'), "{s}");
}

#[test]
fn a_new_client_takes_only_an_account_its_app_runs_on() {
    let mut codex = account("cx");
    codex.provider = crate::Provider::Codex;
    let config = AccountsConfig {
        accounts: vec![account("work"), codex],
        ..Default::default()
    };
    assert!(check_account(&config, Kind::ClaudeCode, "work").is_ok());
    assert!(check_account(&config, Kind::Codex, "cx").is_ok());
    assert!(
        check_account(&config, Kind::Other, "work").is_ok()
            && check_account(&config, Kind::Other, "cx").is_ok()
    );
    let err =
        check_account(&config, Kind::ClaudeCode, "cx").expect_err("Claude Code on a Codex account");
    assert!(err.contains("Codex account"), "{err}");
    assert!(check_account(&config, Kind::Codex, "work").is_err());
    assert!(check_account(&config, Kind::ClaudeCode, "gone").is_err());
}
