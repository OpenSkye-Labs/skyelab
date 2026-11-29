//! Issue #47: an Edit approval's diff numbers its lines where they sit in the file, as the Changes tab does, and
//! shows no numbers when it can't know them (the snippet isn't in the file once, a replace-all, a MultiEdit, a file
//! it can't read).

use super::ask_detail::{PREVIEW_LINES, file_text, located};
use super::changes_model::LineKind;
use super::thread_model::ApprovalItem;
use serde_json::{Value, json};

fn edit(raw: Value) -> ApprovalItem {
    ApprovalItem {
        id: "1".into(),
        tool: "Edit".into(),
        summary: raw["file_path"].as_str().unwrap_or_default().into(),
        input: serde_json::to_string_pretty(&raw).expect("json"),
        raw,
        decision: None,
        rule: None,
    }
}

fn ten() -> String {
    (1..=10).map(|n| format!("line {n}\n")).collect()
}

#[test]
fn an_edit_on_line_7_is_numbered_7() {
    let a = edit(json!({"file_path": "/r/a.txt", "old_string": "line 7", "new_string": "line seven"}));
    let p = located(&a, PREVIEW_LINES, Some(&ten())).expect("a diff");
    let removed = p.lines.iter().find(|l| l.2 == LineKind::Removed).expect("removed");
    let added = p.lines.iter().find(|l| l.2 == LineKind::Added).expect("added");
    assert_eq!((removed.0, removed.1), (Some(7), None));
    assert_eq!((added.0, added.1), (None, Some(7)));
    // Context lines around the change count from there too.
    let a = edit(json!({"file_path": "/r/a.txt", "old_string": "line 6\nline 7\nline 8", "new_string": "line 6\nx\nline 8"}));
    let p = located(&a, PREVIEW_LINES, Some(&ten())).expect("a diff");
    assert_eq!(p.lines[0].0, Some(6));
    assert_eq!(p.lines.last().map(|l| l.1), Some(Some(8)));
}

#[test]
fn unknown_places_get_no_numbers() {
    let text = format!("{}line 7\n", ten());
    let once = ten();
    for (raw, file) in [
        // Twice in the file: which one is changed is the agent's guess, not ours to show.
        (json!({"file_path": "/r/a.txt", "old_string": "line 7", "new_string": "x"}), Some(text.as_str())),
        (json!({"file_path": "/r/a.txt", "old_string": "nope", "new_string": "x"}), Some(once.as_str())),
        (json!({"file_path": "/r/a.txt", "old_string": "line 7", "new_string": "x", "replace_all": true}), Some(once.as_str())),
        (json!({"file_path": "/r/a.txt", "old_string": "line 7", "new_string": "x"}), None),
        // Overlapping places count too: "x\nx" sits at lines 1 and 2 of "x\nx\nx".
        (json!({"file_path": "/r/a.txt", "old_string": "x\nx", "new_string": "y"}), Some("x\nx\nx\n")),
    ] {
        let p = located(&edit(raw.clone()), PREVIEW_LINES, file).expect("a diff");
        assert!(
            p.lines.iter().all(|l| l.0.is_none() && l.1.is_none()),
            "{raw}: {:?}",
            p.lines
        );
    }
}

#[test]
fn only_a_small_regular_file_inside_the_folder_is_read() {
    let dir = tempfile::tempdir().expect("tmp");
    let root = dir.path();
    std::fs::write(root.join("a.txt"), ten()).expect("write");
    std::fs::create_dir(root.join("sub")).expect("dir");
    std::fs::write(root.join("big.txt"), "x".repeat(3 * 1024 * 1024)).expect("write");
    let abs = |p: &str| root.join(p).display().to_string();
    assert_eq!(file_text(&abs("a.txt"), Some(root)).as_deref(), Some(ten().as_str()));
    assert_eq!(file_text(&abs("sub"), Some(root)), None, "a folder");
    assert_eq!(file_text(&abs("big.txt"), Some(root)), None, "too big to read while drawing");
    assert_eq!(file_text(&abs("missing.txt"), Some(root)), None);
    assert_eq!(file_text(&abs("a.txt"), None), None, "no folder, no read");
    let other = tempfile::tempdir().expect("tmp");
    std::fs::write(other.path().join("b.txt"), "b\n").expect("write");
    let outside = other.path().join("b.txt").display().to_string();
    assert_eq!(file_text(&outside, Some(root)), None, "outside the folder");
    assert_eq!(file_text(&format!("{}/../a.txt", abs("sub")), Some(root)), None, "climbs out by text");
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(other.path().join("b.txt"), root.join("link.txt")).expect("link");
        assert_eq!(file_text(&abs("link.txt"), Some(root)), None, "a link out of the folder");
    }
}

#[test]
fn a_multiedit_has_no_numbers_and_a_write_counts_from_1() {
    let multi = ApprovalItem {
        tool: "MultiEdit".into(),
        ..edit(json!({"file_path": "/r/a.txt", "edits": [
            {"old_string": "line 7", "new_string": "x"},
            {"old_string": "line 9", "new_string": "y"}
        ]}))
    };
    let p = located(&multi, PREVIEW_LINES, Some(&ten())).expect("a diff");
    assert!(p.lines.iter().all(|l| l.0.is_none() && l.1.is_none()), "{:?}", p.lines);
    let write = ApprovalItem {
        tool: "Write".into(),
        ..edit(json!({"file_path": "/r/a.txt", "content": "a\nb\n"}))
    };
    let p = located(&write, PREVIEW_LINES, Some(&ten())).expect("a diff");
    assert_eq!(p.lines.iter().map(|l| l.1).collect::<Vec<_>>(), [Some(1), Some(2)]);
}
