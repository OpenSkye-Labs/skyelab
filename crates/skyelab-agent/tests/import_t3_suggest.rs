//! Which T3 folders get a suggested account: never a temp folder, a parent of another listed folder, or an
//! account that isn't the instance's own provider; a bound folder keeps its binding whatever is picked.

#[path = "common/t3_fixture.rs"]
mod t3_fixture;

use skyelab_agent::import::t3;
use skyelab_core::{Account, AccountsConfig, Binding, Provider};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use t3_fixture as fx;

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

/// A synthetic T3 install in a temp dir: `claude-a` runs in Work's dir, `codex-on-claude` is a Codex instance pointed
/// at that same Claude dir, `claude-unknown` at a dir no account uses.
struct Rig {
    _tmp: tempfile::TempDir,
    base: PathBuf,
    state: PathBuf,
    db: rusqlite::Connection,
    config: AccountsConfig,
}

fn rig() -> Rig {
    let tmp = tempfile::tempdir().expect("tempdir");
    let base = tmp.path().canonicalize().expect("real tmp");
    let (work, other) = (base.join("acct-work"), base.join("acct-other"));
    for d in [&work, &other] {
        std::fs::create_dir_all(d).expect("account dir");
    }
    let state = fx::state_dir(&base);
    fx::settings(
        &state,
        &serde_json::json!({ "providerInstances": {
            "claude-a": { "driver": "claudeAgent", "config": { "homePath": work } },
            "claude-b": { "driver": "claudeAgent", "config": { "homePath": other } },
            "codex-on-claude": { "driver": "codex", "config": { "homePath": work } },
            "claude-unknown": { "driver": "claudeAgent", "config": { "homePath": base.join("nobody") } },
        }})
        .to_string(),
    );
    let db = fx::open(&state);
    let config = AccountsConfig {
        accounts: vec![
            account("work", Provider::Claude, &work),
            account("other", Provider::Claude, &other),
        ],
        bindings: Vec::new(),
    };
    Rig {
        _tmp: tmp,
        base,
        state,
        db,
        config,
    }
}

impl Rig {
    fn folder(&self, rel: &str) -> PathBuf {
        let f = self.base.join(rel);
        std::fs::create_dir_all(&f).expect("folder");
        f
    }

    /// A project at `root` whose threads ran on the given instances.
    fn project(&self, id: &str, root: &Path, instances: &[(&str, &str)]) {
        fx::project(&self.db, id, id, root, "[]");
        for (n, inst) in instances.iter().enumerate() {
            fx::thread(&self.db, &format!("{id}-{n}"), id, "t", *inst, None, false);
        }
    }

    fn plan(
        &self,
        home: &Path,
        temp: &[PathBuf],
        picks: &HashMap<PathBuf, String>,
    ) -> Vec<t3::ProjectPlan> {
        let snap = t3::read(&self.state, &self.base.join("scratch")).expect("read");
        t3::plan(&snap, &self.config, home, picks, temp)
    }
}

fn of<'a>(plans: &'a [t3::ProjectPlan], root: &Path) -> &'a t3::ProjectPlan {
    plans.iter().find(|p| p.root == root).expect("planned")
}

const A: (&str, &str) = ("claude-a", "claudeAgent");

/// A home that doesn't exist and is outside every temp root, so only the temp rule can block the rig's folders.
fn outside_home() -> PathBuf {
    std::env::current_dir()
        .expect("cwd")
        .ancestors()
        .last()
        .expect("a root")
        .join("skyelab-test-home")
}

#[test]
fn a_folder_in_the_temp_dir_gets_no_suggestion() {
    let r = rig();
    let alpha = r.folder("alpha");
    r.project("p-a", &alpha, &[A]);
    let home = outside_home();

    let open = r.plan(&home, &[], &HashMap::new());
    assert_eq!(
        of(&open, &alpha).suggested.as_deref(),
        Some("work"),
        "control: suggested when temp isn't blocked"
    );

    let guarded = r.plan(&home, &skyelab_core::temp_roots(None), &HashMap::new());
    assert_eq!(of(&guarded, &alpha).suggested, None);
    assert_eq!(of(&guarded, &alpha).account, None);
}

#[test]
fn a_parent_of_another_listed_folder_gets_no_suggestion() {
    let r = rig();
    let parent = r.folder("code");
    let child = r.folder("code/alpha");
    r.project("p-parent", &parent, &[A, A]);
    r.project("p-child", &child, &[A]);
    let plans = r.plan(&r.base.join("home"), &[], &HashMap::new());
    assert_eq!(of(&plans, &parent).suggested, None);
    assert_eq!(of(&plans, &parent).account, None);
    assert_eq!(of(&plans, &child).suggested.as_deref(), Some("work"));
}

#[test]
fn an_instance_of_another_provider_or_no_account_suggests_nothing() {
    let r = rig();
    let (cx, unknown) = (r.folder("cx"), r.folder("unknown"));
    r.project("p-cx", &cx, &[("codex-on-claude", "codex")]);
    r.project("p-unknown", &unknown, &[("claude-unknown", "claudeAgent")]);
    let plans = r.plan(&r.base.join("home"), &[], &HashMap::new());
    assert_eq!(
        of(&plans, &cx).suggested,
        None,
        "a Codex run never suggests the Claude account in its dir"
    );
    assert_eq!(of(&plans, &unknown).suggested, None);
}

#[test]
fn a_bound_folder_keeps_its_account_whatever_is_picked() {
    let mut r = rig();
    let alpha = r.folder("alpha");
    r.project("p-a", &alpha, &[A]);
    r.config
        .add_binding(Binding::new(alpha.clone(), "other".into()))
        .expect("bind");
    let picks = HashMap::from([(alpha.clone(), "work".to_owned())]);
    let plans = r.plan(&r.base.join("home"), &[], &picks);
    let p = of(&plans, &alpha);
    assert!(p.locked);
    assert_eq!(p.account.as_deref(), Some("other"));
}

#[test]
fn a_folder_above_a_bound_folder_gets_no_suggestion_even_when_that_folder_is_not_listed() {
    let mut r = rig();
    let code = r.folder("code");
    let beta = r.folder("code/beta");
    r.project("p-code", &code, &[A]);
    let home = outside_home();
    let open = r.plan(&home, &[], &HashMap::new());
    assert_eq!(
        of(&open, &code).suggested.as_deref(),
        Some("work"),
        "control: suggested with nothing bound below it"
    );

    r.config
        .add_binding(Binding::new(beta, "other".into()))
        .expect("bind");
    let plans = r.plan(&home, &[], &HashMap::new());
    assert_eq!(of(&plans, &code).suggested, None);
    assert_eq!(of(&plans, &code).account, None);
}

#[test]
fn the_suggestion_says_how_many_threads_ran_under_it() {
    let r = rig();
    let alpha = r.folder("alpha");
    r.project("p-a", &alpha, &[A, A, ("claude-b", "claudeAgent")]);
    let plans = r.plan(&r.base.join("home"), &[], &HashMap::new());
    let p = of(&plans, &alpha);
    assert_eq!(p.suggested.as_deref(), Some("work"));
    assert_eq!(p.ran_suggested, 2);
    assert_eq!(p.threads.len(), 3);
}
