//! The text the timeline's cards show, shared by the desktop and the phone: AskUserQuestion's questions, the turn
//! divider and usage-limit lines, an edit's line diff and a shell command's exit and plain output.

use crate::Usage;

/// How many lines of a written file the edit card draws: a huge file is never split up every frame.
pub const DIFF_LINES: usize = 400;

/// A diff line's kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Context,
    Added,
    Removed,
}

/// One question of an AskUserQuestion input.
pub struct Question {
    pub header: String,
    pub question: String,
    pub options: Vec<(String, String)>,
    pub multi: bool,
    /// The labels the user picked, once answered (see [`answers_into_input`]).
    pub picked: Vec<String>,
}

/// The input key the user's picks are kept under, beside the agent's own `questions`.
const PICKED: &str = "skyelab_picked";

/// Keeps an answered AskUserQuestion's picks (per question, in order) in its input, for the row that shows them.
pub fn answers_into_input(input: &mut serde_json::Value, picks: &[Vec<String>]) {
    if let Some(obj) = input.as_object_mut() {
        obj.insert(PICKED.into(), serde_json::json!(picks));
    }
}

/// The agent's input without a pick it wrote itself: only the user's answer ([`answers_into_input`]) is shown as one.
pub fn without_picks(input: &serde_json::Value) -> serde_json::Value {
    let mut input = input.clone();
    if let Some(obj) = input.as_object_mut() {
        obj.remove(PICKED);
    }
    input
}

pub fn questions(input: &serde_json::Value) -> Vec<Question> {
    input["questions"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, q)| Question {
            header: q["header"].as_str().unwrap_or_default().to_owned(),
            question: q["question"].as_str().unwrap_or_default().to_owned(),
            options: q["options"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|o| {
                    let label = o["label"].as_str()?.to_owned();
                    Some((
                        label,
                        o["description"].as_str().unwrap_or_default().to_owned(),
                    ))
                })
                .collect(),
            multi: q["multiSelect"] == true,
            picked: input[PICKED][i]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|p| Some(p.as_str()?.to_owned()))
                .collect(),
        })
        .collect()
}

/// The verb a finished turn's divider starts with. The agent crate marks a turn the user stopped with the error text
/// `interrupted` (both agents end it as an error), so it reads as stopped, not failed.
pub fn done_verb(is_error: bool, error: Option<&str>) -> &'static str {
    match (is_error, is_stop(is_error, error)) {
        (false, _) => "Worked for",
        (true, true) => "Stopped after",
        (true, false) => "Failed after",
    }
}

/// Whether a turn ended because the user stopped it (see [`done_verb`]).
pub fn is_stop(is_error: bool, error: Option<&str>) -> bool {
    is_error && error.map(str::trim) == Some("interrupted")
}

/// Whether prompt row `ix` never reached Claude's session: its turn was stopped before the agent answered anything
/// (Claude Code drops such a prompt). A steer sent meanwhile is not an answer.
pub fn undelivered(items: &[super::Item], ix: usize) -> bool {
    use super::Item;
    if !matches!(items.get(ix), Some(Item::Prompt(_))) {
        return false;
    }
    for item in items.iter().skip(ix + 1) {
        match item {
            Item::Done {
                is_error, error, ..
            } => return is_stop(*is_error, error.as_deref()),
            Item::Steer(_) | Item::Notice { .. } | Item::Output { .. } | Item::Limit { .. } => {}
            _ => return false,
        }
    }
    false
}

/// Whether divider row `done` ends a turn that finished without answering anything: no text, no tool work, no
/// question. T3 shows "(empty response)" there. A failed turn says so on its divider instead.
pub fn empty_reply(items: &[super::Item], done: usize) -> bool {
    use super::Item;
    if !matches!(
        items.get(done),
        Some(Item::Done {
            is_error: false,
            ..
        })
    ) {
        return false;
    }
    // The turn runs from its first prompt after the last divider: a prompt sent while it ran (a provider other than
    // Claude records it as a prompt, not a steer) doesn't start it again.
    let since = (items[..done].iter())
        .rposition(|i| matches!(i, Item::Done { .. }))
        .map_or(0, |p| p + 1);
    let turn = &items[since..done];
    let start = (turn.iter())
        .position(|i| matches!(i, Item::Prompt(_)))
        .map_or(0, |p| p + 1);
    turn[start..].iter().all(|i| {
        matches!(
            i,
            Item::Prompt(_)
                | Item::Steer(_)
                | Item::Thinking { .. }
                | Item::Notice { .. }
                | Item::Output { .. }
        )
    })
}

