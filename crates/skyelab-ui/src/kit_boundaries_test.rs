use std::{fs, path::Path};

/// One stage of the own UI kit: the names it took over from these crates, and the files that still name them on
/// purpose (bridges, parity tests).
struct Row {
    stage: &'static str,
    crates: &'static [&'static str],
    names: &'static [&'static str],
    allowed: &'static [&'static str],
}

const ROWS: &[Row] = &[
    Row {
        stage: "2a theme",
        crates: &["gpui_component"],
        names: &[
            "ActiveTheme",
            "Theme",
            "ThemeMode",
            "ThemeColor",
            "ThemeConfig",
            "ThemeRegistry",
            "theme",
        ],
        allowed: &[
            "theme_bridge.rs",
            "theme_match_test.rs",
            // Reads gpui-component's `*_light` as its reference.
            "terminal_brights_parity_test.rs",
            "theme_switch_test.rs",
            "motion_test.rs",
            "small_pieces_parity_test.rs",
            "scrollbar_parity_test.rs",
            "scrollbar_theme_test.rs",
        ],
    },
    Row {
        stage: "2b layout and icon",
        crates: &["gpui_component", "gpui_base"],
        names: &["h_flex", "v_flex", "Icon", "IconName"],
        allowed: &["icon_layout_test.rs"],
    },
    Row {
        stage: "3 menus and popovers",
        crates: &["gpui_component", "gpui_base"],
        names: &[
            "menu",
            "PopupMenu",
            "PopupMenuItem",
            "DropdownMenu",
            "ContextMenuExt",
            "popover",
            "Popover",
            "BasePopover",
            "hover_card",
            "HoverCard",
            "BaseHoverCard",
        ],
        allowed: &["menu_parity_test.rs"],
    },
    Row {
        stage: "5a dock skin",
        crates: &["gpui_component"],
        names: &["dock"],
        allowed: &["dock_engine_parity_test.rs"],
    },
    Row {
        stage: "5b dock engine",
        crates: &["gpui_base"],
        names: &["dock", "PANEL_MIN_SIZE"],
        allowed: &["dock_engine_parity_test.rs"],
    },
    Row {
        stage: "5c resize handle",
        crates: &["gpui_base"],
        names: &[
            "resize_handle",
            "ResizeHandle",
            "ResizeHandleContext",
            "ResizeHandleState",
            "ResizeHandleRenderer",
            "HandleEdge",
        ],
        allowed: &["dock_handle_parity_test.rs"],
    },
    Row {
        stage: "4a small pieces",
        crates: &["gpui_component", "gpui_base"],
        names: &[
            "spinner",
            "Spinner",
            "clipboard",
            "Clipboard",
            "status_bar",
            "StatusBar",
            "notification",
            "Notification",
        ],
        allowed: &["small_pieces_parity_test.rs"],
    },
    Row {
        stage: "4b command list",
        crates: &["gpui_component", "gpui_base"],
        names: &[
            "command",
            "Command",
            "CommandState",
            "CommandGroup",
            "CommandItem",
            "CommandEntry",
            "IndexPath",
        ],
        allowed: &["command_list_parity_test.rs"],
    },
    Row {
        stage: "6a single-line text",
        crates: &["gpui_component", "gpui_base"],
        names: &["InputState", "Input"],
        allowed: &[
            "text_input_parity_test.rs",
            "text_input_passed_keys_test.rs",
        ],
    },
    Row {
        stage: "6b text areas",
        crates: &["gpui_component", "gpui_base"],
        names: &["Textarea", "TextareaState"],
        allowed: &[
            // Draw theirs beside ours on purpose.
            "text_area_harness.rs",
            "text_area_parity_test.rs",
            "text_area_passed_keys_test.rs",
            "text_area_look_test.rs",
            "text_area_tokens_harness.rs",
            "text_area_tokens_parity_test.rs",
            "text_area_tokens_look_test.rs",
            "text_area_tokens_passed_keys_test.rs",
        ],
    },
    Row {
        stage: "6c composer",
        crates: &["gpui_component", "gpui_base"],
        names: &[
            "Textarea",
            "TextareaState",
            "InputEvent",
            "InlineToken",
            "InlineTokenContext",
            "InputContent",
            "Enter",
            "Undo",
        ],
        allowed: &[
            // Draw theirs beside ours on purpose.
            "text_area_harness.rs",
            "text_area_parity_test.rs",
            "text_area_passed_keys_test.rs",
            "text_area_look_test.rs",
            "text_area_tokens_harness.rs",
            "text_area_tokens_parity_test.rs",
            "text_area_tokens_look_test.rs",
            "text_area_tokens_passed_keys_test.rs",
        ],
    },
    Row {
        stage: "6d code editor",
        crates: &["gpui_component", "gpui_base"],
        names: &["input", "Editor", "EditorState", "Position", "Rope", "InputEvent"],
        allowed: &[
            // Hands gpui-component's inputs our caret blink.
            "theme_bridge.rs",
            // Draw theirs beside ours on purpose (until 8j).
            "code_editor_harness.rs",
            "code_editor_steps.rs",
            "leftovers_parity_test.rs",
            "text_area_harness.rs",
            "text_area_tokens_harness.rs",
            "text_input_parity_test.rs",
            "text_input_passed_keys_test.rs",
        ],
    },
    Row {
        stage: "7a diff viewer",
        crates: &["gpui_component"],
        names: &["diff", "Diff", "DiffFile", "DiffState"],
        allowed: &[],
    },
    Row {
        stage: "7b markdown skin",
        crates: &["gpui_component", "gpui_base"],
        names: &[
            "text",
            "highlighter",
            "HighlightTheme",
            "HighlightThemeStyle",
            "TextView",
            "TextViewState",
            "TextViewDefaults",
            "TextViewStyle",
            "TextViewMotion",
        ],
        allowed: &["engine.rs", "markdown_code_test.rs", "theme_match_test.rs"],
    },
    Row {
        stage: "7d-2 markdown engine",
        crates: &["gpui_base"],
        names: &[
            "text",
            "TextView",
            "TextViewState",
            "TextViewDefaults",
            "TextViewStyle",
            "TextViewMotion",
            "RangeHighlight",
            "RenderedText",
            "CodeBlock",
            "MarkdownNode",
            "MarkdownParseContext",
            "TableData",
        ],
        // The engine stays only as the tests' reference until stage 8 (8k deletes it).
        allowed: &["engine.rs"],
    },
    Row {
        stage: "8a motion",
        crates: &["gpui_base"],
        names: &["spring", "Spring", "transition", "Transition", "Easing"],
        allowed: &["theme_bridge.rs", "engine.rs", "motion_parity_test.rs"],
    },
    Row {
        stage: "8d button",
        crates: &["gpui_base"],
        names: &["Button"],
        allowed: &["pressable_parity_test.rs"],
    },
    Row {
        stage: "8c leftovers",
        crates: &["gpui_component", "gpui_base"],
        names: &[
            "Colorize",
            "kbd",
            "Kbd",
            "StyledExt",
            "ElementExt",
            "Selectable",
            "CursorBlink",
            "try_parse_color",
        ],
        allowed: &[
            // Hands gpui-component's inputs our caret blink.
            "theme_bridge.rs",
            "leftovers_parity_test.rs",
        ],
    },
    Row {
        stage: "8g selection",
        crates: &["gpui_base", "gpui_component"],
        names: &[
            "TextSelection",
            "TextSelectionHandle",
            "TextSelectionRegistration",
            "TextSelectionRun",
            "TextSelectionContentKey",
            "SelectableText",
            "GlobalState",
            "keep_text_selection",
        ],
        // Since 8g-2 only tests name them: the references parity tests compare ours with, until 8j.
        allowed: &[
            "diff_viewer_reference.rs",
            "diff_viewer_parity_test.rs",
            "markdown_select_parity_test.rs",
            "selection_rig.rs",
            "selection_parity_test.rs",
        ],
    },
    Row {
        stage: "7c markdown model",
        crates: &["gpui_base"],
        names: &["markdown_ast"],
        allowed: &[],
    },
    Row {
        stage: "8f dock tabs",
        crates: &["gpui_base"],
        names: &["Tabs", "Tab", "ScrollableMask", "InteractiveElementExt"],
        allowed: &["dock_tabs_parity_test.rs", "dock_tabs_reference_test.rs"],
    },
    Row {
        stage: "8e scrollbar",
        crates: &["gpui_base", "gpui_component"],
        names: &["Scrollbar", "ScrollbarHandle", "ScrollbarMode", "ScrollBounce", "scroll"],
        allowed: &[
            "scrollbar_parity_test.rs",
            "scroll_bounce_parity_test.rs",
            "scrollbar_renders_test.rs",
            "scrollbar_theme_test.rs",
        ],
    },
    Row {
        stage: "8b test snapshots",
        crates: &["gpui_base", "gpui_component"],
        names: &[
            "test_support",
            "TestSupportExt",
            "ObservedElement",
            "TestTextExt",
            "ObservedTextElement",
        ],
        // The oracle 8b's parity test compares ours with, and the bridge parity tests read theirs through, until 8j.
        allowed: &["test_snapshot_parity_test.rs", "test_support_reference.rs"],
    },
];

