//! Issue #38: a tool row names a file inside the thread's folder relative to it (`src/server.ts`), one outside it
//! with `~` for home, as shell rows and edit cards already do; the row's tooltip keeps the full path. Paths are this
//! platform's: the folder canonicalized (`\\?\C:\…` on Windows), the file as an agent reports it.

use super::thread_items::{tool_path, tool_summary};
use super::thread_model::ToolItem;
use serde_json::{Value, json};
use skyelab_core::files::without_verbatim;
use std::path::{Path, PathBuf};

fn tool(name: &str, input: Value) -> ToolItem {
    ToolItem {
        id: "t".into(),
        name: name.into(),
        input: serde_json::to_string_pretty(&input).expect("json"),
        raw: input,
        result: None,
        is_error: false,
        edit_start: None,
    }
}

fn real(dir: &tempfile::TempDir) -> PathBuf {
    dir.path().canonicalize().expect("canonical temp dir")
}

/// `path` as an agent writes it: no `\\?\` prefix.
fn agent(path: &Path) -> String {
    without_verbatim(path).display().to_string()
}

#[test]
fn a_read_inside_the_folder_is_relative_and_outside_it_short() {
    let (repo, user) = (tempfile::tempdir().expect("tmp"), tempfile::tempdir().expect("tmp"));
    // Home as `dirs::home_dir` gives it (no `\\?\` prefix); the folder as the thread keeps it, canonical.
    let (root, home) = (real(&repo), without_verbatim(&real(&user)));
    let at = |t: &ToolItem| tool_summary(t, Some(&root), Some(&home));
    let server = agent(&root.join("src").join("server.ts"));
    let read = tool("Read", json!({ "file_path": server }));
    assert_eq!(at(&read), "src/server.ts");
    assert_eq!(tool_path(&read).as_deref(), Some(server.as_str()));
    let notes = agent(&home.join("notes").join("a.md"));
    let outside = tool("Read", json!({ "file_path": notes, "limit": 20 }));
    assert_eq!(
        at(&outside),
        format!("~/{}", Path::new("notes").join("a.md").display())
    );
    let notebook = tool(
        "NotebookEdit",
        json!({ "notebook_path": agent(&root.join("a.ipynb")) }),
    );
    assert_eq!(at(&notebook), "a.ipynb");
    // A path deep in the folder keeps its end: the part that differs between rows.
    let deep = agent(&root.join("nested/dir".repeat(12)).join("server.test.ts"));
    let s = at(&tool("Read", json!({ "file_path": deep })));
    assert!(s.ends_with("server.test.ts"), "{s}");
    // Not a path: as before.
    assert_eq!(at(&tool("Bash", json!({"command": "ls"}))), "ls");
    assert_eq!(tool_path(&tool("Bash", json!({"command": "ls"}))), None);
}