/// The turn divider's text: "Worked for 3m 14s · 12.3k in · 175 out · $0.0421".
/// A turn that recorded nothing (an imported session's) reads "Worked", not "Worked for 0s".
pub fn divider_text(verb: &str, secs: f64, usage: Option<Usage>, cost: f64) -> String {
    // Claude ends an interrupted turn with every count at 0, even after a long reply: that reports nothing.
    let usage = usage.filter(|u| u.input > 0 || u.output > 0);
    if secs <= 0.0 && usage.is_none() && cost <= 0.0 {
        return verb
            .trim_end_matches(" for")
            .trim_end_matches(" after")
            .to_owned();
    }
    let tokens = usage
        .map(|u| format!(" · {} in · {} out", count(u.input), count(u.output)))
        .unwrap_or_default();
    let cost = if cost > 0.0 {
        format!(" · ${cost:.4}")
    } else {
        String::new()
    };
    // Whole seconds, and a turn that took any time reads at least "1s", never "0s".
    let ms = if secs > 0.0 {
        (secs.round() as i64).max(1) * 1000
    } else {
        0
    };
    format!("{verb} {}{tokens}{cost}", elapsed(ms))
}

/// How long a turn ran, as T3's working timer and the finished turn's "Worked for" both say it: `12s`, `1m 12s`,
/// `1h 05m`. The one duration format for turns, so the live timer and the finished line agree (#288).
pub fn elapsed(ms: i64) -> String {
    let secs = ms.max(0) / 1000;
    let (m, h) = (secs / 60, secs / 3600);
    if m < 1 {
        format!("{secs}s")
    } else if h < 1 {
        format!("{m}m {:02}s", secs % 60)
    } else {
        format!("{h}h {:02}m", m % 60)
    }
}

/// A token count as T3 writes it: 175, 12.3k, 1.2M.
pub fn count(n: u64) -> String {
    match n {
        0..1_000 => n.to_string(),
        1_000..999_950 => format!("{:.1}k", n as f64 / 1e3),
        _ => format!("{:.1}M", n as f64 / 1e6),
    }
}

/// The timeline's limit row (T3's): "Usage limit reached. Retry after tomorrow at 2:10 AM (Asia/Manila)." in this
/// machine's local time. The reset is in Unix seconds; "Usage limit reached." when the agent didn't say.
pub fn limited_text(resets_at: Option<i64>, now: i64) -> String {
    use chrono::TimeZone as _;
    let now = chrono::Local
        .timestamp_opt(now, 0)
        .single()
        .unwrap_or_else(chrono::Local::now);
    skyelab_core::limit_reset::retry_text(
        resets_at.map(|r| r.saturating_mul(1000)),
        &now,
        skyelab_core::limit_reset::local_zone(),
    )
}

/// `left` seconds as "2h 14m", rounded up to the minute; a day or more as "5d 4h", the minutes dropped.
pub fn wait(left: i64) -> String {
    let minutes = (left + 59) / 60;
    if minutes >= 24 * 60 {
        let hours = minutes / 60;
        return match (hours / 24, hours % 24) {
            (d, 0) => format!("{d}d"),
            (d, h) => format!("{d}d {h}h"),
        };
    }
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h {m}m"),
    }
}

/// Whether a tool call gets the shell card.
pub fn is_shell(name: &str) -> bool {
    matches!(name, "Bash" | "shell")
}

/// Whether a tool call gets the edit card.
pub fn is_edit(name: &str) -> bool {
    matches!(name, "Edit" | "Write" | "MultiEdit")
}

