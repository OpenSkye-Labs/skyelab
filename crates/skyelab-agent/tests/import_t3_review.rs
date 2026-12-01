//! Review findings on the T3 import: inputs that once picked the wrong account, offered a session that isn't the
//! account's, or kept rows T3 had dropped.

#[path = "common/t3_fixture.rs"]
mod t3_fixture;

use skyelab_agent::import::t3::{self, Snapshot, ThreadPlan};
use skyelab_core::{Account, AccountsConfig, Provider};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use t3_fixture as fx;

const ID: &str = "0b9d6f9e-1111-4c4c-8a8a-000000000001";

struct Rig {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    state: PathBuf,
    db: rusqlite::Connection,
    work: PathBuf,
    alpha: PathBuf,
}

fn rig(settings: serde_json::Value) -> Rig {
    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path().canonicalize().expect("real tmp");
    let work = home.join("acct-work");
    let alpha = home.join("code/alpha");
    for d in [&work, &alpha] {
        std::fs::create_dir_all(d).expect("dir");
    }
    let state = fx::state_dir(&home);
    fx::settings(&state, &settings.to_string());
    let db = fx::open(&state);
    fx::project(&db, "p", "alpha", &alpha, "[]");
    Rig {
        _tmp: tmp,
        home,
        state,
        db,
        work,
        alpha,
    }
}

fn account(id: &str, provider: Provider, dir: &Path) -> Account {
    Account {
        id: id.into(),
        label: id.into(),
        provider,
        config_dir: dir.to_path_buf(),
        gh_config_dir: None,
        ssh_agent: false,
    }
}

impl Rig {
    fn read(&self) -> anyhow::Result<Snapshot> {
        t3::read(&self.state, &self.home.join("scratch"))
    }

    fn plan(&self, accounts: Vec<Account>) -> Vec<t3::ProjectPlan> {
        let config = AccountsConfig {
            accounts,
            bindings: Vec::new(),
        };
        let snap = self.read().expect("read");
        let picks = HashMap::from([(self.alpha.clone(), "work".to_owned())]);
        t3::plan(&snap, &config, &self.home, &picks, &[])
    }
}

fn work_instance(home: &str) -> serde_json::Value {
    serde_json::json!({ "providerInstances": {
        "claude-work": { "driver": "claudeAgent", "config": { "homePath": home } },
    }})
}

#[test]
fn a_tilde_or_padded_home_path_finds_its_account() {
    let r = rig(work_instance(" ~/acct-work "));
    fx::thread(
        &r.db,
        "t",
        "p",
        "t",
        ("claude-work", "claudeAgent"),
        None,
        false,
    );
    let snap = r.read().expect("read");
    let config = AccountsConfig {
        accounts: vec![account("work", Provider::Claude, &r.work)],
        bindings: Vec::new(),
    };
    let plan = t3::plan(&snap, &config, &r.home, &HashMap::new(), &[]);
    assert_eq!(plan[0].suggested.as_deref(), Some("work"));
}

#[test]
fn an_instance_whose_env_sets_its_dir_matches_no_account() {
    let r = rig(serde_json::json!({ "providerInstances": { "claudeAgent": {
        "driver": "claudeAgent", "config": {},
        "environment": [{ "name": "CLAUDE_CONFIG_DIR", "value": "/elsewhere", "sensitive": false }] } } }));
    let default = r.home.join(".claude");
    std::fs::create_dir_all(&default).expect("dir");
    fx::thread(
        &r.db,
        "t",
        "p",
        "t",
        ("claudeAgent", "claudeAgent"),
        None,
        false,
    );
    let snap = r.read().expect("read");
    assert!(
        snap.instances.iter().all(|i| i.home.is_none()),
        "the env value is never read"
    );
    let config = AccountsConfig {
        accounts: vec![account("default", Provider::Claude, &default)],
        bindings: Vec::new(),
    };
    let plan = t3::plan(&snap, &config, &r.home, &HashMap::new(), &[]);
    assert_eq!(plan[0].suggested, None, "not the ~/.claude account");
}

