//! TodoWrite's items, the todo list a turn shows.

use serde_json::Value;

/// One TodoWrite item (Codex's plan steps map onto it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Todo {
    pub content: String,
    pub status: TodoStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TodoStatus {
    Pending,
    InProgress,
    Completed,
}

/// The tool name a todo list arrives under.
pub const TODO_TOOL: &str = "TodoWrite";

/// A TodoWrite input's items (`{"todos":[{"content","status"}]}`); items without text are skipped.
pub fn todos(input: &Value) -> Vec<Todo> {
    input["todos"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let content = t["content"].as_str()?.trim();
            (!content.is_empty()).then(|| Todo {
                content: content.to_owned(),
                status: match t["status"].as_str() {
                    Some("completed") => TodoStatus::Completed,
                    Some("in_progress" | "inProgress") => TodoStatus::InProgress,
                    _ => TodoStatus::Pending,
                },
            })
        })
        .collect()
}