/// A line diff of `old` → `new`: the lines both share at the start and end are context, the rest removed then added.
/// Numbers count from 1 within the snippet.
///
/// shortcut: a prefix/suffix diff, not an LCS; an edit that changes two far-apart spots shows the span between as
/// changed. Fine for Edit's snippets; use a real diff if whole-file rewrites need it.
pub fn line_diff(old: &str, new: &str) -> Vec<(Option<u32>, Option<u32>, LineKind, String)> {
    let a: Vec<&str> = old.lines().collect();
    let b: Vec<&str> = new.lines().collect();
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let n = |i: usize| u32::try_from(i + 1).ok();
    let mut out = Vec::new();
    for (i, l) in a[..head].iter().enumerate() {
        out.push((n(i), n(i), LineKind::Context, (*l).to_owned()));
    }
    for (i, l) in a[head..a.len() - tail].iter().enumerate() {
        out.push((n(head + i), None, LineKind::Removed, (*l).to_owned()));
    }
    for (i, l) in b[head..b.len() - tail].iter().enumerate() {
        out.push((None, n(head + i), LineKind::Added, (*l).to_owned()));
    }
    for i in 0..tail {
        let (x, y) = (a.len() - tail + i, b.len() - tail + i);
        out.push((n(x), n(y), LineKind::Context, a[x].to_owned()));
    }
    out
}

/// The 1-based line of `file` where `old` starts, when it is there exactly once (an Edit's snippet before it runs).
pub fn edit_start(file: &str, old: &str) -> Option<u32> {
    let at = file.find(old).filter(|_| !old.is_empty())?;
    // A second place, overlapping the first or not, leaves the edit's line unknown.
    let next = at + old.chars().next().map_or(1, char::len_utf8);
    if file[next..].contains(old) {
        return None;
    }
    u32::try_from(file[..at].matches('\n').count() + 1).ok()
}

/// Where a finished Edit's snippet starts in its file, from Claude Code's Edit result (`tool_use_result`): its
/// `oldString` found once in one hunk's old side of `structuredPatch` ([`edit_start`] there), shifted by that hunk's
/// `oldStart`. A snippet longer than its hunk (Claude pads it with more unchanged lines than the patch's context) is
/// lined up by its first change, once the hunk's context above that change matches the snippet's own lines. `None`
/// for a replace-all, another tool's result, a snippet found twice, or one nothing places.
pub fn patch_start(result: &serde_json::Value) -> Option<u32> {
    let old = result["oldString"].as_str()?;
    if result["replaceAll"] == true {
        return None;
    }
    let hunks: Vec<(u32, Vec<&str>)> = result["structuredPatch"]
        .as_array()?
        .iter()
        .map(|h| {
            let start = u32::try_from(h["oldStart"].as_u64()?).ok()?;
            Some((
                start,
                h["lines"]
                    .as_array()?
                    .iter()
                    .filter_map(|l| l.as_str())
                    .collect(),
            ))
        })
        .collect::<Option<_>>()?;
    let mut whole = Vec::new();
    for (start, lines) in &hunks {
        let side: String = lines
            .iter()
            .filter_map(|l| l.strip_prefix([' ', '-']))
            .flat_map(|l| [l, "\n"])
            .collect();
        if side.contains(old) {
            whole.push(start.checked_add(edit_start(&side, old)?)?.checked_sub(1)?);
        }
    }
    match whole[..] {
        [line] => return Some(line),
        [] => {}
        _ => return None,
    }
    // Longer than its hunk: the first hunk holds the snippet's first change, after `lead` lines of context.
    let (start, lines) = hunks.first()?;
    let lead = lines.iter().take_while(|l| l.starts_with(' ')).count();
    let new = result["newString"].as_str()?;
    let same = line_diff(old, new)
        .iter()
        .take_while(|l| l.2 == LineKind::Context)
        .count();
    let mine: Vec<&str> = old.lines().collect();
    let k = lead.min(same);
    let above = lines[lead - k..lead].iter().map(|l| &l[1..]);
    let removed = lines.get(lead).and_then(|l| l.strip_prefix('-'));
    let fits = above.eq(mine[same - k..same].iter().copied())
        && removed.is_none_or(|r| mine.get(same) == Some(&r));
    let change = start.checked_add(u32::try_from(lead).ok()?)?;
    fits.then(|| change.checked_sub(u32::try_from(same).ok()?))?
        .filter(|&s| s > 0)
}

