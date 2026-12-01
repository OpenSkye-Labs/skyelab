//! Planning a T3 import: the account suggested per folder (matched by config dir, never a default), and which threads
//! can be continued (same account, session file present) or come in read-only.

#[path = "common/t3_fixture.rs"]
mod t3_fixture;

use skyelab_agent::import::t3::{self, ThreadPlan};
use skyelab_core::{Account, AccountsConfig, Binding, Provider};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use t3_fixture as fx;

const SESSION: &str = "0b9d6f9e-1111-4c4c-8a8a-000000000001";

fn account(id: &str, label: &str, provider: Provider, dir: &Path) -> Account {
    Account {
        id: id.into(),
        label: label.into(),
        provider,
        config_dir: dir.to_path_buf(),
        gh_config_dir: None,
        ssh_agent: false,
    }
}

struct Rig {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    state: PathBuf,
    db: rusqlite::Connection,
    /// Config dirs: Work's (A), Personal's (P), a Codex account's (C).
    a: PathBuf,
    p: PathBuf,
    c: PathBuf,
}

fn rig() -> Rig {
    let tmp = tempfile::tempdir().expect("tempdir");
    let home = tmp.path().canonicalize().expect("real tmp");
    let (a, p, c) = (
        home.join("acct-a"),
        home.join("acct-p"),
        home.join("acct-c"),
    );
    for d in [&a, &p, &c] {
        std::fs::create_dir_all(d).expect("account dir");
    }
    let state = fx::state_dir(&home);
    fx::settings(
        &state,
        &serde_json::json!({ "providerInstances": {
            "claude-work": { "driver": "claudeAgent", "config": { "homePath": a } },
            "claude-home": { "driver": "claudeAgent", "config": { "homePath": p } },
            "codex-main": { "driver": "codex", "config": { "homePath": c } },
        }})
        .to_string(),
    );
    let db = fx::open(&state);
    Rig {
        _tmp: tmp,
        home,
        state,
        db,
        a,
        p,
        c,
    }
}

impl Rig {
    fn folder(&self, name: &str) -> PathBuf {
        let f = self.home.join("code").join(name);
        std::fs::create_dir_all(&f).expect("folder");
        f
    }

    /// Work's config dir is written through a symlink to A: matching must compare real folders.
    fn config(&self) -> AccountsConfig {
        let link = self.home.join("work-link");
        if !link.exists() {
            #[cfg(unix)]
            std::os::unix::fs::symlink(&self.a, &link).expect("symlink");
            #[cfg(windows)]
            std::os::windows::fs::symlink_dir(&self.a, &link).expect("symlink");
        }
        AccountsConfig {
            accounts: vec![
                account("work", "Work", Provider::Claude, &link),
                account("personal", "Personal", Provider::Claude, &self.p),
                account("cx", "Codex", Provider::Codex, &self.c),
            ],
            bindings: Vec::new(),
        }
    }
}

#[test]
fn suggests_the_account_whose_config_dir_ran_the_threads() {
    let r = rig();
    let (alpha, beta, gamma, delta, eps) = (
        r.folder("alpha"),
        r.folder("beta"),
        r.folder("gamma"),
        r.folder("delta"),
        r.folder("epsilon"),
    );
    fx::project(&r.db, "p-a", "alpha", &alpha, "[]");
    fx::project(&r.db, "p-b", "beta", &beta, "[]");
    fx::project(&r.db, "p-g", "gamma", &gamma, "[]");
    fx::project(&r.db, "p-d", "delta", &delta, "[]");
    fx::thread(
        &r.db,
        "a1",
        "p-a",
        "a1",
        ("claude-work", "claudeAgent"),
        None,
        false,
    );
    fx::thread(
        &r.db,
        "a2",
        "p-a",
        "a2",
        ("claude-work", "claudeAgent"),
        None,
        false,
    );
    // The default instance: ~/.claude, which no SkyeLab account uses.
    fx::thread(
        &r.db,
        "b1",
        "p-b",
        "b1",
        ("claudeAgent", "claudeAgent"),
        None,
        false,
    );
    fx::thread(
        &r.db,
        "g1",
        "p-g",
        "g1",
        ("claude-work", "claudeAgent"),
        None,
        false,
    );
    fx::thread(
        &r.db,
        "g2",
        "p-g",
        "g2",
        ("claude-home", "claudeAgent"),
        None,
        false,
    );
    fx::thread(
        &r.db,
        "d1",
        "p-d",
        "d1",
        ("claude-work", "claudeAgent"),
        None,
        false,
    );
    fx::project(&r.db, "p-e", "epsilon", &eps, "[]");
    fx::thread(
        &r.db,
        "e1",
        "p-e",
        "e1",
        ("codex-main", "codex"),
        None,
        false,
    );
    let snap = t3::read(&r.state, &r.home.join("scratch")).expect("read");
    let mut config = r.config();
    // A Claude account sharing the Codex instance's dir: same folder, other provider, never a match.
    config
        .accounts
        .insert(0, account("claude-c", "Claude C", Provider::Claude, &r.c));
    config
        .add_binding(Binding::new(delta.clone(), "personal".into()))
        .expect("bind delta");

    let plan = t3::plan(&snap, &config, &r.home, &HashMap::new(), &[]);
    let of = |root: &Path| plan.iter().find(|p| p.root == root).expect("planned");

    assert_eq!(of(&alpha).suggested.as_deref(), Some("work"));
    assert_eq!(of(&alpha).account.as_deref(), Some("work"));
    assert!(!of(&alpha).locked);
    assert_eq!(of(&beta).suggested, None, "no default-account fallback");
    assert_eq!(of(&beta).account, None);
    assert_eq!(of(&gamma).suggested, None, "a tie asks the user");
    assert_eq!(of(&gamma).account, None);
    assert_eq!(of(&delta).account.as_deref(), Some("personal"));
    assert!(of(&delta).locked, "an existing binding can't change here");
    assert_eq!(
        of(&eps).suggested.as_deref(),
        Some("cx"),
        "the provider must match too"
    );
}

