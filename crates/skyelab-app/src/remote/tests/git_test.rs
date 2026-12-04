//! Another device's `git` calls (1.12) end to end: a real daemon, a ws client, the fake gh and the fake https remote.
//! It sees this machine's diff, commits exactly what it saw and pushes, all under the thread's account here; a read
//! needs the device's Browse folders scope too.
#![cfg(all(unix, debug_assertions))] // the fake gh is a shell script; the CA hook is debug-only

use crate::test_wait::https_remote;

use super::calls::{connect_hello, error_of, sharing_workspace};
use super::*;
use crate::remote::SetDeviceScope;
use skyelab_core::DeviceScope;
use skyelab_protocol::{ErrorCode, GitAt, GitOp, GitReply};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@e",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .expect("git");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn ask(
    client: &Client,
    id: u64,
    at: GitAt,
    op: GitOp,
    cx: &mut VisualTestContext,
) -> ServerMessage {
    client.send(id, Call::Git { at, op });
    client.reply(id, &mut Vec::new(), cx)
}

fn answer(msg: ServerMessage) -> GitReply {
    match msg {
        ServerMessage::Response {
            result: Answer::Git(r),
            ..
        } => *r,
        other => panic!("expected a git answer, got {other:?}"),
    }
}

#[gpui::test]
fn another_device_sees_the_diff_commits_it_and_pushes_under_this_machines_account(
    cx: &mut TestAppContext,
) {
    let (f, cx) = sharing_workspace(true, fake_bin(), cx);
    // The served repo and the project as a clone of it, with one change waiting.
    let served = tempfile::tempdir().expect("served");
    let served_root = std::fs::canonicalize(served.path()).expect("canon");
    let remote = https_remote::HttpsRemote::start(&served_root);
    skyelab_git::trust_test_ca(&remote.ca_file);
    let bare = served_root.join("demo.git");
    git(
        &served_root,
        &["init", "-q", "--bare", "-b", "main", "demo.git"],
    );
    let dir = f.project_dir.clone();
    git(&dir, &["init", "-q", "-b", "main"]);
    // The app's commit runs with the env allowlist, so no global git identity reaches it: the repo carries its own.
    for (k, v) in [
        ("user.name", "t"),
        ("user.email", "t@example.com"),
        ("commit.gpgsign", "false"),
    ] {
        git(&dir, &["config", k, v]);
    }
    std::fs::write(dir.join("a.txt"), "one\n").expect("write");
    git(&dir, &["add", "a.txt"]);
    git(&dir, &["commit", "-q", "-m", "init"]);
    git(
        &dir,
        &[
            "remote",
            "add",
            "origin",
            &format!("{}/demo.git", remote.base),
        ],
    );
    git(&dir, &["push", "-q", bare.to_str().expect("utf8"), "main"]);
    git(
        &dir,
        &[
            "fetch",
            "-q",
            bare.to_str().expect("utf8"),
            "main:refs/remotes/origin/main",
        ],
    );
    git(&dir, &["branch", "-q", "--set-upstream-to=origin/main"]);
    std::fs::write(dir.join("a.txt"), "two\n").expect("write");

    // The account's GitHub login here: its gh dir, as accounts.toml says when the action runs.
    let root = dir.parent().expect("root").to_owned();
    let gh_dir = root.join("gh-acme");
    std::fs::create_dir_all(&gh_dir).expect("gh dir");
    std::fs::write(gh_dir.join("hosts.yml"), "github.com:\n").expect("hosts");
    std::fs::write(gh_dir.join("fake-login"), "acme-bot").expect("login");
    let accounts = root.join("accounts.toml");
    let mut config = skyelab_core::AccountsConfig::load(&accounts).expect("accounts");
    config.accounts[0].gh_config_dir = Some(gh_dir.clone());
    config.save(&accounts).expect("save");
    let fake_gh =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../skyelab-git/tests/fixtures/fake-gh.sh");
    cx.update(|_, cx| {
        cx.set_global(crate::workspace::GhBin(fake_gh));
        cx.set_global(crate::workspace::AccountsFile(accounts.clone()));
    });

    let project_id = f.ws.read_with(cx, |ws, _| ws.project_ids()[0]);
    let thread_id = {
        let store = f.store.lock().expect("store");
        let row = skyelab_store::NewThread {
            project_id,
            title: "edit a",
            cwd: &dir,
            account_id: "acme",
            status: "idle",
        };
        store.create_thread(&row).expect("thread").id
    };
    let at = GitAt::Thread(thread_id);
    let client = connect_hello(&f, cx);

    // Run threads alone: the diff isn't readable, an action is.
    let changes = GitOp::Changes {
        ignore_whitespace: false,
    };
    let refused = error_of(ask(&client, 2, at, changes.clone(), cx));
    assert_eq!(refused.code, ErrorCode::NotPermitted, "{refused:?}");
    let key_hash = skyelab_protocol::device_key_hash(PHONE_KEY);
    f.remote.update(cx, |r, cx| {
        r.set_scope(
            &SetDeviceScope {
                node_id: "nPhone".into(),
                key_hash,
                scope: DeviceScope::BrowseFolders,
                on: true,
            },
            cx,
        )
    });

    let GitReply::Changes(seen) = answer(ask(&client, 3, at, changes, cx)) else {
        panic!("changes")
    };
    assert_eq!(seen.files.len(), 1, "{seen:?}");
    assert_eq!(seen.files[0].path, "a.txt");
    assert!(
        seen.rows
            .iter()
            .any(|r| matches!(r, skyelab_protocol::DiffRow::Line { text, .. } if text == "two")),
        "{seen:?}"
    );
    let GitReply::Branch(b) = answer(ask(&client, 4, at, GitOp::Branch, cx)) else {
        panic!("branch")
    };
    assert_eq!(b.branch.as_deref(), Some("main"));

    // A stale snapshot is refused; the one seen commits.
    let commit = |tree: String| GitOp::Commit {
        message: "edit a".into(),
        paths: vec!["a.txt".into()],
        tree,
    };
    let stale = error_of(ask(&client, 5, at, commit("0".repeat(40)), cx));
    assert!(
        !stale.message.contains(&dir.display().to_string()),
        "{stale:?}"
    );
    let tree = seen.tree.expect("a stable tree");
    let GitReply::Done { note } = answer(ask(&client, 6, at, commit(tree), cx)) else {
        panic!("commit")
    };
    assert!(note.starts_with("Committed"), "{note}");
    let GitReply::Done { note } = answer(ask(&client, 7, at, GitOp::Push, cx)) else {
        panic!("push")
    };
    assert!(note.contains("Pushed"), "{note}");
    let head = git(&dir, &["rev-parse", "HEAD"]);
    assert_eq!(
        git(&bare, &["rev-parse", "main"]),
        head,
        "the fake remote got the commit"
    );
    assert!(
        gh_dir.join("fake-gh.credential").exists(),
        "the thread's account's own gh answered"
    );
    assert!(
        remote
            .seen
            .lock()
            .expect("log")
            .iter()
            .any(|s| s.method == "POST" && s.target.contains("demo") && s.authorized),
        "pushed over https with the gh token"
    );
}