/// `lines` (numbered from 1 within their snippet) moved to start at file line `start`, or unnumbered without one.
pub fn renumber(lines: &mut [(Option<u32>, Option<u32>, LineKind, String)], start: Option<u32>) {
    for (old, new, ..) in lines {
        for n in [old, new] {
            // A place from the agent or a stored row may be huge: no numbers rather than an overflow.
            *n = start.and_then(|s| n.and_then(|n| n.checked_add(s)?.checked_sub(1)));
        }
    }
}

/// An Edit / Write / MultiEdit's lines: each edit's diff in turn, or every written line added.
/// An Edit counts from where its result placed it ([`patch_start`]); one with no place, or a MultiEdit, shows no
/// numbers rather than ones counted inside the snippet. A Write's lines are the new file's.
pub fn edit_lines(tool: &super::ToolItem) -> Vec<(Option<u32>, Option<u32>, LineKind, String)> {
    let mut lines = input_lines(&tool.name, &tool.raw, DIFF_LINES);
    if tool.name != "Write" {
        renumber(&mut lines, tool.edit_start.filter(|_| tool.name == "Edit"));
    }
    lines
}

/// [`edit_lines`] from a tool's name and input; a Write gives at most `limit + 1` lines.
pub fn input_lines(
    name: &str,
    raw: &serde_json::Value,
    limit: usize,
) -> Vec<(Option<u32>, Option<u32>, LineKind, String)> {
    let s = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_owned();
    match name {
        // Only what the card can draw: a huge file is never split up every frame.
        "Write" => {
            let content = s(&raw["content"]);
            let head: Vec<&str> = content.lines().take(limit.saturating_add(1)).collect();
            line_diff("", &head.join("\n"))
        }
        "MultiEdit" => raw["edits"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|e| line_diff(&s(&e["old_string"]), &s(&e["new_string"])))
            .collect(),
        _ => line_diff(&s(&raw["old_string"]), &s(&raw["new_string"])),
    }
}

/// How a finished command ended: `exit N` when the output says (unconfirmed: Claude's failed Bash results start
/// "Exit code N"), `failed` for another error, `None` for success or while it runs.
pub fn exit_status(tool: &super::ToolItem) -> Option<String> {
    let result = tool.result.as_deref()?;
    let code = result
        .strip_prefix("Exit code ")
        .and_then(|r| r.split(|c: char| !c.is_ascii_digit()).next())
        .filter(|c| !c.is_empty());
    match (code, tool.is_error) {
        (Some(code), _) => Some(format!("exit {code}")),
        (None, true) => Some("failed".into()),
        (None, false) => None,
    }
}

/// Command output as a terminal would leave it: escape sequences dropped, a carriage return overwriting its line.
pub fn plain_output(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut line = String::new();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => {
                // CSI: ESC [ params… final byte (@ to ~). OSC (titles, links): ESC ] … BEL or ESC \\. Any other
                // escape: drop the next char.
                if chars.next_if_eq(&'[').is_some() {
                    for n in chars.by_ref() {
                        if ('@'..='~').contains(&n) {
                            break;
                        }
                    }
                } else if chars.next_if_eq(&']').is_some() {
                    while let Some(n) = chars.next() {
                        if n == '\u{7}' || (n == '\u{1b}' && chars.next_if_eq(&'\\').is_some()) {
                            break;
                        }
                    }
                } else {
                    chars.next();
                }
            }
            '\r' if chars.peek() != Some(&'\n') => line.clear(),
            '\r' => {}
            '\n' => {
                out.push_str(&line);
                out.push('\n');
                line.clear();
            }
            c => line.push(c),
        }
    }
    out.push_str(&line);
    out
}

/// A tool result's content is a string or an array of blocks; keep the text.
pub fn result_text(content: &serde_json::Value) -> String {
    match content {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(blocks) => blocks
            .iter()
            .filter_map(|b| match b["type"].as_str() {
                Some("image") => Some(skyelab_protocol::image_label(b)),
                _ => b["text"].as_str().map(str::to_owned),
            })
            .collect::<Vec<_>>()
            .join("\n"),
        serde_json::Value::Null => String::new(),
        other => other.to_string(),
    }
}
