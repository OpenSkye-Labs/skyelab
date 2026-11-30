//! What a permission card shows under its one-line summary: the input as JSON, a plain command's description, or a
//! file edit's diff (T3 shows the change, not its JSON).

use super::changes_model::LineKind;
use super::thread_items::clip;
use super::thread_model::ApprovalItem;
use serde_json::Value;
use skyelab_agent::timeline::cards::{edit_start, line_diff, renumber};

/// How many diff lines a file-change approval shows; View all opens the rest.
pub(super) const PREVIEW_LINES: usize = 20;

/// What a permission card shows under its one-line summary.
#[derive(Debug, PartialEq)]
pub(super) enum Detail {
    /// The input as JSON: anything beyond a plain command or file edit, so nothing it asks for is hidden.
    Json,
    /// A plain command's description (the command itself is the summary).
    Note(String),
    /// A Write, Edit or MultiEdit as a diff (the file path is the summary).
    Diff(Preview),
    Nothing,
}

/// A file change's first lines as a diff.
#[derive(Debug, PartialEq)]
pub(super) struct Preview {
    pub(super) lines: Vec<(Option<u32>, Option<u32>, LineKind, String)>,
    pub(super) added: usize,
    pub(super) removed: usize,
    /// Lines after `lines`.
    pub(super) more: usize,
    /// Where each MultiEdit edit after the first starts in `lines` (the card draws a divider there).
    pub(super) breaks: Vec<usize>,
    /// An Edit that replaces every match, not just one.
    pub(super) replace_all: bool,
}

/// Characters that, drawn raw, could hide part of the input: control characters (the JSON escapes them) and
/// invisible format characters (zero-width, direction and tag marks, variation selectors, line separators). `text` allows newlines, tabs and CRLF, as file contents have them.
fn hides(s: &str, text: bool) -> bool {
    let b = s.as_bytes();
    s.char_indices().any(|(i, c)| match c {
        '\n' | '\t' if text => false,
        '\r' if text => b.get(i + 1) != Some(&b'\n'),
        '\u{00AD}'
        | '\u{061C}'
        | '\u{180E}'
        | '\u{200B}'..='\u{200F}'
        | '\u{2028}'..='\u{202E}'
        | '\u{2060}'..='\u{206F}'
        | '\u{FE00}'..='\u{FE0F}'
        | '\u{FEFF}'
        | '\u{FFF9}'..='\u{FFFB}'
        | '\u{E0000}'..='\u{E01EF}' => true,
        c => c.is_control(),
    })
}

/// `limit`: the most diff lines to give (the card's collapsed or expanded size).
pub(super) fn detail(a: &ApprovalItem, limit: usize) -> Detail {
    let Some(fields) = a.raw.as_object() else {
        return Detail::Json;
    };
    if matches!(a.tool.as_str(), "Write" | "Edit" | "MultiEdit") {
        return diff(a, fields, limit).map_or(Detail::Json, Detail::Diff);
    }
    // Fields that say how the command runs, not what it does, read as words; anything else keeps the JSON in view.
    let timeout = fields.get("timeout").map(Value::as_u64);
    let background = fields.get("run_in_background").map(Value::as_bool);
    let plain = fields.keys().all(|k| {
        matches!(
            k.as_str(),
            "command" | "description" | "timeout" | "run_in_background"
        )
        // The summary is the command clipped to one line (`skyelab_agent::summary`), so the card draws the whole
        // command ([`super::ask_approval::command_title`]); newlines and tabs show as lines and space there.
    }) && fields
        .get("command")
        .and_then(Value::as_str)
        .is_some_and(|c| a.summary == skyelab_agent::summary(&a.raw) && !hides(c, true))
        && timeout.is_none_or(|t| t.is_some())
        && background.is_none_or(|b| b.is_some());
    if !plain {
        return Detail::Json;
    }
    let description = fields
        .get("description")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|d| !d.is_empty())
        .map(clip);
    let how = [
        timeout.flatten().map(|ms| match ms {
            1.. if ms % 60_000 == 0 => format!("timeout {} min", ms / 60_000),
            _ => format!("timeout {} s", ms.div_ceil(1000)),
        }),
        (background == Some(Some(true))).then(|| "runs in the background".to_owned()),
    ];
    let note: Vec<String> = description
        .into_iter()
        .chain(how.into_iter().flatten())
        .collect();
    if note.is_empty() {
        Detail::Nothing
    } else {
        Detail::Note(note.join(" · "))
    }
}

