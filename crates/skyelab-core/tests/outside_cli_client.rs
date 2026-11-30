//! Criterion 1: the `skyelab` CLI's client kind, and which client it picks: never a default, never another kind's
//! token, never an id that isn't one.

use skyelab_core::Provider;
use skyelab_core::outside_clients::{
    Kind, OutsideClient, OutsideSettings, cli_client, cli_snippet,
};

fn client(id: &str, kind: Kind, account: &str, created_ms: i64) -> OutsideClient {
    OutsideClient {
        id: id.into(),
        name: kind.label().into(),
        kind,
        account: account.into(),
        token_hash: "0".repeat(64),
        approved: true,
        created_ms,
    }
}

const WORK: &str = "skyc_00000000000000a1";
const WORK_NEW: &str = "skyc_00000000000000a2";
const ME: &str = "skyc_00000000000000b1";
const CLAUDE: &str = "skyc_00000000000000c1";

fn settings(clients: Vec<OutsideClient>) -> OutsideSettings {
    OutsideSettings { clients }
}

#[test]
fn the_cli_kind_is_terminal_and_takes_any_provider() {
    assert_eq!(Kind::Cli.label(), "Terminal (skyelab CLI)");
    assert!(Kind::ALL.contains(&Kind::Cli));
    for p in [Provider::Claude, Provider::Codex] {
        assert!(Kind::Cli.accepts(p), "{p:?}");
    }
    let toml = toml::to_string(&settings(vec![client(WORK, Kind::Cli, "work", 1)])).expect("toml");
    assert!(toml.contains("kind = \"cli\""), "{toml}");
    let back: OutsideSettings = toml::from_str(&toml).expect("parse");
    assert_eq!(back.clients[0].kind, Kind::Cli);
}

#[test]
fn the_cli_snippet_is_a_first_command_with_no_secret() {
    let s = cli_snippet("/opt/sky/skyelab", "work");
    assert_eq!(s, "/opt/sky/skyelab project list --account work");
    let spaced = cli_snippet("/Applications/Sky Lab.app/skyelab", "my acct");
    if cfg!(windows) {
        assert!(
            spaced.starts_with("\"/Applications/Sky Lab.app/skyelab\" "),
            "{spaced}"
        );
    } else {
        assert!(
            spaced.starts_with("'/Applications/Sky Lab.app/skyelab' "),
            "{spaced}"
        );
    }
    assert!(
        spaced.ends_with(" 'my acct'") || spaced.ends_with(" \"my acct\""),
        "{spaced}"
    );
    assert!(!s.contains("skyc_"), "no client id or token needed: {s}");
}

#[test]
fn an_account_flag_picks_that_accounts_newest_cli_client() {
    let s = settings(vec![
        client(WORK, Kind::Cli, "work", 1),
        client(WORK_NEW, Kind::Cli, "work", 2),
        client(ME, Kind::Cli, "me", 3),
    ]);
    assert_eq!(
        cli_client(&s, Some("work"), None).expect("work").id,
        WORK_NEW
    );
    assert_eq!(
        cli_client(&s, Some("me"), Some("work"))
            .expect("flag wins")
            .id,
        ME
    );
}

#[test]
fn an_unknown_account_is_never_given_another_client() {
    let s = settings(vec![client(WORK, Kind::Cli, "work", 1)]);
    let err = cli_client(&s, Some("nope"), None).expect_err("no client for nope");
    assert!(err.contains("nope") && err.contains("revoked"), "{err}");
    assert!(err.contains("Settings → Connected apps"), "{err}");
}

#[test]
fn without_a_flag_the_folders_binding_decides() {
    let s = settings(vec![
        client(WORK, Kind::Cli, "work", 1),
        client(ME, Kind::Cli, "me", 2),
    ]);
    assert_eq!(cli_client(&s, None, Some("me")).expect("me").id, ME);
    let err = cli_client(&s, None, Some("other")).expect_err("other has none");
    assert!(err.contains("other"), "{err}");
}

#[test]
fn an_unbound_folder_takes_only_the_only_cli_client() {
    let one = settings(vec![client(WORK, Kind::Cli, "work", 1)]);
    assert_eq!(cli_client(&one, None, None).expect("only one").id, WORK);
    let two = settings(vec![
        client(WORK, Kind::Cli, "work", 1),
        client(ME, Kind::Cli, "me", 2),
    ]);
    let err = cli_client(&two, None, None).expect_err("two: ask");
    assert!(
        err.contains("work") && err.contains("me") && err.contains("--account"),
        "{err}"
    );
    assert!(cli_client(&settings(vec![]), None, None).is_err());
}

#[test]
fn other_kinds_and_bad_ids_are_never_picked() {
    let s = settings(vec![
        client(CLAUDE, Kind::ClaudeCode, "work", 1),
        client("../../x", Kind::Cli, "work", 2),
    ]);
    assert!(cli_client(&s, Some("work"), None).is_err());
    assert!(cli_client(&s, None, Some("work")).is_err());
    assert!(cli_client(&s, None, None).is_err());
}
