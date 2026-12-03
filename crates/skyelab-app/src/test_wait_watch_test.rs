//! A test that runs a real folder watch waits through `test_wait`, never `run_until_parked` or `advance_clock`:
//! those run the executor with no deadline, and the watch's thread can keep waking work faster than it drains, so the
//! test spins to nextest's 180 s kill with no message (#242, then #267 in a test that skipped `test_wait`).

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// Calls that run the executor with no deadline.
const UNBOUNDED: [&str; 2] = [".run_until_parked()", ".advance_clock("];

/// Every `.rs` file under `dir`.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("read src") {
        let p = e.expect("entry").path();
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// The file's top-level fns, by name: each runs from its `fn` line to the next top-level `fn`.
fn fns(src: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for line in src.lines() {
        let item = ["fn ", "pub fn ", "pub(super) fn ", "pub(crate) fn "]
            .iter()
            .find_map(|p| line.strip_prefix(p));
        if let Some(rest) = item {
            let name = rest.split(['(', '<']).next().unwrap_or("").to_owned();
            out.push((name, String::new()));
        }
        if let Some((_, body)) = out.last_mut() {
            body.push_str(line);
            body.push('\n');
        }
    }
    out
}

/// The names a file takes from other `*_test` modules (`use super::x_test::{a, b};`, over several lines too), with
/// that module.
fn imports(src: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for stmt in src.split(';') {
        let Some(rest) = stmt.rfind("use ").map(|i| &stmt[i + 4..]) else {
            continue;
        };
        let Some((path, names)) = rest.split_once("_test::") else {
            continue;
        };
        let module = format!("{}_test", path.rsplit("::").next().unwrap_or(path));
        let names = names.trim().trim_matches(['{', '}']);
        for n in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
            out.push((n.to_owned(), module.clone()));
        }
    }
    out
}

/// The unbounded calls in each watch test and in every helper it reaches (same file or an imported `*_test` one).
fn offenders(files: &HashMap<String, String>) -> BTreeSet<String> {
    let watch = concat!("folder_watch", "::init");
    let mut bad = BTreeSet::new();
    for (module, src) in files {
        for (name, body) in fns(src).iter().filter(|(_, b)| b.contains(watch)) {
            let mut todo = vec![(module.clone(), name.clone(), body.clone())];
            let mut seen = BTreeSet::new();
            while let Some((m, n, body)) = todo.pop() {
                if !seen.insert((m.clone(), n.clone())) {
                    continue;
                }
                for call in UNBOUNDED.iter().filter(|c| body.contains(*c)) {
                    bad.insert(format!(
                        "{m}::{n} (reached from {module}::{name}) calls {call}"
                    ));
                }
                let here = files.get(&m).map(String::as_str).unwrap_or("");
                let from = imports(here);
                let mut scopes = vec![m.clone()];
                scopes.extend(from.iter().map(|(_, m)| m.clone()));
                for scope in scopes {
                    let Some(src) = files.get(&scope) else {
                        continue;
                    };
                    for (callee, cbody) in fns(src) {
                        let visible =
                            scope == m || from.iter().any(|(i, s)| *s == scope && *i == callee);
                        if visible && callee != n && body.contains(&format!("{callee}(")) {
                            todo.push((scope.clone(), callee, cbody));
                        }
                    }
                }
            }
        }
    }
    bad
}

#[test]
fn folder_watch_tests_never_run_the_executor_unbounded() {
    let mut paths = Vec::new();
    sources(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut paths,
    );
    let files: HashMap<String, String> = paths
        .iter()
        .map(|p| {
            let module = p.file_stem().expect("stem").to_string_lossy().into_owned();
            (module, std::fs::read_to_string(p).expect("read"))
        })
        .collect();
    let bad = offenders(&files);
    assert!(
        bad.is_empty(),
        "a test that runs a real folder watch must wait through crate::test_wait (wait_until, settle), \
         never run_until_parked or advance_clock, which have no deadline (#242, #267):\n{}",
        bad.into_iter().collect::<Vec<_>>().join("\n")
    );
}

/// The check reaches helpers through imports and calls, and leaves tests without a watch alone.
#[test]
fn the_check_follows_helpers_into_imported_test_modules() {
    let watch = concat!("folder_watch", "::init");
    let files = HashMap::from([
        (
            "a_test".to_owned(),
            format!(
                "use super::b_test::{{open}};\nuse crate::workspace::c_test::{{\n    other,\n    shot,\n}};\n\
                 fn watched() {{\n    cx.update({watch});\n    open(cx);\n    shot(cx);\n}}\n\
                 fn plain() {{\n    cx.run_until_parked();\n}}\n"
            ),
        ),
        (
            "b_test".to_owned(),
            "pub(super) fn open() {\n    inner(cx);\n}\nfn inner() {\n    cx.run_until_parked();\n}\n\
             fn unused() {\n    cx.run_until_parked();\n}\n"
                .to_owned(),
        ),
        (
            "c_test".to_owned(),
            "pub(crate) fn shot() {\n    cx.executor().advance_clock(d);\n}\n".to_owned(),
        ),
    ]);
    assert_eq!(
        offenders(&files).into_iter().collect::<Vec<_>>(),
        [
            "b_test::inner (reached from a_test::watched) calls .run_until_parked()",
            "c_test::shot (reached from a_test::watched) calls .advance_clock(",
        ]
    );
}