/// A file change as a diff, or `None` when the JSON must show: a field the diff doesn't draw, a summary that isn't
/// the whole path, or text that could hide something.
fn diff(
    a: &ApprovalItem,
    fields: &serde_json::Map<String, Value>,
    limit: usize,
) -> Option<Preview> {
    let path = fields.get("file_path")?.as_str()?;
    if path != a.summary || hides(path, false) {
        return None;
    }
    let text = |o: &serde_json::Map<String, Value>, k: &str| {
        o.get(k)
            .and_then(Value::as_str)
            .is_some_and(|s| !hides(s, true))
    };
    let flag = |o: &serde_json::Map<String, Value>| {
        o.get("replace_all").map_or(Some(false), Value::as_bool)
    };
    // One Edit's fields; MultiEdit has a list of them.
    let edit = |o: &serde_json::Map<String, Value>, extra: &str| {
        o.keys().all(|k| {
            matches!(k.as_str(), "old_string" | "new_string" | "replace_all") || k == extra
        }) && text(o, "old_string")
            && text(o, "new_string")
            // A change only to line endings or a last newline would draw as no change at all.
            && {
                let s = |k| o.get(k).and_then(Value::as_str).unwrap_or_default();
                s("old_string") == s("new_string")
                    || !s("old_string").lines().eq(s("new_string").lines())
            }
    };
    let replace_all = match a.tool.as_str() {
        "Write" => (fields.keys().all(|k| k == "file_path" || k == "content")
            && text(fields, "content"))
        .then_some(false)?,
        "Edit" => edit(fields, "file_path").then(|| flag(fields))??,
        _ => {
            let edits = fields.get("edits")?.as_array()?;
            let mut any = false;
            for e in edits {
                let e = e.as_object()?;
                if !edit(e, "") {
                    return None;
                }
                any |= flag(e)?;
            }
            (fields.len() == 2).then_some(any)?
        }
    };
    let mut breaks = Vec::new();
    let mut lines = if a.tool == "MultiEdit" {
        let s = |e: &Value, k: &str| e[k].as_str().unwrap_or_default().to_owned();
        let mut out = Vec::new();
        for e in fields["edits"].as_array().into_iter().flatten() {
            if !out.is_empty() && breaks.last() != Some(&out.len()) {
                breaks.push(out.len());
            }
            out.extend(line_diff(&s(e, "old_string"), &s(e, "new_string")));
        }
        out
    } else {
        skyelab_agent::timeline::cards::input_lines(&a.tool, &a.raw, limit)
    };
    let (added, removed, total) = if a.tool == "Write" {
        let n = fields["content"].as_str().map_or(0, |c| c.lines().count());
        (n, 0, n)
    } else {
        let count = |k| lines.iter().filter(|l| l.2 == k).count();
        (
            count(LineKind::Added),
            count(LineKind::Removed),
            lines.len(),
        )
    };
    lines.truncate(limit);
    breaks.retain(|&b| b < lines.len());
    Some(Preview {
        more: total - lines.len(),
        breaks,
        lines,
        added,
        removed,
        replace_all,
    })
}

/// [`detail`]'s diff numbered by the file's own lines: an Edit's snippet found once in `file` (the file as it is
/// before the edit runs) counts from where it sits; a Write's lines are the new file's; anything else (a MultiEdit,
/// a replace-all, a snippet not found once, no file) shows no numbers.
pub(super) fn located(a: &ApprovalItem, limit: usize, file: Option<&str>) -> Option<Preview> {
    let Detail::Diff(mut p) = detail(a, limit) else {
        return None;
    };
    if a.tool != "Write" {
        let start = file
            .filter(|_| a.tool == "Edit" && !p.replace_all)
            .zip(a.raw["old_string"].as_str())
            .and_then(|(file, old)| edit_start(file, old));
        renumber(&mut p.lines, start);
    }
    Some(p)
}

/// The text of the file an approval changes, for its line numbers: what the Preview tab would show for it (a text
/// file of at most 2 MB inside the thread's folder `root`).
pub(super) fn file_text(path: &str, root: Option<&std::path::Path>) -> Option<String> {
    match skyelab_core::files::read_preview(root?, std::path::Path::new(path)) {
        Ok(skyelab_core::files::Preview::Text(text)) => Some(text),
        _ => None,
    }
}

/// The whole change for View all. `None` unless the card shows it as a diff, so the same checks cover every line.
pub(super) fn whole(a: &ApprovalItem, file: Option<&str>) -> Option<Preview> {
    located(a, usize::MAX, file)
}

#[cfg(test)]
#[path = "ask_detail_test.rs"]
mod tests;

/// A key for what ask `a` shows: its id and a hash of its input. An id can come round again (a provider counting its
/// requests), so state kept by id alone (a cached diff, a measure, an open plan) would carry over to a newer ask.
pub(super) fn ask_key(a: &ApprovalItem) -> String {
    use std::hash::{Hash as _, Hasher as _};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    a.input.hash(&mut h);
    format!("{}:{:x}", a.id, h.finish())
}
