//! Acceptance (#238.1): GPUI's `focus_visible` hides a ring at any mouse move, so every ring in `crates/` goes
//! through the kit's keyboard-ring rule (`skyelab-ui/src/keyboard_ring.rs`), the one place allowed to style focus.

use std::path::Path;

fn scan(dir: &Path, found: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).expect("read dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "target") {
                continue;
            }
            scan(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs")
            && path
                .file_name()
                .is_some_and(|n| n != "keyboard_ring.rs" && n != "focus_ring_sites_test.rs")
        {
            let text = std::fs::read_to_string(&path).expect("read file");
            for (i, line) in text.lines().enumerate() {
                if line.contains(".focus_visible(") {
                    found.push(format!("{}:{}", path.display(), i + 1));
                }
            }
        }
    }
}

#[test]
fn no_ring_uses_gpuis_focus_visible() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut found = Vec::new();
    scan(&crates, &mut found);
    assert!(
        found.is_empty(),
        "use ui::keyboard_ring instead of .focus_visible at:\n{}",
        found.join("\n")
    );
}
