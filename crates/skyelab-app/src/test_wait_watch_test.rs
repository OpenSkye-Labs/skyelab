//! A test that runs a real folder watch waits and sends input through `test_wait`, never `run_until_parked`,
//! `advance_clock` or a gpui helper that ends in one: those run the executor with no deadline, and the watch's thread can keep waking work faster than it drains, so the
//! test spins to nextest's 180 s kill with no message (#242, then #267 in a test that skipped `test_wait`).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// Calls that run the executor with no deadline, and what a watch test uses instead. gpui's input and window helpers
/// end in a bare `run_until_parked`; the bounded ones dispatch through the non-draining call underneath, then settle.
const UNBOUNDED: [(&str, &str); 13] = [
    (".run_until_parked()", "test_wait::settle or wait_until"),
    (".advance_clock(", "test_wait::wait_ticking"),
    (".add_window_view(", "test_wait::window_view"),
    (".add_empty_window(", "test_wait::window_view"),
    (".dispatch_action(", "test_wait::act"),
    (".simulate_keystrokes(", "test_wait::keys"),
    (".simulate_input(", "test_wait::keys"),
    (
        ".simulate_event(",
        "window.dispatch_event in cx.update, then test_wait::settle",
    ),
    (
        ".simulate_click(",
        "window.dispatch_event in cx.update, then test_wait::settle",
    ),
    (
        ".simulate_mouse_",
        "window.dispatch_event in cx.update, then test_wait::settle",
    ),
    (
        ".simulate_modifiers_change(",
        "window.dispatch_event in cx.update, then test_wait::settle",
    ),
    (
        ".simulate_capslock_change(",
        "window.dispatch_event in cx.update, then test_wait::settle",
    ),
    (
        ".deactivate_window(",
        "nothing: gpui has no blur that skips the drain, so blur in a test without a real folder watch",
    ),
];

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

/// What a file takes from other `*_test` modules (`use super::x_test::{a, b as c};`, over several lines too): the
/// local name, the declared one and that module.
fn imports(src: &str) -> Vec<(String, String, String)> {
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
            let (declared, local) = n.split_once(" as ").unwrap_or((n, n));
            out.push((
                local.trim().to_owned(),
                declared.trim().to_owned(),
                module.clone(),
            ));
        }
    }
    out
}

/// Whether `body` calls the free fn `name` (not a method, not a longer name ending in it).
fn calls(body: &str, name: &str) -> bool {
    let call = format!("{name}(");
    body.match_indices(&call).any(|(i, _)| {
        !body[..i]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.')
    })
}

/// Every fn `module::name` reaches: itself and the helpers it calls, in its file or an imported `*_test` module.
fn reach(
    files: &HashMap<String, String>,
    module: &str,
    name: &str,
) -> Vec<(String, String, String)> {
    let body = |m: &str, n: &str| {
        files
            .get(m)
            .and_then(|s| fns(s).into_iter().find(|(f, _)| f == n))
            .map(|(_, b)| b)
    };
    let mut todo = vec![(module.to_owned(), name.to_owned())];
    let (mut seen, mut out) = (BTreeSet::new(), Vec::new());
    while let Some((m, n)) = todo.pop() {
        if !seen.insert((m.clone(), n.clone())) {
            continue;
        }
        let Some(b) = body(&m, &n) else { continue };
        let here = files.get(&m).map(String::as_str).unwrap_or("");
        for (callee, _) in fns(here) {
            if callee != n && calls(&b, &callee) {
                todo.push((m.clone(), callee));
            }
        }
        for (local, declared, from) in imports(here) {
            if calls(&b, &local) {
                todo.push((from, declared));
            }
        }
        out.push((m, n, b));
    }
    out
}

/// The unbounded calls in each fn that runs a real folder watch (itself or through a helper), and in every helper it
/// reaches, each with the root that reaches it and the bounded replacement.
fn offenders(files: &HashMap<String, String>) -> BTreeSet<String> {
    let watch = concat!("folder_watch", "::init");
    let mut bad = BTreeMap::new();
    for (module, src) in files {
        for (name, _) in fns(src) {
            let reached = reach(files, module, &name);
            if !reached.iter().any(|(_, _, b)| b.contains(watch)) {
                continue;
            }
            for (m, n, body) in &reached {
                for (call, instead) in UNBOUNDED.iter().filter(|(c, _)| body.contains(c)) {
                    bad.entry(format!("{m}::{n} calls {call}: use {instead}"))
                        .or_insert_with(|| format!("{module}::{name}"));
                }
            }
        }
    }
    bad.into_iter()
        .map(|(o, root)| format!("{o} (in {root})"))
        .collect()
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
        "a test that runs a real folder watch must wait and send input through crate::test_wait, never \
         run_until_parked, advance_clock or a gpui helper that ends in one: they have no deadline (#242, #267):\n{}",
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
            "b_test::inner calls .run_until_parked(): use test_wait::settle or wait_until (in a_test::watched)",
            "c_test::shot calls .advance_clock(: use test_wait::wait_ticking (in a_test::watched)",
        ]
    );
}

/// Whether `offenders` names `who` (`module::fn`) for `call`.
fn flags(files: &[(&str, String)], who: &str, call: &str) -> bool {
    let files = files
        .iter()
        .map(|(m, s)| ((*m).to_owned(), s.clone()))
        .collect();
    offenders(&files)
        .iter()
        .any(|o| o.starts_with(&format!("{who} ")) && o.contains(call))
}

/// gpui's input and window helpers end in a bare `run_until_parked` too (review on #270).
#[test]
fn the_check_flags_gpui_helpers_that_drain() {
    let watch = concat!("folder_watch", "::init");
    let src = format!(
        "fn watched() {{\n    cx.update({watch});\n    cx.simulate_keystrokes(\"down\");\n}}\n"
    );
    assert!(flags(
        &[("a_test", src)],
        "a_test::watched",
        ".simulate_keystrokes("
    ));
}

/// A helper imported under another name is found by that name (review on #270).
#[test]
fn the_check_follows_an_aliased_import() {
    let watch = concat!("folder_watch", "::init");
    let a = format!(
        "use super::b_test::open as open_tab;\nfn watched() {{\n    cx.update({watch});\n    open_tab(cx);\n}}\n"
    );
    let b = "pub(super) fn open() {\n    cx.run_until_parked();\n}\n".to_owned();
    assert!(flags(
        &[("a_test", a), ("b_test", b)],
        "b_test::open",
        ".run_until_parked()"
    ));
}

/// A test whose watch starts in a helper it calls is checked too (review on #270).
#[test]
fn the_check_covers_a_watch_started_by_a_helper() {
    let watch = concat!("folder_watch", "::init");
    let src = format!(
        "fn start_watch() {{\n    cx.update({watch});\n}}\n\
         fn watched() {{\n    start_watch(cx);\n    cx.run_until_parked();\n}}\n"
    );
    assert!(flags(
        &[("a_test", src)],
        "a_test::watched",
        ".run_until_parked()"
    ));
}
