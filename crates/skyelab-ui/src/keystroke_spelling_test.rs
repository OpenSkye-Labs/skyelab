//! CI green (.agent/plans/2026-11-29-ci-green.md), criterion 3: a test presses an edit key (copy, cut, paste, select
//! all, undo, redo) the way this OS binds it. A bare `"cmd-c"` is Super-C on Linux and Windows, where the binding is
//! Ctrl-C, so the test checks nothing there (or fails only in CI). Spell it `secondary-c`, or pick by
//! `cfg!(target_os = "macos")` / the harness's `key`, `cmd` and `redo` helpers.

use std::{fs, path::Path};

const EDIT_KEYS: &[&str] = &["cmd-a", "cmd-c", "cmd-v", "cmd-x", "cmd-z", "cmd-shift-z"];
/// Test modules built only on macOS (dictation).
const MAC_ONLY: &[&str] = &["composer_voice_keys_test.rs"];

/// One keystroke: a modifier combo, a named key or a single character (a message's words are none of these).
fn is_key(k: &str) -> bool {
    const NAMED: &[&str] = &[
        "backspace", "delete", "enter", "escape", "tab", "space", "left", "right", "up", "down", "home", "end",
        "pageup", "pagedown",
    ];
    k.contains('-') || NAMED.contains(&k) || k.chars().count() == 1
}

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
            // A macOS branch picks the key; `not(target_os = "macos")` is the other OSes, where cmd- is wrong.
            let mac_branch = near.contains("macos") && !near.contains("not(target_os");
            if line.contains("KeyBinding::new") || line.contains("key(") || mac_branch {
                continue;
            }
            // Each key of every quoted literal (`"cmd-a backspace"`); a message only naming "cmd-c" has other words.
            for lit in line.split('"').skip(1).step_by(2) {
                let keys: Vec<&str> = lit.split_whitespace().collect();
                let keystrokes = keys.iter().all(|k| is_key(k));
                if keystrokes && keys.iter().any(|k| EDIT_KEYS.contains(k)) {
                    let rel = path.strip_prefix(root).unwrap_or(&path).display();
                    hits.push(format!("{rel}:{}: \"{lit}\"", n + 1));
                }
            }
        }
    }
}

#[test]
fn edit_keys_in_tests_are_spelled_for_every_os() {
    // The kit's tests and the app's, reported from the crates folder.
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut hits = Vec::new();
    for src in ["skyelab-ui/src", "skyelab-app/src"] {
        scan(&crates.join(src), &crates, &mut hits);
    }
    assert!(
        hits.is_empty(),
        "edit keys spelled cmd- for every OS (use secondary-, or pick by cfg!(target_os = \"macos\")):\n{}",
        hits.join("\n")
    );
}