fn uses(src: &str, crates: &[&str]) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    let mut open: Option<(usize, String)> = None;
    for (n, line) in src.lines().enumerate() {
        let t = line.trim_start();
        let t_use = t.strip_prefix("pub ").unwrap_or(t);
        if open.is_none()
            && crates
                .iter()
                .any(|c| t_use.starts_with(&format!("use {c}")))
        {
            open = Some((n + 1, String::new()));
        }
        if let Some((_, text)) = open.as_mut() {
            text.push_str(t);
            text.push(' ');
            if t.contains(';') {
                out.extend(open.take());
            }
        }
    }
    out
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
}

fn names_after_crate_path<'a>(line: &'a str, crates: &[&str]) -> Vec<&'a str> {
    let mut out = Vec::new();
    for c in crates {
        let prefix = format!("{c}::");
        for (i, _) in line.match_indices(&prefix) {
            let rest = &line[i + prefix.len()..];
            let end = rest.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == ':'));
            out.extend(rest[..end.unwrap_or(rest.len())].split("::"));
        }
    }
    out
}

fn hits_in(src: &str, rel: &str, row: &Row) -> Vec<String> {
    let mut hits = Vec::new();
    for (n, text) in uses(src, row.crates) {
        for word in row.names {
            if words(&text).any(|w| w == *word) {
                hits.push(format!("{}: {rel}:{n}: imports {word}", row.stage));
            }
        }
    }
    for (n, line) in src.lines().enumerate() {
        for name in names_after_crate_path(line, row.crates) {
            if row.names.contains(&name) {
                hits.push(format!("{}: {rel}:{}: names {name}", row.stage, n + 1));
            }
        }
    }
    hits
}

