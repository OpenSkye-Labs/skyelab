//! Stage 8i: the browser and terminal crates draw with our kit only. No source or test of theirs names gpui-component,
//! gpui-base or their icon assets; neither Cargo.toml depends on them (gpui-webview stays); and each crate's
//! clippy.toml carries the kit's bans, since clippy reads only the nearest one.

use std::{
    fs,
    path::{Path, PathBuf},
};

const REPLACED: [&str; 3] = ["gpui_component", "gpui_base", "gpui_kit_assets"];

fn crates_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read a source dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Every word of `line`, so `gpui_component::init`, `use gpui_base::{..}` and `gpui_kit_assets::Assets` all count.
fn names_a_replaced_crate(line: &str) -> bool {
    line.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .any(|w| REPLACED.contains(&w))
}

fn bans(krate: &str) -> Vec<String> {
    let text =
        fs::read_to_string(crates_root().join(krate).join("clippy.toml")).unwrap_or_default();
    let mut paths: Vec<String> = text
        .lines()
        .filter_map(|l| l.split("path = \"").nth(1))
        .filter_map(|rest| rest.split('"').next())
        .map(str::to_owned)
        .collect();
    paths.sort();
    paths
}

#[test]
fn the_browser_and_terminal_are_on_our_kit() {
    let kit = bans("skyelab-ui");
    assert!(kit.len() > 10, "the kit's bans are read: {kit:?}");
    let mut hits = Vec::new();
    for krate in ["skyelab-browser", "skyelab-terminal"] {
        let dir = crates_root().join(krate);
        let mut files = Vec::new();
        for sub in ["src", "tests"] {
            if dir.join(sub).exists() {
                sources(&dir.join(sub), &mut files);
            }
        }
        assert!(files.len() > 5, "{krate}'s sources are read");
        for path in files {
            let src = fs::read_to_string(&path).expect("read a source");
            let rel = path
                .strip_prefix(crates_root())
                .unwrap_or(&path)
                .display()
                .to_string();
            for (n, line) in src.lines().enumerate() {
                if names_a_replaced_crate(line) {
                    hits.push(format!("{rel}:{}: {}", n + 1, line.trim()));
                }
            }
        }
        let manifest = fs::read_to_string(dir.join("Cargo.toml")).expect("read Cargo.toml");
        for dep in ["gpui-component", "gpui-base", "gpui-kit-assets"] {
            if manifest.lines().any(|l| l.trim_start().starts_with(dep)) {
                hits.push(format!("{krate}/Cargo.toml depends on {dep}"));
            }
        }
        if bans(krate) != kit {
            hits.push(format!("{krate}/clippy.toml does not carry the kit's bans"));
        }
    }
    assert!(hits.is_empty(), "{}", hits.join("\n"));
}

#[test]
fn the_scan_sees_every_spelling() {
    let base = ["gpui", "_base"].concat();
    let component = ["gpui", "_component"].concat();
    for line in [
        format!("use {base}::test_support::snapshots;"),
        format!("        {component}::init(cx);"),
        format!("use {component}::{{ActiveTheme as _, menu::ContextMenuExt as _}};"),
        format!("    {component}::Icon::new(IconName::Globe)"),
    ] {
        assert!(names_a_replaced_crate(&line), "{line}");
    }
    assert!(!names_a_replaced_crate("use gpui_webview::WebView;"));
    assert!(!names_a_replaced_crate("use skyelab_ui::ActiveTheme as _;"));
}