#[test]
fn a_settings_file_that_cant_be_read_whole_is_refused() {
    let r = rig(work_instance("/x"));
    std::fs::write(r.state.join("settings.json"), "{ not json").expect("write");
    assert!(r.read().is_err(), "invalid settings.json");
    let huge = format!(
        "{{\"pad\":\"{}\",\"providerInstances\":{{}}}}",
        "x".repeat(5 << 20)
    );
    std::fs::write(r.state.join("settings.json"), huge).expect("write");
    let err = r.read().expect_err("too large").to_string();
    assert!(err.contains("too large"), "{err}");
    std::fs::remove_file(r.state.join("settings.json")).expect("remove");
    assert!(r.read().is_ok(), "no settings.json at all is fine");
}

#[test]
fn a_project_at_the_home_folder_is_never_suggested() {
    let r = rig(work_instance(""));
    let settings = serde_json::json!({ "providerInstances": {
        "claude-work": { "driver": "claudeAgent", "config": { "homePath": r.work } },
    }});
    fx::settings(&r.state, &settings.to_string());
    fx::project(&r.db, "p-home", "my-app", &r.home, "[]");
    fx::thread(
        &r.db,
        "t",
        "p-home",
        "t",
        ("claude-work", "claudeAgent"),
        None,
        false,
    );
    let snap = r.read().expect("read");
    let config = AccountsConfig {
        accounts: vec![account("work", Provider::Claude, &r.work)],
        bindings: Vec::new(),
    };
    let plan = t3::plan(&snap, &config, &r.home, &HashMap::new(), &[]);
    let home = plan.iter().find(|p| p.root == r.home).expect("home row");
    assert_eq!(home.suggested, None);
    assert_eq!(home.account, None, "so it isn't ticked for import");
}

/// `alpha`'s one thread on `claude-work` with a session; `settings` points `claude-work` at Work's dir.
fn one_session(r: &Rig) {
    let settings = serde_json::json!({ "providerInstances": {
        "claude-work": { "driver": "claudeAgent", "config": { "homePath": r.work } },
        "claude-other": { "driver": "claudeAgent", "config": { "homePath": r.home.join("other") } },
    }});
    fx::settings(&r.state, &settings.to_string());
}

#[test]
fn a_session_recorded_on_another_instance_is_not_this_threads() {
    let r = rig(work_instance(""));
    one_session(&r);
    fx::thread(
        &r.db,
        "t",
        "p",
        "t",
        ("claude-work", "claudeAgent"),
        Some(ID),
        false,
    );
    // Its active provider thread says it ran on claude-other.
    r.db.execute(
        "UPDATE orchestration_v2_projection_provider_threads SET provider_instance_id = 'claude-other',
           provider = 'claude-other' WHERE thread_id = 't'",
        [],
    )
    .expect("update");
    fx::claude_session(&r.work, &r.alpha, ID);
    let plan = r.plan(vec![account("work", Provider::Claude, &r.work)]);
    assert!(matches!(plan[0].threads[0], ThreadPlan::ReadOnly { .. }));
}

#[cfg(unix)]
#[test]
fn a_linked_session_file_is_not_the_accounts() {
    let r = rig(work_instance(""));
    one_session(&r);
    fx::thread(
        &r.db,
        "t",
        "p",
        "t",
        ("claude-work", "claudeAgent"),
        Some(ID),
        false,
    );
    let elsewhere = r.home.join("other-acct");
    fx::claude_session(&elsewhere, &r.alpha, ID);
    std::fs::create_dir_all(&r.work).expect("dir");
    std::os::unix::fs::symlink(elsewhere.join("projects"), r.work.join("projects")).expect("link");
    let plan = r.plan(vec![account("work", Provider::Claude, &r.work)]);
    assert!(matches!(plan[0].threads[0], ThreadPlan::ReadOnly { .. }));
}

