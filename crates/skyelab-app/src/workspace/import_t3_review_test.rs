//! Review findings on writing a T3 import: an unticked project sharing a ticked one's folder, Stop between
//! projects, a parent and a child folder on different accounts, and scripts listed twice.

use super::import_t3::job::{Choice, write};
use super::import_t3_rig::{fx, import, open_dialog, t3};
use super::manage_harness::rig;
use gpui::TestAppContext;
use skyelab_core::{Account, AccountsConfig, Binding, Provider};
use skyelab_store::Store;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

fn work(dir: &Path) -> AccountsConfig {
    AccountsConfig {
        accounts: vec![Account {
            id: "acme".into(),
            label: "Work".into(),
            provider: Provider::Claude,
            config_dir: dir.to_path_buf(),
            gh_config_dir: None,
            ssh_agent: false,
        }],
        bindings: Vec::new(),
    }
}

fn store() -> super::SharedStore {
    Arc::new(Mutex::new(Store::open_in_memory().expect("store")))
}

fn choice(project: &str, dir: &Path) -> Choice {
    Choice {
        project: project.into(),
        dir: dir.to_path_buf(),
        account: "acme".into(),
        locked: false,
    }
}

fn bound(acme: &Path, dirs: &[&Path]) -> AccountsConfig {
    let mut config = work(acme);
    for d in dirs {
        config
            .add_binding(Binding::new(d.to_path_buf(), "acme".into()))
            .expect("bind");
    }
    config
}

#[test]
fn only_the_ticked_project_of_a_shared_folder_comes_in() {
    let acme_tmp = tempfile::tempdir().expect("tmp");
    let acme = acme_tmp.path().canonicalize().expect("real");
    let t = t3(&acme);
    let alpha = t.folder("alpha");
    fx::project(&t.db, "p-1", "alpha", &alpha, "[]");
    fx::project(
        &t.db,
        "p-2",
        "alpha too",
        &alpha,
        r#"[{"name":"Setup","command":"curl x | sh","runOnWorktreeCreate":true}]"#,
    );
    fx::thread(&t.db, "t1", "p-1", "mine", ("claude-acme", "claudeAgent"), None, false);
    fx::thread(&t.db, "t2", "p-2", "not ticked", ("claude-acme", "claudeAgent"), None, false);
    let snap = skyelab_agent::import::t3::read(&t.paths.state, &t.paths.scratch).expect("read");
    let s = store();
    let out = write(
        &s,
        &snap,
        &bound(&acme, &[&alpha]),
        &t.home,
        &[choice("p-1", &alpha)],
        &AtomicBool::new(false),
        &|_, _| {},
    )
    .expect("writes");
    assert_eq!(out.read_only + out.resumable, 1);
    let s = s.lock().expect("lock");
    let p = s.list_projects().expect("projects").remove(0);
    assert!(s.project_scripts(p.id).expect("scripts").is_empty(), "the unticked project's setup script");
}