fn sources(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(dir).expect("read src dir").flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn src_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

/// The crates folder: scanned paths are reported from it (`skyelab-app/src/..`).
fn crates_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// Every source the scan covers: the kit's and the app's.
fn all_sources() -> Vec<std::path::PathBuf> {
    let mut files = Vec::new();
    for src in ["skyelab-ui/src", "skyelab-app/src"] {
        sources(&crates_root().join(src), &mut files);
    }
    files
}

#[test]
fn each_stage_s_names_come_from_our_kit() {
    let root = crates_root();
    let files = all_sources();
    let mut hits = Vec::new();
    for path in &files {
        let file = path.file_name().and_then(|f| f.to_str()).unwrap_or("");
        if ["kit_boundaries_test.rs", "kit_boundary_test.rs"].contains(&file) {
            continue;
        }
        let rel = path
            .strip_prefix(&root)
            .unwrap_or(path)
            .display()
            .to_string();
        let src = fs::read_to_string(path).expect("read source");
        for row in ROWS.iter().filter(|r| !r.allowed.contains(&file)) {
            hits.extend(hits_in(&src, &rel, row));
        }
    }
    assert!(
        hits.is_empty(),
        "{} places still use what the kit took over:\n{}",
        hits.len(),
        hits.join("\n")
    );
}

#[test]
fn one_scanner_holds_every_stage() {
    for old in [
        "theme_boundary_test.rs",
        "layout_icon_boundary_test.rs",
    ] {
        assert!(
            !src_root().join(old).exists()
                && !crates_root().join("skyelab-app/src/ui").join(old).exists(),
            "{old} moved into kit_boundaries_test.rs"
        );
    }
}

#[test]
fn the_theme_bridge_only_writes_gpui_component_s_theme() {
    let src = fs::read_to_string(src_root().join("theme_bridge.rs"))
        .expect("the bridge is skyelab-ui/src/theme_bridge.rs");
    let reads: Vec<_> = src
        .lines()
        .enumerate()
        .filter(|(_, l)| l.contains("Theme::global(") || l.contains(".theme()"))
        .map(|(n, _)| n + 1)
        .collect();
    assert!(
        reads.is_empty(),
        "theme_bridge.rs reads gpui-component's theme at lines {reads:?}"
    );
}

#[test]
fn the_scan_sees_imports_and_paths_but_not_longer_names() {
    let row = &ROWS[2];
    let src = "use gpui_component::{\n    Sizable as _,\n    menu::{DropdownMenu as _, PopupMenuItem},\n};\n\
               use gpui_component::native_menu;\n\
               let m = gpui_component::menu::PopupMenu::build(w, cx, f);\n\
               pub use gpui_base::HoverCard;\n";
    assert_eq!(
        hits_in(src, "f.rs", row),
        [
            "3 menus and popovers: f.rs:1: imports menu",
            "3 menus and popovers: f.rs:1: imports PopupMenuItem",
            "3 menus and popovers: f.rs:1: imports DropdownMenu",
            "3 menus and popovers: f.rs:7: imports HoverCard",
            "3 menus and popovers: f.rs:6: names menu",
            "3 menus and popovers: f.rs:6: names PopupMenu",
            "3 menus and popovers: f.rs:7: names HoverCard",
        ]
    );
    let longer = ["use gpui_component::", "ThemeColorX;"].concat();
    assert!(hits_in(&longer, "f.rs", &ROWS[0]).is_empty());

    let input = ROWS.iter().find(|r| r.stage.starts_with("6a")).expect("6a");
    let src = "let f = gpui_component::input::Input::new(&state);\n\
               use gpui_component::input::{InputEvent, TextareaState};\n\
               let e: gpui_component::input::InputEvent = e;\n";
    assert_eq!(
        hits_in(src, "f.rs", input),
        ["6a single-line text: f.rs:1: names Input"]
    );
}

#[test]
fn no_file_renames_a_replaced_crate() {
    let files = all_sources();
    let renames: Vec<_> = files
        .iter()
        .filter(|p| p.file_name().is_some_and(|f| f != "kit_boundaries_test.rs"))
        .flat_map(|path| {
            let src = fs::read_to_string(path).expect("read source");
            src.lines()
                .filter(|l| renames_a_replaced_crate(l))
                .map(|l| format!("{}: {}", path.display(), l.trim()))
                .collect::<Vec<_>>()
        })
        .collect();
    assert!(
        renames.is_empty(),
        "a renamed crate hides its names from every row:\n{}",
        renames.join("\n")
    );
}

fn renames_a_replaced_crate(line: &str) -> bool {
    let t = line.trim_start();
    let imports = t.contains("use ") || t.starts_with("extern crate");
    imports
        && ["gpui_base", "gpui_component", "gpui_kit_assets"]
            .iter()
            .any(|c| t.contains(&format!("{c} as ")) || (t.contains(c) && t.contains("self as ")))
}

#[test]
fn the_rename_check_sees_every_spelling() {
    let base = ["gpui", "_base"].concat();
    for line in [
        format!("use {base} as gb;"),
        format!("pub(crate) use {base} as gb;"),
        format!("use {base}::{{self as gb, Spring}};"),
        format!("extern crate {base} as gb;"),
    ] {
        assert!(renames_a_replaced_crate(&line), "{line}");
    }
    assert!(!renames_a_replaced_crate(&format!("use {base}::Spring;")));
    assert!(!renames_a_replaced_crate(&format!("use {base}::Spring as _;")));
}

/// Each crate's clippy.toml bans the same gpui-component names: clippy reads only the nearest file, so a ban added to
/// one copy alone leaves the other crate open.
#[test]
fn the_app_and_the_kit_ban_the_same_names() {
    let bans = |krate: &str| -> Vec<String> {
        let text = fs::read_to_string(crates_root().join(krate).join("clippy.toml"))
            .expect("read clippy.toml");
        let mut paths: Vec<String> = text
            .lines()
            .filter_map(|l| l.split("path = \"").nth(1))
            .filter_map(|rest| rest.split('"').next())
            .map(str::to_owned)
            .collect();
        paths.sort();
        paths
    };
    let kit = bans("skyelab-ui");
    assert!(kit.len() > 10, "the kit's bans are read: {kit:?}");
    assert_eq!(kit, bans("skyelab-app"));
}