#[test]
fn a_read_only_label_says_why_it_cant_continue() {
    let r = rig(work_instance(""));
    one_session(&r);
    let worktree = r.home.join("code/wt-elsewhere");
    std::fs::create_dir_all(&worktree).expect("dir");
    fx::thread(
        &r.db,
        "t",
        "p",
        "t",
        ("claude-work", "claudeAgent"),
        Some(ID),
        false,
    );
    r.db.execute(
        "UPDATE orchestration_v2_projection_threads SET payload_json = json_set(payload_json, '$.worktreePath', ?1)",
        [worktree.to_str().expect("utf-8")],
    )
    .expect("worktree");
    fx::claude_session(&r.work, &worktree, ID);
    let plan = r.plan(vec![account("work", Provider::Claude, &r.work)]);
    assert_eq!(
        plan[0].threads[0],
        ThreadPlan::ReadOnly {
            ran_under: "work, with a worktree outside this binding".into()
        }
    );
}

#[test]
fn a_gone_folder_is_not_resumable() {
    let r = rig(work_instance(""));
    one_session(&r);
    fx::thread(
        &r.db,
        "t",
        "p",
        "t",
        ("claude-work", "claudeAgent"),
        Some(ID),
        false,
    );
    let gone = r.alpha.join("sub-gone");
    r.db.execute(
        "UPDATE orchestration_v2_projection_threads SET payload_json = json_set(payload_json, '$.worktreePath', ?1)",
        [gone.to_str().expect("utf-8")],
    )
    .expect("worktree");
    fx::claude_session(&r.work, &gone, ID);
    let plan = r.plan(vec![account("work", Provider::Claude, &r.work)]);
    assert_eq!(
        plan[0].threads[0],
        ThreadPlan::ReadOnly {
            ran_under: "work, with a folder that no longer exists".into()
        }
    );
}

#[test]
fn a_codex_id_must_match_the_rollout_exactly() {
    let r = rig(serde_json::json!({}));
    let codex = r.home.join("acct-codex");
    let settings = serde_json::json!({ "providerInstances": {
        "codex-main": { "driver": "codex", "config": { "homePath": codex } },
    }});
    fx::settings(&r.state, &settings.to_string());
    fx::thread(
        &r.db,
        "t",
        "p",
        "t",
        ("codex-main", "codex"),
        Some("5"),
        false,
    );
    fx::codex_rollout(&codex, "abc-5");
    let plan = r.plan(vec![account("work", Provider::Codex, &codex)]);
    assert!(matches!(plan[0].threads[0], ThreadPlan::ReadOnly { .. }));
}

#[test]
fn the_payload_instance_comes_before_the_legacy_default() {
    let r = rig(work_instance(""));
    r.db.execute(
        "INSERT INTO orchestration_v2_projection_threads (thread_id, project_id, title, default_provider, created_at,
           updated_at, payload_json, provider_instance_id)
         VALUES ('t', 'p', 't', 'claudeAgent', 'x', 'x', '{\"providerInstanceId\":\"claude-work\"}', NULL)",
        [],
    )
    .expect("row");
    let snap = r.read().expect("read");
    assert_eq!(
        snap.projects[0].threads[0].instance.as_deref(),
        Some("claude-work")
    );
}

#[test]
fn an_oversized_script_command_is_left_out_not_cut() {
    let r = rig(work_instance(""));
    let long = "x".repeat(300 << 10);
    let scripts = serde_json::json!([
        { "name": "Big", "command": long, "runOnWorktreeCreate": true },
        { "name": "Ok", "command": "make", "runOnWorktreeCreate": false },
    ]);
    fx::project(
        &r.db,
        "p2",
        "beta",
        &r.home.join("beta"),
        &scripts.to_string(),
    );
    let snap = r.read().expect("read");
    let beta = snap.projects.iter().find(|p| p.id == "p2").expect("beta");
    assert_eq!(
        beta.scripts
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Ok"]
    );
    assert_eq!(snap.skipped_rows, 1);
}

