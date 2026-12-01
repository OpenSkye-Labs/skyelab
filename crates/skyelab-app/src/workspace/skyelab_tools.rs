//! SkyeLab's own delegation tools as the timeline says them: T3 words its own tools as actions ("Started a T3
//! thread"), not as `mcp__…` names, and links the child a call acted on.

use super::thread_model::ToolItem;
use crate::ui;
use gpui::{SharedString, div, prelude::*};

/// Each tool's words: the verb, its -ing and past forms, and what it acts on.
const TOOLS: [(&str, [&str; 4]); 7] = [
    ("list_projects", ["List", "Listing", "Listed", "projects"]),
    ("list_machines", ["List", "Listing", "Listed", "machines"]),
    ("start_thread", ["Start", "Starting", "Started", "a thread"]),
    (
        "thread_status",
        ["Check", "Checking", "Checked", "a thread"],
    ),
    ("read_thread", ["Read", "Reading", "Read", "a thread"]),
    ("send_message", ["Send", "Sending", "Sent", "to a thread"]),
    ("wait_thread", ["Wait", "Waiting", "Waited", "for a thread"]),
];

/// What a delegation tool's row shows instead of its name and JSON.
#[derive(Debug, PartialEq)]
pub(super) struct Row {
    /// The action, by the call's state: "Starting a thread", "Started a thread", "Failed to start a thread".
    pub label: String,
    /// The child it acted on, when that is one of this thread's own children: its id and title.
    pub child: Option<(i64, SharedString)>,
    /// The prompt or message it sent, as text.
    pub input: Option<String>,
}

/// `Some` for SkyeLab's delegation tools only. `live`: the call can still answer (its agent runs); `title_of` names
/// this thread's children and nothing else, so an id the agent reported links only a thread this one started.
pub(super) fn row(
    tool: &ToolItem,
    live: bool,
    title_of: impl Fn(i64) -> Option<SharedString>,
) -> Option<Row> {
    let name = tool.name.strip_prefix("mcp__skyelab__")?;
    let [base, ing, past, object] = TOOLS.iter().find(|(n, _)| *n == name)?.1;
    let label = match (&tool.result, tool.is_error) {
        (_, true) => format!("Failed to {} {object}", base.to_lowercase()),
        (Some(_), false) => format!("{past} {object}"),
        (None, false) if live => format!("{ing} {object}"),
        (None, false) => format!("Stopped {} {object}", ing.to_lowercase()),
    };
    // Another machine's thread ids are that machine's, never one of ours.
    let local = tool.raw.get("machine").is_none();
    let id = match name {
        "start_thread" if !tool.is_error => tool.result.as_deref().and_then(started_id),
        "start_thread" => None,
        _ => tool.raw["thread_id"].as_i64(),
    };
    let child = id
        .filter(|_| local)
        .and_then(|id| Some((id, title_of(id)?)));
    let input = match name {
        "start_thread" => tool.raw["prompt"].as_str(),
        "send_message" => tool.raw["text"].as_str(),
        _ => None,
    }
    .map(str::to_owned);
    Some(Row {
        label,
        child,
        input,
    })
}

/// A tool as a person reads it: ours by its action ("Start a thread"), another MCP server's as `tool (server)`, a
/// built-in by its own name.
pub(super) fn friendly_name(name: &str) -> String {
    let Some(rest) = name.strip_prefix("mcp__") else {
        return name.to_owned();
    };
    let Some((server, tool)) = rest.split_once("__") else {
        return name.to_owned();
    };
    match TOOLS
        .iter()
        .find(|(n, _)| *n == tool)
        .filter(|_| server == "skyelab")
    {
        Some((_, [base, _, _, object])) => format!("{base} {object}"),
        None => format!("{tool} ({server})"),
    }
}

/// Claude's ToolSearch (it loads deferred tool schemas): the label by state, and what it loaded by friendly name, or
/// the words a keyword search used (#145). `None` for any other tool.
pub(super) fn tool_search(tool: &ToolItem, live: bool) -> Option<(String, String)> {
    if tool.name != "ToolSearch" {
        return None;
    }
    let label = match (&tool.result, tool.is_error) {
        (_, true) => "Failed to load tools",
        (Some(_), false) => "Loaded tools",
        (None, false) if live => "Loading tools",
        (None, false) => "Stopped loading tools",
    };
    let query = tool.raw["query"].as_str().unwrap_or_default().trim();
    let summary = match query.strip_prefix("select:") {
        Some(names) => names
            .split(',')
            .map(str::trim)
            .filter(|n| !n.is_empty())
            .map(friendly_name)
            .collect::<Vec<_>>()
            .join(", "),
        None => query.to_owned(),
    };
    // The agent's text: hidden characters shown, cut as every tool summary is.
    let summary: String = skyelab_core::hidden_text::reveal(&summary)
        .chars()
        .take(80)
        .collect();
    Some((label.to_owned(), summary))
}

/// A delegation call's state while the child it names waits on the user ("waiting for approval", matching the strip's
/// "Subagent needs approval"); `state` itself when the child asks nothing, or when the call already answered (`open`
/// false) or has no state: a failed call reads "error", never the child's wait.
pub(super) fn child_state(ask: Option<super::panels::Ask>, state: &str, open: bool) -> String {
    use super::panels::Ask;
    match ask {
        _ if !open || state.is_empty() => state.to_owned(),
        Some(Ask::Approval) => "waiting for approval".into(),
        Some(_) => "waiting for input".into(),
        None => state.to_owned(),
    }
}

/// The `thread_id` a `start_thread` answered with: Claude's result is its text, Codex's the MCP result object
/// (`content[0].text` holds that text).
fn started_id(result: &str) -> Option<i64> {
    let v: serde_json::Value = serde_json::from_str(result).ok()?;
    match v["thread_id"].as_i64() {
        Some(id) => Some(id),
        None => started_id(v["content"][0]["text"].as_str()?),
    }
}

/// The child a delegation row acted on, as a link that opens it.
pub(super) fn child_link(child: i64, title: SharedString, theme: &ui::Theme) -> impl IntoElement {
    div()
        .id(SharedString::from(format!("tool-child-link-{child}")))
        .debug_selector(move || format!("tool-child-link-{child}"))
        .role(gpui::accesskit::Role::Link)
        .aria_label(format!("Open thread {title}"))
        .min_w_0()
        .truncate()
        .text_size(ui::META)
        .text_color(theme.foreground)
        .underline()
        .cursor_pointer()
        .child(title)
        .on_click(move |_, window, cx| {
            // The row's own click folds it; this one only opens the child.
            cx.stop_propagation();
            crate::workspace::dispatch(Box::new(super::OpenThread { id: child }), window, cx)
        })
}
