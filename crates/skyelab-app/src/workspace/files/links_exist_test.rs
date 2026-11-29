//! Issue #32: a reply styles as a link only a file that opens: one that exists in the thread's folder. Type names
//! (`NodeJS.ProcessEnv`), folders, files the agent only proposes and bare names that live in a subfolder stay text,
//! and a markdown link to a missing file in the folder keeps only its label.

use super::linkify;
use std::path::Path;

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("tmp");
    let r = dir.path();
    std::fs::create_dir_all(r.join("scripts")).expect("dir");
    std::fs::create_dir_all(r.join(".github/workflows")).expect("dir");
    for f in ["y.ts", "scripts/x.ts", ".github/workflows/ci.yml"] {
        std::fs::write(r.join(f), "x\n").expect("write");
    }
    dir
}

fn on_disk(p: &Path) -> bool {
    p.is_file()
}

#[test]
fn only_files_that_exist_become_links() {
    let dir = repo();
    let r = dir.path();
    let l = |s: &str| linkify(s, r, &on_disk);
    assert_eq!(l("open `y.ts`"), "open [`y.ts`](y.ts)");
    assert_eq!(
        l("see `scripts/x.ts`"),
        "see [`scripts/x.ts`](scripts/x.ts)"
    );
    assert_eq!(
        l("at scripts/x.ts:1, then"),
        "at [scripts/x.ts:1](scripts/x.ts:1), then"
    );
    for same in [
        "`NodeJS.ProcessEnv`",
        "`scripts/`",
        "`scripts`",
        "`scripts/x.test.ts`",
        "`ci.yml`",
        "missing.ts:3",
    ] {
        assert_eq!(l(same), same);
    }
    assert_eq!(
        l("read [the test](scripts/x.test.ts) next"),
        "read the test next"
    );
    assert_eq!(l("read [x](scripts/x.ts)"), "read [x](scripts/x.ts)");
}

#[test]
fn a_link_in_bold_text_is_linked_like_any_other() {
    let dir = repo();
    assert_eq!(
        linkify("**Add a test for `scripts/x.ts`**", dir.path(), &on_disk),
        "**Add a test for [`scripts/x.ts`](scripts/x.ts)**"
    );
}