#[test]
fn a_thread_deleted_in_v2_stays_deleted_whatever_v1_says() {
    let r = rig(work_instance(""));
    fx::thread(
        &r.db,
        "t",
        "p",
        "t",
        ("claude-work", "claudeAgent"),
        None,
        false,
    );
    r.db.execute(
        "UPDATE orchestration_v2_projection_threads SET deleted_at = 'x'",
        [],
    )
    .expect("delete");
    fx::legacy_thread(&r.db, "t", "p", "t", &[("user", "old")]);
    let snap = r.read().expect("read");
    assert!(snap.projects[0].threads.is_empty());
}

#[test]
fn a_thread_with_a_broken_payload_is_counted_and_never_resumable() {
    let r = rig(work_instance(""));
    fx::thread(
        &r.db,
        "t",
        "p",
        "t",
        ("claude-work", "claudeAgent"),
        Some(ID),
        false,
    );
    r.db.execute(
        "UPDATE orchestration_v2_projection_threads SET payload_json = '{broken'",
        [],
    )
    .expect("break");
    let snap = r.read().expect("read");
    assert_eq!(snap.skipped_rows, 1);
    assert_eq!(snap.projects[0].threads[0].native_id, None);
}

#[test]
fn a_v2_shell_read_from_v1_carries_no_session() {
    let r = rig(work_instance(""));
    fx::thread(
        &r.db,
        "t",
        "p",
        "t",
        ("claude-work", "claudeAgent"),
        Some(ID),
        false,
    );
    fx::legacy_thread(&r.db, "t", "p", "t", &[("user", "old")]);
    r.db.execute(
        "INSERT INTO orchestration_v2_legacy_imports (thread_id, source_updated_at, shell_imported_at)
         VALUES ('t', 'x', 'x')",
        [],
    )
    .expect("pending");
    let snap = r.read().expect("read");
    let t = &snap.projects[0].threads[0];
    assert!(t.legacy);
    assert_eq!(
        (t.instance.as_deref(), t.native_id.as_deref()),
        (None, None)
    );
    assert_eq!(t.messages.len(), 1);
}

#[test]
fn hidden_characters_never_reach_a_script_or_a_label() {
    let rlo = '\u{202E}';
    let r = rig(serde_json::json!({}));
    let scripts = serde_json::json!([
        { "name": "Setup", "command": format!("echo ok {rlo}hs.liam"), "runOnWorktreeCreate": true },
        { "name": format!("Te{rlo}st"), "command": "make test" },
        { "name": "Run", "command": "make" },
    ]);
    fx::project(
        &r.db,
        "p2",
        "beta",
        &r.home.join("beta"),
        &scripts.to_string(),
    );
    let odd = format!("claude{rlo}x");
    fx::thread(&r.db, "t", "p", "t", (&odd, "claudeAgent"), None, false);
    let snap = r.read().expect("read");
    let beta = snap.projects.iter().find(|p| p.id == "p2").expect("beta");
    assert_eq!(
        beta.scripts
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>(),
        vec!["Run"],
        "a script holding a hidden character is left out"
    );
    assert_eq!(snap.skipped_rows, 2);
    let plan = r.plan(Vec::new());
    let alpha = plan.iter().find(|p| p.root == r.alpha).expect("alpha");
    let ThreadPlan::ReadOnly { ran_under } = &alpha.threads[0] else {
        panic!("read-only");
    };
    assert!(!ran_under.contains(rlo), "{ran_under:?}");
    assert_eq!(
        ran_under,
        &format!("T3 instance {}", skyelab_core::hidden_text::reveal(&odd))
    );
}
