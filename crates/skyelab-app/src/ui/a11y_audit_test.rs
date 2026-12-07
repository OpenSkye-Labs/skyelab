//! Static accessibility audit for `crates/skyelab-app/src/`: fails if a custom `.on_click(...)` or left
//! `.on_mouse_down(...)` outside SkyeLab's accessible primitives lacks `.role(...)` or an accessible label on the
//! element itself, if a `ui::row(...)` / `row_surface(...)` caller omits `.aria_label(...)`, or if a right-click menu
//! has no `ui::MENU_ID_PREFIX` accessibility id (no AXShowMenu). Heuristic: it reads
//! source text, so docs/gpui/accessibility.md §8 says how to teach it a new helper.

use std::{
    fs,
    path::{Path, PathBuf},
};

#[path = "a11y_audit_scan_test.rs"]
mod scan;
use scan::*;

const PRIMITIVE_FILES: &[&str] = &[
    "skyelab-ui/src/button.rs",
    "skyelab-ui/src/choice.rs",
    "skyelab-ui/src/toast.rs",
    "skyelab-ui/src/toggle.rs",
    "skyelab-ui/src/components.rs",
];

fn collect_non_test_rs_files(dir: &Path, root: &Path, out: &mut Vec<(String, PathBuf)>) {
    let entries = fs::read_dir(dir).expect("read source dir");
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_non_test_rs_files(&path, root, out);
            continue;
        }
        let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if !name.ends_with(".rs")
            || name.ends_with("_test.rs")
            || name.ends_with("_tests.rs")
            || name == "tests.rs"
        {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .expect("strip src prefix")
            .to_string_lossy()
            .replace('\\', "/");
        out.push((rel, path));
    }
}

/// Files that open a right-click menu without AXShowMenu yet, each waiting on its issue: (path, issue). Remove the
/// entry with the fix; an entry that no longer matches fails the audit.
const MENU_GAPS: &[(&str, u32)] = &[];

/// Files whose right-click menu opens on a node another file draws: (path, the file that gives that node its
/// `MENU_ID_PREFIX` id). The dock's tabs are the kit's; `Panel::tab_menu` ties the id to the app's handler (#168).
const MENU_ELSEWHERE: &[(&str, &str)] = &[
    (
        "workspace/tab_context_menu.rs",
        "skyelab-ui/src/dock/tab.rs",
    ),
    ("workspace/tab_hits.rs", "skyelab-ui/src/dock/tab.rs"),
];

/// Whether `src` imports GPUI's `list` (a bare `list(..)` there is GPUI's, not a file's own helper).
fn imports_gpui_list(src: &str) -> bool {
    let mut from = 0;
    while let Some(at) = src[from..].find("use gpui::{") {
        let start = from + at;
        let end = src[start..].find('}').map_or(src.len(), |e| start + e);
        if src[start..end]
            .split(|c: char| c == ',' || c == '{' || c.is_whitespace())
            .any(|t| t == "list")
        {
            return true;
        }
        from = end;
    }
    false
}

/// Whether `src` builds a GPUI `list(..)` or `uniform_list(..)` (not a method, a `fn list` or another module's `list`).
fn builds_list(src: &str) -> bool {
    src.match_indices("list(").any(|(i, _)| {
        let before = &src[..i];
        if before.ends_with("uniform_") {
            return true;
        }
        let ident = before
            .chars()
            .last()
            .is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.');
        !ident
            && !before.ends_with("fn ")
            && (!before.ends_with("::") || before.ends_with("gpui::"))
    }) && (src.contains("gpui::list(") || imports_gpui_list(src) || src.contains("uniform_list("))
}

const BUILTINS: &[&str] = &[
    "Button::",
    "icon_button(",
    "Switch::",
    "Checkbox::",
    "SegmentedControl::",
    "Tabs::",
    "TabList",
    "PopupMenuItem::",
    "dialog_cancel(",
    "Toast::",
    ": Toast",
    "ui::row(",
    "ui::row_surface(",
    "row_surface(",
    "tinted_row(",
    "plain_row(",
    "tool_row",
];

