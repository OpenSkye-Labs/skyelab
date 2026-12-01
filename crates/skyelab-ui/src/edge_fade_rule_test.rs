//! #199: every sideways scroller draws an edge cue (`edge_fade`), or nothing says there's more past its edge. A file
//! under `crates/*/src` that scrolls on x (`overflow_x_scroll`, or `overflow_scroll` on both axes) also calls
//! `edge_fades`, or is listed below with the reason it needs none. Keep the list short.

use std::{fs, path::Path};

/// Scrollers that show their hidden part another way, with why.
const EXCEPTIONS: &[(&str, &str)] = &[(
    "skyelab-app/src/workspace/image_viewer.rs",
    "a zoomed image is cut at the frame's edge mid-picture, and its scrollbars show the rest",
)];

fn sources(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).expect("read a dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs")
            && !path.to_string_lossy().ends_with("_test.rs")
        {
            out.push(path);
        }
    }
}

#[test]
fn every_sideways_scroller_draws_an_edge_cue() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for krate in fs::read_dir(&root).expect("read crates/").flatten() {
        let src = krate.path().join("src");
        if src.is_dir() {
            sources(&src, &mut files);
        }
    }
    let mut missing = Vec::new();
    let mut scrollers = Vec::new();
    for path in files {
        let text = fs::read_to_string(&path).expect("read a source file");
        let rel = path.strip_prefix(&root).expect("under crates/").to_string_lossy().replace('\\', "/");
        if rel.ends_with("edge_fade.rs") {
            continue;
        }
        if !(text.contains(".overflow_x_scroll()") || text.contains(".overflow_scroll()")) {
            continue;
        }
        scrollers.push(rel.clone());
        if !text.contains("edge_fades(") && !EXCEPTIONS.iter().any(|(f, _)| *f == rel) {
            missing.push(rel);
        }
    }
    assert!(
        missing.is_empty(),
        "NO_EDGE_CUE: these scroll sideways without `edge_fade::edge_fades` (docs/gpui/kit.md): {missing:?}"
    );
    for (file, why) in EXCEPTIONS {
        assert!(scrollers.iter().any(|s| s == file), "stale exception {file} ({why}): it no longer scrolls sideways");
    }
    assert!(scrollers.len() >= 3, "precondition: the walk finds the known scrollers, found {scrollers:?}");
}
