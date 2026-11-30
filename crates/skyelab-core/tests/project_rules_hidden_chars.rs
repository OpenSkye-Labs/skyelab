//! #129: a command or tool input holding a hidden bidi or zero-width character never matches a saved allow rule,
//! so the user always sees it on a card; and no rule can be saved with one in its pattern.

use serde_json::json;
use skyelab_core::project_rules::{Kind, Rule, matches, validate};

fn rule(tool: &str, kind: Kind, pattern: &str) -> Rule {
    Rule {
        tool: tool.into(),
        kind,
        pattern: pattern.into(),
    }
}

const HIDDEN: [char; 6] = [
    '\u{202E}',
    '\u{2066}',
    '\u{200F}',
    '\u{200B}',
    '\u{FEFF}',
    '\u{E0041}',
];

#[test]
fn a_prefix_rule_never_allows_a_command_with_a_hidden_character() {
    let root = tempfile::tempdir().expect("root");
    let echo = rule("Bash", Kind::Prefix, "echo");
    assert!(
        matches(&echo, "Bash", &json!({"command": "echo abc"}), root.path()),
        "control: the plain command matches"
    );
    for c in HIDDEN {
        let input = json!({ "command": format!("echo \"abc{c}def-gnp.exe\"") });
        assert!(
            !matches(&echo, "Bash", &input, root.path()),
            "HIDDEN_CHAR_AUTO_ALLOWED: {c:?}"
        );
    }
}

#[test]
fn a_hidden_character_in_any_field_refuses_the_match() {
    let root = tempfile::tempdir().expect("root");
    let echo = rule("Bash", Kind::Prefix, "echo");
    let input = json!({"command": "echo abc", "description": "List files\u{202E}"});
    assert!(
        !matches(&echo, "Bash", &input, root.path()),
        "a disguised description still asks"
    );
    std::fs::create_dir(root.path().join("docs")).expect("docs");
    let docs = rule("Write", Kind::Path, "docs/**");
    let file = root.path().join("docs/a.md");
    let input = json!({"file_path": file.to_string_lossy(), "content": "safe\u{2066}x"});
    assert!(
        !matches(&docs, "Write", &input, root.path()),
        "file content with a hidden character asks"
    );
    let mcp = rule("mcp__srv__run", Kind::Tool, "");
    assert!(matches(
        &mcp,
        "mcp__srv__run",
        &json!({"q": "ok"}),
        root.path()
    ));
    assert!(
        !matches(
            &mcp,
            "mcp__srv__run",
            &json!({"nested": [{"q": "a\u{200B}b"}]}),
            root.path()
        ),
        "a nested hidden character asks"
    );
}

#[test]
fn a_rule_pattern_with_a_hidden_character_is_refused() {
    for c in HIDDEN {
        assert!(
            validate(&rule("Bash", Kind::Exact, &format!("echo a{c}b"))).is_err(),
            "exact {c:?}"
        );
        assert!(
            validate(&rule("Bash", Kind::Prefix, &format!("npm{c} test"))).is_err(),
            "prefix {c:?}"
        );
    }
}
