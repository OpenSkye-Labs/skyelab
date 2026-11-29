//! CI green (.agent/plans/2026-11-29-ci-green.md), criterion 3: a test presses an edit key (copy, cut, paste, select
//! all, undo, redo) the way this OS binds it. A bare `"cmd-c"` is Super-C on Linux and Windows, where the binding is
//! Ctrl-C, so the test checks nothing there (or fails only in CI). Spell it `secondary-c`, or pick by
//! `cfg!(target_os = "macos")` / the harness's `key`, `cmd` and `redo` helpers.

use std::{fs, path::Path};

const EDIT_KEYS: &[&str] = &["cmd-a", "cmd-c", "cmd-v", "cmd-x", "cmd-z", "cmd-shift-z"];
/// Test modules built only on macOS (dictation).
const MAC_ONLY: &[&str] = &["composer_voice_keys_test.rs"];

fn scan(dir: &Path, root: &Path, hits: &mut Vec<String>) {
    for entry in fs::read_dir(dir).expect("read src dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan(&path, root, hits);
            continue;
        }
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let testish = ["_test.rs", "harness.rs", "rig.rs"].iter().any(|s| name.ends_with(s));
        if !testish || MAC_ONLY.contains(&name) || name == "keystroke_spelling_test.rs" {
            continue;
        }
        let src = fs::read_to_string(&path).expect("read source");
        let lines: Vec<&str> = src.lines().collect();
        for (n, line) in lines.iter().enumerate() {
            let near = lines[n.saturating_sub(4)..=n].join("\n");
            if line.contains("KeyBinding::new") || line.contains("key(") || near.contains("macos") {
                continue;
            }
            // Every quoted literal on the line, whole: a message that only mentions "cmd-c" is not a keystroke.
            for lit in line.split('"').skip(1).step_by(2) {
                if EDIT_KEYS.contains(&lit) {
                    let rel = path.strip_prefix(root).unwrap_or(&path).display();
                    hits.push(format!("{rel}:{}: \"{lit}\"", n + 1));
                }
            }
        }
    }
}

#[test]
fn edit_keys_in_tests_are_spelled_for_every_os() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut hits = Vec::new();
    scan(&root, &root, &mut hits);
    assert!(
        hits.is_empty(),
        "edit keys spelled cmd- for every OS (use secondary-, or pick by cfg!(target_os = \"macos\")):\n{}",
        hits.join("\n")
    );
}
