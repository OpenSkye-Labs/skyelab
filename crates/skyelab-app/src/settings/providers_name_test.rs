//! Acceptance (criterion 1): the section is "Providers" (T3's name) in the rail, the heading and search, and no
//! UI string or doc still sends people to the old "Accounts" page name.

use super::rig;
use crate::settings::{Section, nav};
use gpui::TestAppContext;
use std::path::Path;

#[gpui::test]
fn the_rail_and_heading_say_providers(cx: &mut TestAppContext) {
    let (_rig, cx) = rig::open(&["work"], 1200., 900., cx);
    let tree = rig::tree(cx);
    let rail = tree
        .iter()
        .find(|s| s.accessibility_id() == Some("settings-nav-accounts"))
        .expect("the rail button for the section");
    assert_eq!(rail.label(), Some("Providers"));
    let heading = |name: &str| {
        tree.iter()
            .any(|s| s.role() == Some(gpui::accesskit::Role::Heading) && s.label() == Some(name))
    };
    assert!(heading("Providers"), "no Providers heading");
    assert!(
        !heading("Accounts"),
        "the old Accounts heading is still drawn"
    );
}

#[test]
fn search_finds_providers_by_either_word() {
    for word in ["providers", "accounts", "add account"] {
        assert!(
            nav::search(word)
                .iter()
                .any(|(s, _)| *s == Section::Accounts),
            "{word:?} doesn't find Providers"
        );
    }
    assert!(
        nav::search("providers")
            .iter()
            .any(|(_, title)| *title == "Providers")
    );
}

/// "Settings" then separators (`,` `→` `>` and spaces) then "Accounts", or "Accounts settings".
fn names_old_page(line: &str) -> bool {
    // Markdown bold and a "(⌘,)" key between "Settings" and the arrow don't change the path it names.
    let line = &line
        .replace("**", "")
        .replace(" (<kbd>⌘,</kbd>)", "")
        .replace(" (⌘,)", "");
    if line.contains(concat!("Accounts", " settings"))
        || line.contains(concat!(" in ", "Accounts\""))
    {
        return true;
    }
    line.match_indices("Settings").any(|(at, word)| {
        let rest = &line[at + word.len()..];
        let gap: String = rest
            .chars()
            .take_while(|c| c.is_whitespace() || matches!(c, ',' | '→' | '>'))
            .collect();
        gap.chars().any(|c| matches!(c, ',' | '→' | '>'))
            && rest[gap.len()..].starts_with("Accounts")
    })
}

fn scan(dir: &Path, hits: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        let p = e.path();
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        if p.is_dir() {
            if !matches!(name, "target" | "tests" | "fixtures") {
                scan(&p, hits);
            }
            continue;
        }
        let shipped =
            (name.ends_with(".rs") && !name.ends_with("_test.rs") && !name.contains("rig"))
                || name.ends_with(".md");
        if !shipped {
            continue;
        }
        let text = std::fs::read_to_string(&p).unwrap_or_default();
        for (n, line) in text.lines().enumerate() {
            if names_old_page(line) {
                hits.push(format!("{}:{}: {}", p.display(), n + 1, line.trim()));
            }
        }
    }
}

#[test]
fn the_matcher_reads_every_old_spelling() {
    assert!(names_old_page("open Settings → Accounts to log in"));
    assert!(names_old_page("add one in Settings, Accounts"));
    assert!(names_old_page("Settings > Accounts"));
    assert!(names_old_page(concat!("Open Accounts", " settings")));
    assert!(!names_old_page("Settings → Providers"));
    assert!(names_old_page(
        "open Settings (<kbd>⌘,</kbd>) → **Accounts**"
    ));
    assert!(names_old_page(concat!(
        "set its GitHub folder in ",
        "Accounts\","
    )));
    assert!(!names_old_page("Settings Accounts")); // no separator: not a path
}

#[test]
fn nothing_points_at_the_old_page_name() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut hits = Vec::new();
    scan(&root.join("crates"), &mut hits);
    scan(&root.join("docs"), &mut hits);
    let readme = root.join("README.md");
    for (n, line) in std::fs::read_to_string(&readme)
        .unwrap_or_default()
        .lines()
        .enumerate()
    {
        if names_old_page(line) {
            hits.push(format!("README.md:{}: {}", n + 1, line.trim()));
        }
    }
    assert!(
        hits.is_empty(),
        "say Settings → Providers:\n{}",
        hits.join("\n")
    );
}
