//! What the CLI prints. Thread text, titles, project names and SkyeLab's errors come from agents and repos, so all of
//! it goes through [`clean`] first: nothing printed can drive the terminal (OSC 52 clipboard writes, OSC 8 links,
//! cursor moves, C1 controls, bidi overrides).

use serde_json::Value;

/// `text` safe for a terminal: controls other than newline and tab, and the bidi overrides and isolates, become
/// `U+FFFD` (human) or `\uXXXX` escapes (`json`: `text` is serde_json output, so they only occur inside strings, and
/// the escape keeps it valid JSON with the same value).
pub fn clean(text: &str, json: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        let unsafe_char = (c.is_control() && c != '\n' && c != '\t')
            || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
        if !unsafe_char {
            out.push(c);
        } else if json {
            out.push_str(&format!("\\u{:04x}", c as u32));
        } else {
            out.push('\u{fffd}');
        }
    }
    out
}

fn str_of<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or_default()
}

fn num_of(v: &Value, key: &str) -> String {
    v[key].as_i64().map(|n| n.to_string()).unwrap_or_default()
}

/// Rows with each column but the last padded to its widest cell.
fn table(rows: &[Vec<String>]) -> String {
    let cols = rows.first().map_or(0, Vec::len);
    let widths: Vec<usize> = (0..cols)
        .map(|c| rows.iter().map(|r| r[c].chars().count()).max().unwrap_or(0))
        .collect();
    let mut out = String::new();
    for row in rows {
        for (c, cell) in row.iter().enumerate() {
            if c + 1 == cols {
                out.push_str(cell);
            } else {
                out.push_str(&format!("{cell:<w$}  ", w = widths[c]));
            }
        }
        out.push('\n');
    }
    out
}

/// `list_projects`: `ID  NAME  PATH`.
pub(super) fn projects(v: &Value) -> String {
    let rows: Vec<Vec<String>> = v
        .as_array()
        .map(|all| {
            all.iter()
                .map(|p| {
                    vec![
                        num_of(p, "id"),
                        str_of(p, "name").to_owned(),
                        str_of(p, "path").to_owned(),
                    ]
                })
                .collect()
        })
        .unwrap_or_default();
    if rows.is_empty() {
        return "No projects are bound to this connection's account.\n".into();
    }
    table(&rows)
}

/// `list_threads`: `ID  STATUS  TITLE`.
pub(super) fn threads(v: &Value) -> String {
    let rows: Vec<Vec<String>> = v["threads"]
        .as_array()
        .map(|all| {
            all.iter()
                .map(|t| {
                    vec![
                        num_of(t, "thread_id"),
                        str_of(t, "status").to_owned(),
                        str_of(t, "title").to_owned(),
                    ]
                })
                .collect()
        })
        .unwrap_or_default();
    if rows.is_empty() {
        return "No threads started from this connection.\n".into();
    }
    table(&rows)
}

/// `thread_status` and `read_thread`: a header line, then the text.
pub(super) fn show(status: &Value, read: &Value) -> String {
    let mut out = format!(
        "#{}  {}  {}\n",
        num_of(status, "thread_id"),
        str_of(status, "status"),
        str_of(status, "title")
    );
    let text = str_of(read, "text");
    if !text.is_empty() {
        out.push('\n');
        out.push_str(text);
        out.push('\n');
    }
    if read["result"]["is_error"] == true {
        out.push_str(&format!(
            "\nThe turn ended in an error: {}\n",
            str_of(&read["result"], "result")
        ));
    }
    out
}

/// A finished or timed-out `wait_thread`.
pub(super) fn wait(v: &Value) -> String {
    let id = num_of(v, "thread_id");
    if v["done"] != true {
        return format!("Thread {id} is still {}.\n", str_of(v, "status"));
    }
    let turn = &v["turn"];
    let summary = str_of(turn, "summary");
    match (turn["is_error"] == true, summary.is_empty()) {
        (true, _) => format!("Thread {id} finished its turn with an error: {summary}\n"),
        (false, true) => format!("Thread {id} finished its turn ({}).\n", str_of(v, "status")),
        (false, false) => format!("Thread {id} finished its turn:\n{summary}\n"),
    }
}