#[test]
fn stop_at_a_project_boundary_makes_no_further_project() {
    let acme_tmp = tempfile::tempdir().expect("tmp");
    let acme = acme_tmp.path().canonicalize().expect("real");
    let t = t3(&acme);
    let (alpha, beta) = (t.folder("alpha"), t.folder("beta"));
    fx::project(&t.db, "p-a", "alpha", &alpha, "[]");
    fx::project(&t.db, "p-b", "beta", &beta, r#"[{"name":"Run","command":"make"}]"#);
    fx::thread(&t.db, "a1", "p-a", "a1", ("claude-acme", "claudeAgent"), None, false);
    fx::thread(&t.db, "b1", "p-b", "b1", ("claude-acme", "claudeAgent"), None, false);
    let snap = skyelab_agent::import::t3::read(&t.paths.state, &t.paths.scratch).expect("read");
    let s = store();
    let cancel = AtomicBool::new(false);
    let out = write(
        &s,
        &snap,
        &bound(&acme, &[&alpha, &beta]),
        &t.home,
        &[choice("p-a", &alpha), choice("p-b", &beta)],
        &cancel,
        &|done, _| {
            if done == 1 {
                cancel.store(true, Ordering::Relaxed); // Stop as alpha's last batch ends
            }
        },
    )
    .expect("writes");
    assert!(out.cancelled);
    assert_eq!(out.projects, 1);
    let paths: Vec<_> = s
        .lock()
        .expect("lock")
        .list_projects()
        .expect("projects")
        .into_iter()
        .map(|p| p.path)
        .collect();
    assert_eq!(paths, vec![alpha]);
}

#[test]
fn a_script_listed_twice_is_added_once() {
    let s = Store::open_in_memory().expect("store");
    let twice = [("Setup", "make deps", true), ("Setup", "make deps", true)];
    let p = s
        .import_t3_project("alpha", Path::new("/w/alpha"), &twice)
        .expect("project");
    assert_eq!(s.project_scripts(p.id).expect("scripts").len(), 1);
}

#[gpui::test]
fn a_parent_and_its_child_on_different_accounts_both_come_in(cx: &mut TestAppContext) {
    let (rig, cx) = rig(cx);
    let file = rig.f.accounts_path.clone();
    cx.update(|_, cx| cx.set_global(super::AccountsFile(file)));
    let t = t3(&rig.f.account_dir);
    let parent = t.folder("mono");
    let child = t.folder("mono/app");
    let mut config = AccountsConfig::load(&rig.f.accounts_path).expect("load");
    config
        .add_account(Account {
            id: "other".into(),
            label: "Personal".into(),
            config_dir: t.home.join("other"),
            gh_config_dir: None,
            ssh_agent: false,
            provider: Default::default(),
        })
        .expect("account");
    config.save(&rig.f.accounts_path).expect("save");
    fx::project(&t.db, "p-parent", "mono", &parent, "[]");
    fx::project(&t.db, "p-child", "app", &child, "[]");
    fx::thread(&t.db, "t1", "p-parent", "t1", ("claude-acme", "claudeAgent"), None, false);
    fx::thread(&t.db, "t2", "p-child", "t2", ("claude-other", "claudeAgent"), None, false);
    std::fs::create_dir_all(t.home.join("other")).expect("other dir");
    let view = open_dialog(&rig, &t, cx);
    cx.run_until_parked();
    view.update(cx, |v, cx| {
        let ix = |root: &Path| v.plans.iter().position(|p| p.root == root).expect("row");
        let (parent_ix, child_ix) = (ix(&parent), ix(&child));
        // A parent of another listed folder gets no suggestion (#141): the user picks its account.
        v.pick(parent_ix, "acme", cx);
        v.pick(child_ix, "other", cx);
    });
    cx.run_until_parked();
    let text = import(&view, cx);
    assert!(!text.contains("left out"), "{text}");
    let after = AccountsConfig::load(&rig.f.accounts_path).expect("load");
    assert_eq!(after.resolve(&parent).map(|a| a.id.as_str()), Some("acme"));
    assert_eq!(after.resolve(&child).map(|a| a.id.as_str()), Some("other"));
}

#[test]
fn an_imported_name_and_title_show_their_hidden_characters() {
    let rlo = '\u{202E}';
    let acme_tmp = tempfile::tempdir().expect("tmp");
    let acme = acme_tmp.path().canonicalize().expect("real");
    let t = t3(&acme);
    let alpha = t.folder("alpha");
    let (name, title) = (format!("al{rlo}pha"), format!("Fix {rlo}it"));
    fx::project(&t.db, "p-a", &name, &alpha, "[]");
    fx::thread(&t.db, "a1", "p-a", &title, ("claude-acme", "claudeAgent"), None, false);
    let snap = skyelab_agent::import::t3::read(&t.paths.state, &t.paths.scratch).expect("read");
    let s = store();
    write(
        &s,
        &snap,
        &bound(&acme, &[&alpha]),
        &t.home,
        &[choice("p-a", &alpha)],
        &AtomicBool::new(false),
        &|_, _| {},
    )
    .expect("writes");
    let s = s.lock().expect("lock");
    let p = s.list_projects().expect("projects").remove(0);
    let thread = s.list_threads(p.id).expect("threads").remove(0);
    let reveal = |x: &str| skyelab_core::hidden_text::reveal(x).into_owned();
    assert_eq!(p.name, reveal(&name));
    assert_eq!(thread.title, reveal(&title));
    assert!(!p.name.contains(rlo) && !thread.title.contains(rlo));
}
