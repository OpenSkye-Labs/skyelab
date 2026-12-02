use super::*;

fn state(dir: &str, git_dir: &str, common: &str) -> State {
    State {
        dir: dir.into(),
        toplevel: dir.into(),
        git_dir: git_dir.into(),
        common: common.into(),
        mode: Mode::Recursive,
        nested: Vec::new(),
        ignores: Vec::new(),
        tracked_ignored: HashSet::new(),
        index_moved: false,
        dirs: HashSet::new(),
        capped: false,
    }
}

#[test]
fn git_state_that_counts() {
    let s = state("/r", "/r/.git", "/r/.git");
    for (p, want) in [
        ("/r/.git/HEAD", true),
        ("/r/.git/index", true),
        ("/r/.git/index.lock", false),
        ("/r/.git/refs/heads/main", true),
        ("/r/.git/refs/heads/main.lock", false),
        ("/r/.git/packed-refs", true),
        ("/r/.git/refs/skyelab/checkpoints/k/1", false),
        ("/r/.git/objects/ab/cdef", false),
        ("/r/.git/logs/HEAD", false),
        ("/r/.git/worktrees/wt/HEAD", false),
        ("/r/src/a.rs", true),
        ("/r/vendor/x/.git/HEAD", false),
        ("/elsewhere/a.rs", false),
    ] {
        assert_eq!(s.relevant(Path::new(p)), want, "{p}");
    }
}

/// Per-folder mode, forced on any platform: a deleted folder's watches (it and its subfolders) leave the count.
#[test]
fn a_deleted_folder_leaves_the_per_folder_count() {
    let tmp = tempfile::tempdir().expect("tmp");
    let repo = std::fs::canonicalize(tmp.path()).expect("canon");
    let out = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&repo)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git init");
    std::fs::create_dir_all(repo.join("a/b/c")).expect("mkdir");
    std::fs::create_dir_all(repo.join("keep")).expect("mkdir");
    let mut s = State::open(&repo, Mode::PerDir { cap: 100 }).expect("a repo");
    let mut w = RecommendedWatcher::new(|_| {}, Config::default()).expect("watcher");
    assert!(s.watch_all(&mut w));
    assert_eq!(
        s.dirs.len(),
        5,
        "the top, a, a/b, a/b/c and keep: {:?}",
        s.dirs
    );

    std::fs::remove_dir_all(repo.join("a")).expect("rm");
    let gone = notify::Event::new(EventKind::Remove(notify::event::RemoveKind::Folder))
        .add_path(repo.join("a"));
    s.handle(Ok(gone), &mut w);
    assert_eq!(s.dirs, HashSet::from([repo.clone(), repo.join("keep")]));

    // A folder that still exists keeps its watch, whatever the event says.
    let stale = notify::Event::new(EventKind::Remove(notify::event::RemoveKind::Any))
        .add_path(repo.join("keep"));
    s.handle(Ok(stale), &mut w);
    assert_eq!(s.dirs.len(), 2);
}

#[test]
fn a_linked_worktree_reads_its_own_head_and_the_shared_refs() {
    let s = state("/wt", "/r/.git/worktrees/wt", "/r/.git");
    for (p, want) in [
        ("/r/.git/worktrees/wt/HEAD", true),
        ("/r/.git/worktrees/wt/index", true),
        ("/r/.git/worktrees/wt/logs/HEAD", false),
        ("/r/.git/HEAD", false),
        ("/r/.git/index", false),
        ("/r/.git/refs/heads/x", true),
        ("/r/src/a.rs", false),
        ("/wt/a.rs", true),
    ] {
        assert_eq!(s.relevant(Path::new(p)), want, "{p}");
    }
}

/// A folder deleted between being listed and being watched is skipped, not taken for running out of watches.
#[test]
fn a_folder_gone_before_its_watch_does_not_cap() {
    let tmp = tempfile::tempdir().expect("tmp");
    let repo = std::fs::canonicalize(tmp.path()).expect("canon");
    let out = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&repo)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git init");
    let mut s = State::open(&repo, Mode::PerDir { cap: 100 }).expect("a repo");
    let mut w = RecommendedWatcher::new(|_| {}, Config::default()).expect("watcher");
    assert!(s.watch_all(&mut w));
    s.watch_dir(&mut w, &repo.join("gone"), 100);
    assert!(!s.capped, "a missing folder is not the OS's watch limit");
    std::fs::create_dir(repo.join("later")).expect("mkdir");
    s.watch_dir(&mut w, &repo.join("later"), 100);
    assert!(s.dirs.contains(&repo.join("later")));
}

/// The debounce on an injected clock (#216): the real-event test can only bound it, since a loaded runner stalls the
/// writer past `QUIET` and the burst splits there, as it should.
mod burst {
    use super::super::{Burst, MAX_WAIT, QUIET};
    use std::time::{Duration, Instant};

    const MS: fn(u64) -> Duration = Duration::from_millis;

    /// Feeds events at `at` (ms from the start) and counts the callbacks, firing at each due time as the loop does.
    fn callbacks(at: &[u64]) -> usize {
        let t0 = Instant::now();
        let mut b = Burst::default();
        let mut fired = 0;
        for &ms in at {
            let now = t0 + MS(ms);
            // The loop fires a due burst before it takes the next event (by its timeout, or at the top when events queue).
            while let Some(due) = b.due().filter(|d| *d <= now) {
                fired += usize::from(b.fire(due));
            }
            b.event(now);
        }
        if let Some(due) = b.due() {
            assert!(!b.fire(due - MS(1)), "fired before it was due");
            fired += usize::from(b.fire(due));
        }
        fired
    }

    #[test]
    fn fifty_writes_10ms_apart_are_one_callback() {
        let at: Vec<u64> = (0..50).map(|i| i * 10).collect();
        assert_eq!(callbacks(&at), 1);
    }

    #[test]
    fn a_gap_of_quiet_splits_a_burst_and_a_shorter_one_does_not() {
        let quiet = QUIET.as_millis() as u64;
        assert_eq!(callbacks(&[0, 10, 10 + quiet - 1, 20 + quiet]), 1);
        assert_eq!(callbacks(&[0, 10, 10 + quiet, 20 + quiet]), 2);
    }

    #[test]
    fn a_steady_stream_reports_every_max_wait() {
        // An event every 100 ms for 5 s never goes quiet: a callback at 2 s, 4 s, then the end.
        let at: Vec<u64> = (0..50).map(|i| i * 100).collect();
        assert_eq!(callbacks(&at), 3);
        let max = MAX_WAIT.as_millis() as u64;
        let t0 = Instant::now();
        let mut b = Burst::default();
        b.event(t0);
        b.event(t0 + MS(max - 100));
        assert_eq!(
            b.due(),
            Some(t0 + MAX_WAIT),
            "capped at MAX_WAIT from the first event"
        );
    }

    #[test]
    fn nothing_is_due_without_an_event() {
        let mut b = Burst::default();
        assert_eq!(b.due(), None);
        assert!(!b.fire(Instant::now()));
    }
}