/// Names of crate `fn`s whose every definition builds on a primitive, so a helper imported from another file counts.
fn accessible_fns(files: &[(String, String)]) -> std::collections::HashSet<String> {
    let mut verdicts: std::collections::HashMap<String, bool> = std::collections::HashMap::new();
    for (_, masked) in files {
        for (pos, _) in masked.match_indices("fn ") {
            let name: String = masked[pos + 3..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            if name.is_empty() {
                continue;
            }
            let body = fn_body(masked, pos);
            let ok = BUILTINS.iter().any(|k| body.contains(k)) || body.contains(".role(");
            *verdicts.entry(name).or_insert(true) &= ok;
        }
    }
    verdicts
        .into_iter()
        .filter(|(_, ok)| *ok)
        .map(|(name, _)| name)
        .collect()
}

/// Accessible helpers shared under a common name, as (`use` path, call): `thread_details_card.rs`'s `row`.
const IMPORTED_HELPERS: &[(&str, &str)] = &[("use super::card::{", "row(")];

fn has_accessible_primitive(
    expr: &str,
    full_file_masked: &str,
    crate_fns: &std::collections::HashSet<String>,
) -> bool {
    if BUILTINS.iter().any(|k| expr.contains(k))
        || IMPORTED_HELPERS
            .iter()
            .any(|(import, call)| full_file_masked.contains(import) && expr.contains(call))
    {
        return true;
    }
    // A file-local helper (`fn button(..)`, `let toggle = |..| ..`, a `let seg = SegmentedControl::new(..)` local or a
    // `note: Toast` parameter) counts when its definition builds on a primitive.
    let bytes = expr.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if !(bytes[i].is_ascii_alphabetic() || bytes[i] == b'_')
            || (i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_'))
        {
            i += 1;
            continue;
        }
        let end = i + bytes[i..]
            .iter()
            .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_')
            .count();
        let ident = &expr[i..end];
        i = end;
        let defs = [
            format!("fn {ident}("),
            format!("let {ident} = "),
            format!("let mut {ident} = "),
            format!("{ident}: "),
        ];
        let mut local = defs
            .iter()
            .flat_map(|def| {
                full_file_masked
                    .match_indices(def.as_str())
                    .map(move |(pos, _)| (def, pos))
            })
            .peekable();
        // A definition in this file decides; only a name it doesn't define falls back to the crate's `fn`s.
        if local.peek().is_none() {
            if expr[end..].starts_with('(') && crate_fns.contains(ident) {
                return true;
            }
            continue;
        }
        let builds_primitive = local.any(|(def, pos)| {
            // A `fn` reads its body; a `let` or a parameter only its own statement.
            let body = if def.starts_with("fn ") {
                fn_body(full_file_masked, pos)
            } else {
                let mut at = pos + def.len();
                let rest = full_file_masked[at..].trim_start_matches("move ");
                // Step over a closure's `|a, b|` so its commas don't end the statement.
                if let Some(params) = rest.strip_prefix('|') {
                    at = full_file_masked.len() - params.len()
                        + params.find('|').map_or(0, |close| close + 1);
                }
                statement_forward(full_file_masked, at)
            };
            BUILTINS.iter().any(|k| body.contains(k)) || body.contains(".role(")
        });
        if builds_primitive {
            return true;
        }
    }
    false
}

#[test]
fn audit_helpers_keep_scope_to_the_clicked_element() {
    let probe = "use gpui::div;\n#[cfg(test)]\nmod t;\nfn p() { div().id(1).child(Button::new(2)).on_click(|_, _, _| {}); }";
    let masked = blank_test_items(&mask_comments_and_strings(probe));
    assert_eq!(masked.len(), probe.len());
    assert!(
        masked.contains("fn p()"),
        "code after a test module must stay audited"
    );
    let (dot, _) = next_click_handler(&masked, 0).expect("finds the click");
    let recv = without_child_args(&resolve_receiver_context(&masked, dot));
    assert!(
        !has_accessible_primitive(&recv, &masked, &Default::default()),
        "a Button child must not make its clickable parent count as accessible"
    );
}

#[test]
fn custom_clickables_and_ui_rows_declare_role_and_label() {
    let src_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    collect_non_test_rs_files(&src_root, &src_root, &mut files);
    // The browser pane is UI too; its paths are reported from the crates folder (`skyelab-browser/src/..`).
    let crates = src_root.join("../..");
    let browser = crates.join("skyelab-browser/src");
    collect_non_test_rs_files(&browser, &crates, &mut files);
    // So is the kit (`skyelab-ui/src/..`).
    collect_non_test_rs_files(&crates.join("skyelab-ui/src"), &crates, &mut files);
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut violations = Vec::new();
    let sources: Vec<(String, String)> = files
        .into_iter()
        .map(|(rel, path)| {
            let raw = fs::read_to_string(&path).expect("read source file");
            (rel, blank_test_items(&mask_comments_and_strings(&raw)))
        })
        .collect();
    let crate_fns = accessible_fns(&sources);
    let mut menu_gaps_seen: Vec<String> = Vec::new();

    for (rel, masked) in &sources {
        let (rel, masked) = (rel.as_str(), masked.as_str());
        if PRIMITIVE_FILES.contains(&rel) {
            continue;
        }

        let mut scan = 0usize;
        while let Some((dot_pos, call)) = next_click_handler(masked, scan) {
            scan = dot_pos + call.len();

            let arg_end = balanced_paren_arg_end(masked, scan);
            let body = masked[scan..arg_end.saturating_sub(1)].trim();
            // A propagation guard, a press that only focuses a region (`this.focus.focus(..)`), or the client frame's
            // edge starting the compositor's own window resize, is not a control.
            let dots = body.matches('.').count();
            if (body.contains("stop_propagation") && dots <= 2)
                || (body.contains(".focus(") && dots <= 3)
                || (rel == "skyelab-ui/src/window_border.rs"
                    && body.contains("start_window_resize"))
            {
                continue;
            }

            let recv = without_child_args(&resolve_receiver_context(masked, dot_pos));
            let explicit_a11y = recv.contains(".role(")
                && (recv.contains(".aria_label(") || recv.contains(".accessibility_label("));
            if !explicit_a11y && !has_accessible_primitive(&recv, masked, &crate_fns) {
                violations.push(format!(
                    "{rel}:{}: `{call}...)` without accessible primitive or `.role(...)` + `.aria_label(...)`",
                    line_number(masked, dot_pos)
                ));
            }
        }

        // GPUI drops a reused view's a11y nodes from the frame's tree: views are cached only through `ui::cached_view`.
        if rel != "skyelab-ui/src/lib.rs" && !rel.starts_with("skyelab-browser/") {
            let mut from = 0;
            while let Some(at) = masked[from..].find(".cached(") {
                let pos = from + at;
                from = pos + ".cached(".len();
                violations.push(format!(
                    "{rel}:{}: `.cached(..)` drops the view from the a11y tree on reuse: use `ui::cached_view`",
                    line_number(masked, pos)
                ));
            }
        }

        // A dropdown trigger shows its value ("Opus", "Every 5 minutes"), so it needs a name saying what it picks.
        // Settings' `dropdown` sits in a row that is a group named by the setting; the Gallery is a demo.
        let mut from = 0;
        while let Some(at) = masked[from..].find("Button::new(") {
            let pos = from + at;
            from = pos + "Button::new(".len();
            let stmt = statement_forward(masked, pos);
            let trigger = stmt.contains(".dropdown_menu") || stmt.contains(".dropdown_caret(true)");
            // The trigger's own chain only: the menu closure's items have labels of their own.
            let stmt = stmt.split(".dropdown_menu").next().unwrap_or(stmt);
            let word_start = |f: usize| {
                f == 0
                    || !masked.as_bytes()[f - 1].is_ascii_alphanumeric()
                        && masked.as_bytes()[f - 1] != b'_'
            };
            let in_fn = masked[..pos]
                .rmatch_indices("fn ")
                .find(|&(f, _)| word_start(f))
                .map(|(f, _)| &masked[f + 3..])
                .unwrap_or("");
            let exempt = rel == "ui/gallery_sections.rs"
                || (rel == "settings/project_scope.rs" && in_fn.starts_with("dropdown("));
            if trigger
                && stmt.contains(".label(")
                && !stmt.contains(".accessibility_label(")
                && !exempt
            {
                violations.push(format!(
                    "{rel}:{}: dropdown trigger named only by its value: add `.accessibility_label(\"What: {{value}}\")`",
                    line_number(masked, pos)
                ));
            }
        }

        // ScrollIntoView sends vertical wheel events only: a synthetic horizontal one would also reach every vertical
        // page around it, which GPUI scrolls vertically by it. The image viewer pans a picture and holds no controls.
        // The dock's one tab strip scrolls its tabs sideways and registers no area: a vertical page there would scroll
        // the tabs.
        // A markdown table too wide for its lane scrolls sideways too (#187): it holds no controls, only link nodes,
        // whose press runs the link wherever it is drawn, and its scroll stays on x (`restrict_scroll_to_axis`).
        // A code block with Wrap lines off likewise (#333): only its text scrolls; its header's buttons stay outside.
        let sideways_ok = matches!(
            rel,
            "skyelab-ui/src/dock/tabs.rs"
                | "skyelab-ui/src/markdown/own/table.rs"
                | "skyelab-ui/src/markdown/own/code_block.rs"
        );
        let dock_strip = |call: &str| sideways_ok && call == ".overflow_x_scroll()";
        if sideways_ok && masked.matches(".overflow_x_scroll()").count() > 1 {
            violations.push(format!(
                "{rel}: only the tab strip, the table frame or the code text may scroll sideways"
            ));
        }
        for call in [".overflow_x_scroll()", ".overflow_scroll()"] {
            let mut from = 0;
            while let Some(at) = masked[from..].find(call) {
                let pos = from + at;
                from = pos + call.len();
                if rel != "workspace/image_viewer.rs"
                    && !dock_strip(call)
                    && !rel.starts_with("skyelab-browser/")
                {
                    violations.push(format!(
                        "{rel}:{}: `{call}` scrolls sideways, which agent-desktop can't scroll a control into (docs/gpui/accessibility.md §7)",
                        line_number(masked, pos)
                    ));
                }
            }
        }

        // A scroll container registers where it is on screen, so controls inside it can be scrolled into view.
        if !rel.starts_with("skyelab-browser/") {
            for call in [
                ".overflow_y_scroll()",
                ".overflow_x_scroll()",
                ".overflow_scroll()",
            ] {
                let mut from = 0;
                while let Some(at) = masked[from..].find(call) {
                    let pos = from + at;
                    from = pos + call.len();
                    if !dock_strip(call)
                        && !statement_forward(masked, pos).contains(".a11y_scroll_area(")
                    {
                        violations.push(format!(
                            "{rel}:{}: `{call}` without `.a11y_scroll_area()`",
                            line_number(masked, pos)
                        ));
                    }
                }
            }
        }

        // A virtualized list scrolls by itself: its wrapper registers it as a scroll area, so a Tab stop in a row is
        // scrolled into view (#190).
        if !rel.starts_with("skyelab-browser/")
            && builds_list(masked)
            && !masked.contains(".a11y_list_area")
            && !masked.contains(".a11y_uniform_list_area()")
        {
            violations.push(format!(
                "{rel}: builds a `list` / `uniform_list` with no `.a11y_list_area(..)` / `.a11y_uniform_list_area()` on its wrapper"
            ));
        }

        // A right-click menu is reachable without a mouse only through AXShowMenu, which needs the element's
        // accessibility id to start with `ui::MENU_ID_PREFIX` (#125, #157). A file that opens a menu on a right
        // press must set one; a press that only stops propagation or closes a menu (its own backdrop) is not one.
        let mut from = 0;
        while let Some(at) = masked[from..].find(".on_mouse_down(") {
            let pos = from + at;
            from = pos + ".on_mouse_down(".len();
            let arg_end = balanced_paren_arg_end(masked, from);
            let args = &masked[from..arg_end.saturating_sub(1)];
            let right = args.trim_start().starts_with("MouseButton::Right")
                || args.trim_start().starts_with("gpui::MouseButton::Right");
            let guard = args.contains("stop_propagation")
                && (!args.contains("menu") || args.contains("close"));
            let elsewhere = MENU_ELSEWHERE
                .iter()
                .find(|(file, _)| *file == rel)
                .map(|(_, by)| {
                    sources
                        .iter()
                        .any(|(f, src)| f == by && src.contains("MENU_ID_PREFIX"))
                });
            if right && !guard && !masked.contains("MENU_ID_PREFIX") && elsewhere != Some(true) {
                match MENU_GAPS.iter().find(|(file, _)| *file == rel) {
                    Some(_) => menu_gaps_seen.push(rel.to_owned()),
                    None => violations.push(format!(
                        "{rel}:{}: a right-click menu with no `ui::MENU_ID_PREFIX` accessibility id, so no AXShowMenu",
                        line_number(masked, pos)
                    )),
                }
            }
        }

        for row_call in ["ui::row(", "row_surface("] {
            let mut rscan = 0usize;
            while let Some(offset) = masked[rscan..].find(row_call) {
                let call_pos = rscan + offset;
                rscan = call_pos + row_call.len();
                let stmt = statement_forward(masked, call_pos);
                let has_label =
                    stmt.contains(".aria_label(") || stmt.contains(".accessibility_label(");
                if !has_label {
                    violations.push(format!(
                        "{rel}:{}: `{row_call}...)` call missing `.aria_label(...)`",
                        line_number(masked, call_pos)
                    ));
                }
            }
        }
    }

    for (file, issue) in MENU_GAPS {
        if !menu_gaps_seen.iter().any(|f| f == file) {
            violations.push(format!(
                "{file}: listed in MENU_GAPS (#{issue}) but now sets a menu id or opens no menu: drop the entry"
            ));
        }
    }
    assert!(
        violations.is_empty(),
        "accessibility audit found missing roles/labels:\n{}",
        violations.join("\n")
    );
}
