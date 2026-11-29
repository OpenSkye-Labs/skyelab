//! Colors for a markdown code fence: the whole block parsed at once, its scopes named the way gpui-component named
//! them (`markdown_code_test` holds the two together), so code blocks keep their colors. Diff rows keep the shorter
//! table in `syntax.rs` until their colors change on purpose.

use super::SYNTAXES;
use crate::ui::HighlightTheme;
use gpui::HighlightStyle;
use std::collections::HashMap;
use std::ops::Range;
use syntect::parsing::{ParseState, Scope, ScopeStack, SyntaxReference};
use syntect::util::LinesWithEndings;

/// Style runs covering all of `code`, gaps in the default style; none for a language syntect doesn't know.
pub fn highlight_code(
    language: &str,
    code: &str,
    theme: &HighlightTheme,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let Some(syntax) = fence_syntax(language) else {
        return Vec::new();
    };
    let mut runs = Vec::new();
    let mut at = 0;
    for (range, name) in names(syntax, code) {
        if at < range.start {
            runs.push((at..range.start, HighlightStyle::default()));
        }
        at = range.end;
        runs.push((range, theme.style(name).unwrap_or_default()));
    }
    if at < code.len() {
        runs.push((at..code.len(), HighlightStyle::default()));
    }
    runs
}

/// A fence's language as syntect knows it: the word itself, its usual name (`py` is `python`), or syntect's own
/// spelling of that name.
fn fence_syntax(language: &str) -> Option<&'static SyntaxReference> {
    let lower = language.to_lowercase();
    let usual = match lower.as_str() {
        "plain" | "plaintext" => "text",
        "jsonc" => "json",
        "sh" => "bash",
        "c++" => "cpp",
        "cs" => "csharp",
        "scss" => "css",
        "ex" => "elixir",
        "js" => "javascript",
        "kt" | "kts" | "ktm" => "kotlin",
        "makefile" => "make",
        "md" | "mdx" => "markdown",
        "markdown-inline" => "markdown_inline",
        "php3" | "php4" | "php5" | "phtml" => "php",
        "protobuf" => "proto",
        "py" | "pyi" => "python",
        "rb" => "ruby",
        "rs" => "rust",
        "ts" => "typescript",
        "yml" => "yaml",
        other => other,
    };
    let spelled = match usual {
        "text" => return None,
        "csharp" => "cs",
        "make" => "Makefile",
        "markdown_inline" => "md",
        "embedded_template" | "ejs" => "erb",
        other => other,
    };
    [language, usual, spelled]
        .into_iter()
        .find_map(|token| SYNTAXES.find_syntax_by_token(token))
        .filter(|s| s.name != "Plain Text")
}

/// Ordered, non-overlapping highlight names over `code`; next to each other, equal names join.
fn names(syntax: &SyntaxReference, code: &str) -> Vec<(Range<usize>, &'static str)> {
    let mut parser = ParseState::new(syntax);
    let mut scopes = ScopeStack::new();
    let mut known: HashMap<Scope, Option<&'static str>> = HashMap::new();
    let mut out: Vec<(Range<usize>, &'static str)> = Vec::new();
    let mut push =
        |r: Range<usize>, scopes: &ScopeStack, out: &mut Vec<(Range<usize>, &'static str)>| {
            if r.is_empty() {
                return;
            }
            // The innermost scope that names something wins: a string's quotes color as the string.
            let Some(name) = scopes
                .scopes
                .iter()
                .rev()
                .find_map(|s| *known.entry(*s).or_insert_with(|| name(*s)))
            else {
                return;
            };
            match out.last_mut() {
                Some((last, n)) if last.end == r.start && *n == name => last.end = r.end,
                _ => out.push((r, name)),
            }
        };
    let mut offset = 0;
    for line in LinesWithEndings::from(code) {
        // A line syntect can't parse stays plain; the next starts from the scopes it had.
        if let Ok(ops) = parser.parse_line(line, &SYNTAXES) {
            let mut at = 0;
            for (ix, op) in ops {
                push(offset + at..offset + ix, &scopes, &mut out);
                let _ = scopes.apply(&op);
                at = ix;
            }
            push(offset + at..offset + line.len(), &scopes, &mut out);
        }
        offset += line.len();
    }
    out
}

/// Scope prefixes and the highlight name each gives, first match wins; `None` leaves it to an enclosing scope.
const TABLE: &[(&[&str], Option<&str>)] = &[
    (
        &[
            "punctuation.definition.string",
            "punctuation.definition.comment",
            "invalid",
            "meta",
            "source",
            "text",
        ],
        None,
    ),
    (
        &["comment.block.documentation", "comment.line.documentation"],
        Some("comment.doc"),
    ),
    (&["comment"], Some("comment")),
    (&["constant.character.escape"], Some("string.escape")),
    (&["string.regexp"], Some("string.regex")),
    (&["string"], Some("string")),
    (&["constant.numeric"], Some("number")),
    (&["constant.language.boolean"], Some("boolean")),
    (
        &["constant", "support.constant", "entity.name.constant"],
        Some("constant"),
    ),
    (&["keyword.operator"], Some("operator")),
    (&["keyword.control.import"], Some("preproc")),
    // gpui-component's declaration-word check matches the `type` in every `storage.type` scope, so all are keywords.
    (
        &["keyword", "storage.modifier", "storage.type"],
        Some("keyword"),
    ),
    (
        &[
            "entity.name.function",
            "support.function",
            "variable.function",
        ],
        Some("function"),
    ),
    (
        &[
            "entity.name.type",
            "entity.name.class",
            "entity.name.struct",
            "entity.name.enum",
            "entity.name.trait",
            "entity.name.interface",
            "entity.other.inherited-class",
            "support.type",
            "support.class",
        ],
        Some("type"),
    ),
    (&["entity.name.tag"], Some("tag")),
    (&["entity.other.attribute-name"], Some("attribute")),
    (&["entity.name.label"], Some("label")),
    (&["entity.name.section", "markup.heading"], Some("title")),
    (&["variable.language"], Some("variable.special")),
    (
        &[
            "variable.other.member",
            "variable.other.property",
            "support.variable.property",
        ],
        Some("property"),
    ),
    (&["variable"], Some("variable")),
    (&["markup.bold"], Some("emphasis.strong")),
    (&["markup.italic"], Some("emphasis")),
    (&["markup.underline.link"], Some("link_uri")),
    (&["markup.raw"], Some("text.literal")),
    (&["markup.list"], Some("punctuation.list_marker")),
    (
        &["punctuation.section", "punctuation.definition.block"],
        Some("punctuation.bracket"),
    ),
    (
        &["punctuation.separator", "punctuation.terminator"],
        Some("punctuation.delimiter"),
    ),
    (&["punctuation"], Some("punctuation")),
];

pub(super) fn name(scope: Scope) -> Option<&'static str> {
    let s = scope.build_string();
    let is = |p: &str| s == p || s.strip_prefix(p).is_some_and(|r| r.starts_with('.'));
    TABLE
        .iter()
        .find(|(prefixes, _)| prefixes.iter().any(|p| is(p)))
        .and_then(|(_, name)| *name)
}
