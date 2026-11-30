//! Free text (a model name, a tool name, a mode, a git error) folded into the fixed values events may carry.

/// A model name as its family; anything not on the list is `other`.
pub fn model_family(model: &str) -> &'static str {
    let m = model.to_ascii_lowercase();
    let has = |s| m.contains(s);
    if has("/") || has("\\") {
        "other"
    } else if has("opus") {
        "opus"
    } else if has("sonnet") {
        "sonnet"
    } else if has("haiku") {
        "haiku"
    } else if has("fable") {
        "fable"
    } else if has("gpt") || has("codex") {
        "gpt"
    } else if has("gemini") {
        "gemini"
    } else {
        "other"
    }
}

/// A tool name (Claude's, Codex's) as its kind.
pub fn tool_kind(tool: &str) -> &'static str {
    match tool {
        _ if tool.starts_with("mcp__") => "mcp",
        "Bash" | "BashOutput" | "commandExecution" | "shell" | "exec_command" => "bash",
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" | "fileChange" | "apply_patch" => "edit",
        "Read" | "Glob" | "Grep" | "LS" => "read",
        "WebFetch" | "WebSearch" => "web",
        "AskUserQuestion" => "question",
        "ExitPlanMode" => "plan",
        _ => "other",
    }
}

/// A permission mode (`skyelab_agent::Mode::as_str`) as a fixed value.
pub fn mode(mode: &str) -> &'static str {
    match mode {
        "default" => "default",
        "plan" => "plan",
        "acceptEdits" | "accept-edits" | "accept_edits" => "accept_edits",
        "bypassPermissions" | "bypass" => "bypass",
        _ => "other",
    }
}

/// A git or gh error message as a failure kind.
pub fn git_failure(error: &str) -> &'static str {
    let e = error.to_ascii_lowercase();
    let any = |words: &[&str]| words.iter().any(|w| e.contains(w));
    let status = |code: &str| {
        e.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| w == code)
    };
    if status("401")
        || status("403")
        || any(&[
            "permission denied",
            "authentication",
            "could not read username",
            "not logged",
        ])
    {
        "auth"
    } else if any(&["rejected", "non-fast-forward", "fetch first"]) {
        "rejected"
    } else if any(&[
        "hook declined",
        "pre-commit",
        "commit-msg",
        "pre-push",
        "hook exited",
        "hook failed",
    ]) {
        "hook"
    } else if any(&[
        "could not resolve host",
        "timed out",
        "connection",
        "network",
    ]) {
        "network"
    } else {
        "other"
    }
}
