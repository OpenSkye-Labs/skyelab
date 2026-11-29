//! With nothing ticked (tracked changes only), an untracked file under a deleted tracked path must stay out.
use std::path::{Path, PathBuf};
use std::process::Command;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn tracked_only_commit_leaves_an_untracked_file_under_a_deleted_path_out() {
    let tmp = tempfile::tempdir().expect("tmp");
    let repo = std::fs::canonicalize(tmp.path())
        .expect("canon")
        .join("repo");
    std::fs::create_dir(&repo).expect("mkdir");
    git(&repo, &["init", "-q", "-b", "main"]);
    for (k, v) in [
        ("user.name", "t"),
        ("user.email", "t@example.com"),
        ("commit.gpgsign", "false"),
        ("core.autocrlf", "false"),
    ] {
        git(&repo, &["config", k, v]);
    }
    std::fs::write(repo.join("config"), "x=1\n").expect("w");
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "init"]);
    std::fs::remove_file(repo.join("config")).expect("rm");
    std::fs::create_dir(repo.join("config")).expect("mkdir");
    std::fs::write(repo.join("config/secrets.toml"), "token = 1\n").expect("w");
    let status = skyelab_git::status(&repo).expect("status");
    let untracked: Vec<PathBuf> = status.untracked.clone();
    let tracked: Vec<PathBuf> = status
        .changed_paths()
        .into_iter()
        .map(Path::to_owned)
        .filter(|p| !untracked.contains(p))
        .collect();
    assert!(
        untracked.contains(&PathBuf::from("config/secrets.toml")),
        "{untracked:?}"
    );
    let tree = skyelab_git::snapshot_tree(&repo).expect("tree");
    let _ = skyelab_git::commit(&repo, "tracked only", &tracked, &[], false, Some(&tree));
    let committed = git(&repo, &["ls-tree", "-r", "--name-only", "HEAD"]);
    assert!(
        !committed.contains("config/secrets.toml"),
        "UNTRACKED_SWEPT: {committed}"
    );
}
