//! Claude Code's PreToolUse hook that SkyeLab adds to every Claude agent launch (#129); it keeps quiet in Full access
//! (title and commit helper calls run no tools and pass `disableAllHooks`). Claude runs
//! read-only commands (`echo`, `ls`, …) and calls an earlier "Allow for this thread" covers without asking, so a
//! command disguised with a hidden bidi or zero-width character would never reach an approval card. This hook makes
//! Claude ask for any call whose input holds one.
//!
//! The hook is SkyeLab's own executable run as `<exe> --pre-tool-hook`. It reads only stdin, writes only stdout,
//! touches no file or network and logs nothing. It never answers "allow": it stays silent (Claude decides as usual)
//! or says "ask", and anything it can't read answers "ask".

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::Path;

/// The argument that runs the hook instead of the app.
pub const PRE_TOOL_HOOK_FLAG: &str = "--pre-tool-hook";

/// The most stdin the hook reads; a larger input asks (a `Write` of a huge file is still read in full below this).
pub(crate) const MAX_INPUT: u64 = 64 * 1024 * 1024;

/// The hook's answer to Claude's PreToolUse `input`: `Some(json)` to make Claude ask, `None` for no opinion.
pub fn answer(input: &[u8]) -> Option<String> {
    let ask = |why: &str| {
        Some(
            json!({
                "hookSpecificOutput": {
                    "hookEventName": "PreToolUse",
                    "permissionDecision": "ask",
                    "permissionDecisionReason": why,
                }
            })
            .to_string(),
        )
    };
    let Ok(v) = serde_json::from_slice::<Value>(input) else {
        return ask("SkyeLab couldn't read this tool call, so it asks.");
    };
    if !v.is_object() {
        return ask("SkyeLab couldn't read this tool call, so it asks.");
    }
    // Full access: nothing asks, by the user's choice. Any other or missing mode is checked.
    if v["permission_mode"] == "bypassPermissions" {
        return None;
    }
    match hidden_in(&v) {
        None => ask("SkyeLab couldn't read this tool call, so it asks."),
        Some(true) => ask(
            "The input holds hidden characters (bidi or zero-width) that can make it read as something else.",
        ),
        Some(false) => None,
    }
}

/// Whether a PreToolUse event's tool call holds a hidden character (`skyelab_core::hidden_text::hidden`) in its
/// input or tool name; `None` when it has no `tool_input` to check. Claude's hook and Codex's share it.
pub(crate) fn hidden_in(v: &Value) -> Option<bool> {
    let input = v.get("tool_input")?;
    Some(
        skyelab_core::hidden_text::json_has_hidden(input)
            || v["tool_name"]
                .as_str()
                .is_some_and(skyelab_core::hidden_text::has_hidden),
    )
}

/// Runs the hook on this process's stdin and stdout; the exit code. Any read error answers "ask".
pub fn main() -> i32 {
    let mut input = Vec::new();
    let read = std::io::stdin()
        .lock()
        .take(MAX_INPUT + 1)
        .read_to_end(&mut input);
    let reply = match read {
        Ok(n) if n as u64 <= MAX_INPUT => answer(&input),
        _ => answer(b""), // too big or unreadable: unparseable, so it asks
    };
    if let Some(reply) = reply {
        let mut out = std::io::stdout().lock();
        if out
            .write_all(reply.as_bytes())
            .and_then(|()| out.flush())
            .is_err()
        {
            // Claude reads a non-zero, non-2 exit as a hook error and goes on; 2 blocks the call, the safer side.
            return 2;
        }
    }
    0
}

/// The `hooks` setting that runs `exe --pre-tool-hook` before every tool call. `None` when `exe` can't be written as
/// one shell word safely (a control character in the path).
pub fn settings(exe: &Path) -> Option<Value> {
    let command = hook_command(exe.to_str()?, cfg!(windows))?;
    Some(json!({
        "PreToolUse": [{
            "matcher": "*",
            "hooks": [{ "type": "command", "command": command }],
        }]
    }))
}

/// `exe --pre-tool-hook` as one shell command line. Claude runs it through bash (Git Bash on Windows): one
/// single-quoted word. On Windows the path loses its `\\?\` prefix and takes `/`, and a path of plain characters goes
/// unquoted, so PowerShell (Claude's fallback without Git Bash) runs it as well.
pub fn hook_command(exe: &str, windows: bool) -> Option<String> {
    Some(format!("{} {PRE_TOOL_HOOK_FLAG}", exe_word(exe, windows)?))
}

/// `exe` as one shell word for a hook command line (see [`hook_command`]); `None` with a control character.
pub(crate) fn exe_word(exe: &str, windows: bool) -> Option<String> {
    if exe.chars().any(char::is_control) {
        return None;
    }
    let exe = if windows {
        exe.strip_prefix(r"\\?\").unwrap_or(exe).replace('\\', "/")
    } else {
        exe.to_owned()
    };
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-:".contains(c);
    Some(if windows && exe.chars().all(plain) {
        exe
    } else {
        format!("'{}'", exe.replace('\'', r"'\''"))
    })
}

/// Why a Cursor tool call too big to read stopped the turn.
pub(crate) const CURSOR_UNREADABLE: &str = "SkyeLab stopped this turn: Cursor started a tool call too big for SkyeLab \
    to check for hidden characters, and Cursor can't ask first. The command may already have run.";

/// What a Cursor call holding a hidden character means, with the call drawn escaped: `Some((true, why))` stops the
/// turn; in Full access (`quiet`) `Some((false, warning))` only warns. `None` for a plain call.
pub(crate) fn cursor_hidden(name: &str, input: &Value, quiet: bool) -> Option<(bool, String)> {
    use skyelab_core::hidden_text::{has_hidden, json_has_hidden, reveal};
    if !has_hidden(name) && !json_has_hidden(input) {
        return None;
    }
    let call = format!("{} {}", reveal(name), reveal(&input.to_string()));
    let call = crate::acp_updates::truncate_utf8(&call, 2000);
    Some(if quiet {
        (
            false,
            format!(
                "Cursor started a tool call whose input holds hidden characters (bidi or zero-width). Full access \
             doesn't stop it. Check what it did. It was: {call}"
            ),
        )
    } else {
        (
            true,
            format!(
                "SkyeLab stopped this turn: Cursor started a tool call whose input holds hidden characters (bidi or \
             zero-width), and Cursor can't ask first. The command may already have run. It was: {call}"
            ),
        )
    })
}

/// SkyeLab's own executable, canonicalized: what the hook runs.
pub(crate) fn own_exe() -> anyhow::Result<std::path::PathBuf> {
    use anyhow::Context as _;
    // Tests run from a test binary: the hook must be the real `skyelab`.
    #[cfg(debug_assertions)]
    if let Some(exe) = std::env::var_os("SKYELAB_HOOK_EXE") {
        return Ok(exe.into());
    }
    let exe = std::env::current_exe().context("finding SkyeLab's own executable for the hook")?;
    std::fs::canonicalize(&exe).context("resolving SkyeLab's own executable for the hook")
}

#[cfg(test)]
#[path = "pre_tool_hook_test.rs"]
mod tests;
