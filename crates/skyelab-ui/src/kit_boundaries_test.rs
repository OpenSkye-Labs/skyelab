//! SkyeLab runs on its own kit: no file under `crates/` names the old kit's crates, in any spelling, except the
//! `Cargo.toml` lines that still list them as dependencies (the next stage removes those). Code, comments, docs,
//! `clippy.toml` and the frozen test records all count, so nothing can reach the old kit by any path.

use std::{
    fs,
    path::{Path, PathBuf},
};

/// The three crate names without their `gpui` prefix, assembled so this file doesn't name them itself.
fn replaced() -> [String; 3] {
    [
        ["com", "ponent"].concat(),
        ["ba", "se"].concat(),
        ["kit", "?", "assets"].concat(),
    ]
}

/// Whether `text` names one of the crates: `gpui`, an optional `-`, `_` or space, then the name, in any case.
fn names_a_replaced_crate(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let names = replaced();
    lower.match_indices("gpui").any(|(at, _)| {
        let rest = &lower[at + 4..];
        let rest = rest.strip_prefix(['-', '_', ' ']).unwrap_or(rest);
        let after = |name: &str| match name.split_once('?') {
            Some((a, b)) => rest
                .strip_prefix(a)
                .map(|r| r.strip_prefix(['-', '_', ' ']).unwrap_or(r))
                .and_then(|r| r.strip_prefix(b)),
            None => rest.strip_prefix(name),
        };
        // The name must end there (a plural or `_s` still counts): "GPUI-based" is prose, not the crate.
        let ends = |r: &str| {
            let r = r.strip_prefix('s').unwrap_or(r);
            !r.starts_with(|c: char| c.is_ascii_alphabetic())
        };
        names.iter().any(|name| after(name).is_some_and(ends))
    })
}

fn crates_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("read a dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "target") {
                files(&path, out);
            }
        } else {
            out.push(path);
        }
    }
}

/// A `Cargo.toml` may list a crate only as a dependency under its own name (`gpui-x.workspace = true`,
/// `gpui-x = { .. }`): never renamed, so code can't reach it under another name either.
fn manifest_line_ok(line: &str) -> bool {
    let code = line.split('#').next().unwrap_or_default();
    if !names_a_replaced_crate(code) {
        return true;
    }
    let key = code.split(['=', '.']).next().unwrap_or_default().trim();
    names_a_replaced_crate(key) && !code.contains("package")
}

#[test]
fn no_file_but_cargo_toml_names_the_replaced_crates() {
    let mut all = Vec::new();
    files(&crates_root(), &mut all);
    assert!(all.len() > 1000, "the crates are read: {}", all.len());
    let mut hits = Vec::new();
    for path in all {
        let Ok(text) = fs::read_to_string(&path) else {
            continue; // binary files (icons are SVG text and are read)
        };
        let rel = path.strip_prefix(crates_root()).unwrap_or(&path).display().to_string();
        let manifest = path.file_name().is_some_and(|n| n == "Cargo.toml");
        for (n, line) in text.lines().enumerate() {
            let bad = if manifest {
                !manifest_line_ok(line)
            } else {
                names_a_replaced_crate(line)
            };
            if bad {
                hits.push(format!("{rel}:{}: {}", n + 1, line.trim()));
            }
        }
    }
    assert!(hits.is_empty(), "{} lines:\n{}", hits.len(), hits.join("\n"));
}

#[test]
fn the_scan_sees_every_spelling_and_no_longer_names() {
    let [c, b, _] = replaced();
    for line in [
        format!("use gpui_{b}::test_support::snapshots;"),
        format!("        gpui_{c}::init(cx);"),
        format!("// as gpui-{c} 0.11 does"),
        format!("the GPUI {c} crate"),
        format!("Gpui{c}"),
        format!("gpui-{c}s and gpui_{b}_s"),
        ["gpui-kit", "-assets = \"=0.11.0\""].concat(),
        ["use gpui_kit", "_assets::Assets;"].concat(),
        ["gpui kit", " assets"].concat(),
    ] {
        assert!(names_a_replaced_crate(&line), "{line}");
    }
    for line in [
        "use gpui_webview::WebView;",
        "use gpui::{App, Window};",
        "gpui-pre = \"=0.3.14\"",
        "our kit's components",
        "a gpui kit",
        "a GPUI-based renderer",
    ] {
        assert!(!names_a_replaced_crate(line), "{line}");
    }
    assert!(manifest_line_ok(&format!("gpui-{c}.workspace = true")));
    assert!(manifest_line_ok(&format!("gpui-{b} = {{ workspace = true, features = [\"test-support\"] }}")));
    assert!(manifest_line_ok("gpui.workspace = true # not gpui_x"));
    assert!(!manifest_line_ok(&format!("kit = {{ package = \"gpui-{c}\" }}")));
    // A manifest's comments may say where a pin came from; that is the next stage's to remove with the lines.
    assert!(manifest_line_ok(&format!("syntect.workspace = true # as gpui-{c} does")));
}
