//! Issue #38: a tool row names a file inside the thread's folder relative to it (`src/server.ts`), one outside it
//! with `~` for home, as shell rows and edit cards already do; the row's tooltip keeps the full path.

use super::thread_items::{tool_path, tool_summary};
use super::thread_model::ToolItem;
use serde_json::{Value, json};
use std::path::Path;

fn tool(name: &str, input: Value) -> ToolItem {
    ToolItem {
        id: "t".into(),
        name: name.into(),
        input: serde_json::to_string_pretty(&input).expect("json"),
        raw: input,
        result: None,
        is_error: false,
    }
}

#[test]
fn a_read_inside_the_folder_is_relative_and_outside_it_short() {
    let (root, home) = (Some(Path::new("/work/repo")), Some(Path::new("/Users/dev")));
    let read = tool("Read", json!({"file_path": "/work/repo/src/server.ts"}));
    assert_eq!(tool_summary(&read, root, home), "src/server.ts");
    assert_eq!(tool_path(&read).as_deref(), Some("/work/repo/src/server.ts"));
    let outside = tool("Read", json!({"file_path": "/Users/dev/notes/a.md", "limit": 20}));
    assert_eq!(tool_summary(&outside, root, home), "~/notes/a.md");
    let notebook = tool("NotebookEdit", json!({"notebook_path": "/work/repo/a.ipynb"}));
    assert_eq!(tool_summary(&notebook, root, home), "a.ipynb");
    // A path deep in the folder keeps its end: the part that differs between rows.
    let deep = format!("/work/repo/{}/server.test.ts", "nested/dir".repeat(12));
    let s = tool_summary(&tool("Read", json!({"file_path": deep})), root, home);
    assert!(s.ends_with("server.test.ts"), "{s}");
    // Not a path: as before.
    assert_eq!(
        tool_summary(&tool("Bash", json!({"command": "ls"})), root, home),
        "ls"
    );
    assert_eq!(tool_path(&tool("Bash", json!({"command": "ls"}))), None);
}