#[test]
fn a_thread_resumes_only_on_its_own_account_with_its_session_file() {
    let r = rig();
    let alpha = r.folder("alpha");
    let codex_dir = r.folder("cx");
    fx::project(&r.db, "p-a", "alpha", &alpha, "[]");
    fx::project(&r.db, "p-c", "cx", &codex_dir, "[]");
    fx::thread(
        &r.db,
        "has-file",
        "p-a",
        "1",
        ("claude-work", "claudeAgent"),
        Some(SESSION),
        false,
    );
    fx::thread(
        &r.db,
        "no-file",
        "p-a",
        "2",
        ("claude-work", "claudeAgent"),
        Some("0b9d6f9e-2222-4c4c-8a8a-000000000002"),
        false,
    );
    fx::thread(
        &r.db,
        "other-acct",
        "p-a",
        "3",
        ("claude-home", "claudeAgent"),
        Some("0b9d6f9e-3333-4c4c-8a8a-000000000003"),
        false,
    );
    fx::thread(
        &r.db,
        "bad-id",
        "p-a",
        "4",
        ("claude-work", "claudeAgent"),
        Some("../../etc"),
        false,
    );
    fx::thread(
        &r.db,
        "codex",
        "p-c",
        "5",
        ("codex-main", "codex"),
        Some("thr-5"),
        false,
    );
    fx::legacy_thread(&r.db, "old", "p-a", "6", &[("user", "q")]);
    // Ran in a T3 worktree outside alpha that no binding covers.
    let worktree = r.folder("wt-elsewhere");
    fx::thread(
        &r.db,
        "in-worktree",
        "p-a",
        "7",
        ("claude-work", "claudeAgent"),
        Some("0b9d6f9e-7777-4c4c-8a8a-000000000007"),
        false,
    );
    r.db.execute(
        "UPDATE orchestration_v2_projection_threads SET payload_json = json_set(payload_json, '$.worktreePath', ?1)
         WHERE thread_id = 'in-worktree'",
        [worktree.to_str().expect("utf-8")],
    )
    .expect("worktree");
    fx::claude_session(&r.a, &worktree, "0b9d6f9e-7777-4c4c-8a8a-000000000007");
    fx::claude_session(&r.a, &alpha, SESSION);
    fx::claude_session(&r.p, &alpha, "0b9d6f9e-3333-4c4c-8a8a-000000000003");
    // Also in Work's dir: only the account it ran under keeps it from resuming there.
    fx::claude_session(&r.a, &alpha, "0b9d6f9e-3333-4c4c-8a8a-000000000003");
    fx::claude_session(&r.a, &alpha, "..");
    fx::codex_rollout(&r.c, "thr-5");
    let snap = t3::read(&r.state, &r.home.join("scratch")).expect("read");
    let picks = HashMap::from([
        (alpha.clone(), "work".to_owned()),
        (codex_dir.clone(), "cx".to_owned()),
    ]);

    let plan = t3::plan(&snap, &r.config(), &r.home, &picks, &[]);
    let thread = |id: &str| {
        let (pi, ti) = snap
            .projects
            .iter()
            .enumerate()
            .find_map(|(pi, p)| p.threads.iter().position(|t| t.id == id).map(|ti| (pi, ti)))
            .expect("thread read");
        plan[pi].threads[ti].clone()
    };

    assert_eq!(
        thread("has-file"),
        ThreadPlan::Resumable {
            session: SESSION.into()
        }
    );
    assert_eq!(
        thread("no-file"),
        ThreadPlan::ReadOnly {
            ran_under: "Work, with no session left in its config folder".into()
        },
        "its own account: the label says why it can't continue"
    );
    assert_eq!(
        thread("other-acct"),
        ThreadPlan::ReadOnly {
            ran_under: "Personal".into()
        }
    );
    assert!(matches!(thread("bad-id"), ThreadPlan::ReadOnly { .. }));
    assert_eq!(
        thread("codex"),
        ThreadPlan::Resumable {
            session: "thr-5".into()
        }
    );
    assert!(matches!(thread("old"), ThreadPlan::ReadOnly { .. }));
    assert!(
        matches!(thread("in-worktree"), ThreadPlan::ReadOnly { .. }),
        "its worktree isn't bound to Work"
    );
}

#[test]
fn an_unpicked_unsuggested_folder_resumes_nothing() {
    let r = rig();
    let beta = r.folder("beta");
    fx::project(&r.db, "p-b", "beta", &beta, "[]");
    fx::thread(
        &r.db,
        "b1",
        "p-b",
        "1",
        ("claudeAgent", "claudeAgent"),
        Some(SESSION),
        false,
    );
    fx::claude_session(&r.home.join(".claude"), &beta, SESSION);
    let snap = t3::read(&r.state, &r.home.join("scratch")).expect("read");

    let plan = t3::plan(&snap, &r.config(), &r.home, &HashMap::new(), &[]);
    assert_eq!(plan[0].account, None);
    assert!(matches!(plan[0].threads[0], ThreadPlan::ReadOnly { .. }));
}
