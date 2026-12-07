//! Live Markdown in a text area (the composer's prompt, #330): which bytes of the plain text draw bold, italic, as
//! code, struck, as a link or muted, and which are markers (`**`, `#`, a fence) drawn faint until the caret enters
//! their span. The text itself never changes: the agent gets exactly the Markdown typed. No GPUI types here.

use std::ops::Range;

/// How a run of text draws. `Default` is the field's plain text.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Style {
    pub bold: bool,
    pub italic: bool,
    pub mono: bool,
    pub strike: bool,
    /// An inline code span's fill.
    pub fill: bool,
    pub tone: Tone,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tone {
    #[default]
    Text,
    /// Quotes, list markers, rules, a checked task, a marker the caret is in.
    Muted,
    /// A marker the caret is outside of.
    Faint,
    Link,
}

/// What one construct adds to its bytes.
#[derive(Clone, Copy)]
enum Look {
    Bold,
    Italic,
    Mono,
    Code,
    Strike,
    Muted,
    Link,
    /// A marker: faint, or muted while the caret is inside `Span::whole`.
    Marker,
}

struct Span {
    range: Range<usize>,
    look: Look,
    /// The construct the span belongs to: a marker shows while the caret is in it (ends included).
    whole: Range<usize>,
}

/// The styled runs of `text`, sorted and apart; bytes outside them are plain. `caret`: the caret's byte;
/// `tokens`: inline token ranges, never styled (a chip's `[x](skyelab-context:1)` is not a link).
pub(super) fn styles(
    text: &str,
    caret: usize,
    tokens: &[Range<usize>],
) -> Vec<(Range<usize>, Style)> {
    let mut spans = Vec::new();
    let mut fence = false;
    let mut start = 0;
    for line in text.split('\n') {
        let end = start + line.len();
        let whole = start..end;
        let trimmed = line.trim_start();
        let lead = line.len() - trimmed.len();
        if is_fence(line) {
            fence = !fence;
            spans.push(span(start + lead..end, Look::Marker, &whole));
            spans.push(span(whole.clone(), Look::Mono, &whole));
        } else if fence {
            spans.push(span(whole.clone(), Look::Mono, &whole));
        } else {
            line_spans(line, start, &mut spans);
        }
        start = end + 1;
    }
    spans.retain(|s| {
        !tokens
            .iter()
            .any(|t| t.start < s.whole.end && s.whole.start < t.end)
    });
    sweep(spans, caret)
}

fn span(range: Range<usize>, look: Look, whole: &Range<usize>) -> Span {
    Span {
        range,
        look,
        whole: whole.clone(),
    }
}

/// A line outside a code block: its block marker (heading, quote, list, task, rule), then its inline spans.
fn line_spans(line: &str, at: usize, out: &mut Vec<Span>) {
    let whole = at..at + line.len();
    let trimmed = line.trim_start();
    let lead = line.len() - trimmed.len();
    if is_rule(trimmed) {
        return out.push(span(whole.clone(), Look::Muted, &whole));
    }
    let mut body = lead;
    if let Some(n) = heading(trimmed) {
        out.push(span(at + lead..at + lead + n, Look::Marker, &whole));
        out.push(span(at + lead + n..whole.end, Look::Bold, &whole));
        body += n;
    } else if let Some(n) = super::md_keys::item_marker(trimmed) {
        out.push(span(at + lead..at + lead + n, Look::Muted, &whole));
        body += n;
        if trimmed.starts_with('>') {
            out.push(span(at + body..whole.end, Look::Muted, &whole));
        } else if let Some(done) = task_box(&trimmed[n..]) {
            out.push(span(at + body..at + body + 4, Look::Muted, &whole));
            if done {
                let rest = at + body + 4..whole.end;
                out.push(span(rest.clone(), Look::Strike, &whole));
                out.push(span(rest, Look::Muted, &whole));
            }
            body += 4;
        }
    }
    inline(&line[body..], at + body, out);
}

fn is_rule(t: &str) -> bool {
    let t = t.trim_end();
    t.len() >= 3 && ['-', '*', '_'].iter().any(|&c| t.chars().all(|x| x == c))
}

/// `# ` .. `###### `: the marker's length with its space.
fn heading(t: &str) -> Option<usize> {
    let n = t.bytes().take_while(|&b| b == b'#').count();
    ((1..=6).contains(&n) && t[n..].starts_with(' ')).then_some(n + 1)
}

/// A fence line: three backticks after the indent and no other backtick (```` ```ls``` ```` is inline code).
pub(super) fn is_fence(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("```") && !t.trim_start_matches('`').contains('`')
}

/// `[ ] ` or `[x] ` after a list marker: whether it is checked.
pub(super) fn task_box(t: &str) -> Option<bool> {
    match t.get(..4)? {
        "[ ] " => Some(false),
        "[x] " | "[X] " => Some(true),
        _ => None,
    }
}

/// Code spans, `**`/`__` bold, `*`/`_` italic, `~~` strike and `[text](url)` links in `s` (at byte `at`).
fn inline(s: &str, at: usize, out: &mut Vec<Span>) {
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let found = match b[i] {
            b'`' => s[i + 1..].find('`').map(|n| {
                let end = i + 1 + n + 1;
                let whole = at + i..at + end;
                out.push(span(at + i + 1..at + end - 1, Look::Code, &whole));
                for m in [at + i..at + i + 1, at + end - 1..at + end] {
                    out.push(span(m, Look::Marker, &whole));
                }
                end
            }),
            b'*' | b'_' | b'~' => delimited(s, i, at, out),
            b'[' => link(s, i, at, out),
            _ => None,
        };
        i = match found {
            Some(end) => end,
            None => i + s[i..].chars().next().map_or(1, char::len_utf8),
        };
    }
}

/// A `**`, `__`, `*`, `_` or `~~` run starting at `i`, closed later on the line: its end.
fn delimited(s: &str, i: usize, at: usize, out: &mut Vec<Span>) -> Option<usize> {
    let c = s.as_bytes()[i];
    let double = s.as_bytes().get(i + 1) == Some(&c);
    if c == b'~' && !double {
        return None;
    }
    // snake_case and 2*3 are not emphasis.
    if c == b'_'
        && s[..i]
            .chars()
            .next_back()
            .is_some_and(char::is_alphanumeric)
    {
        return None;
    }
    let w = if double { 2 } else { 1 };
    let mark = &s[i..i + w];
    let from = i + w;
    let inner = near(&s[from..], mark).filter(|&n| n > 0)?;
    let body = &s[from..from + inner];
    if body.starts_with(' ') || body.ends_with(' ') {
        return None;
    }
    let end = from + inner + w;
    // A closing `_` inside a word (`_private_field`) closes nothing.
    if c == b'_' && s[end..].chars().next().is_some_and(char::is_alphanumeric) {
        return None;
    }
    let whole = at + i..at + end;
    let look = match (c, double) {
        (b'~', _) => Look::Strike,
        (_, true) => Look::Bold,
        _ => Look::Italic,
    };
    out.push(span(at + from..at + from + inner, look, &whole));
    for m in [at + i..at + from, at + end - w..at + end] {
        out.push(span(m, Look::Marker, &whole));
    }
    inline(body, at + from, out);
    Some(end)
}

/// Where `what` is in `s`, looking no further than `REACH` bytes.
// shortcut: a construct longer than REACH stays plain; it keeps a long line of `[` or `*` from scanning to its end
// at every one (quadratic). Raise it if real prompts link or bold longer runs.
fn near(s: &str, what: &str) -> Option<usize> {
    const REACH: usize = 2048;
    let mut cut = REACH.min(s.len());
    while !s.is_char_boundary(cut) {
        cut -= 1;
    }
    let found = s[..cut].find(what)?;
    Some(found)
}

/// `[text](url)` at `i`: the text a link, the brackets and the url markers.
fn link(s: &str, i: usize, at: usize, out: &mut Vec<Span>) -> Option<usize> {
    let close = i + near(&s[i..], "](")?;
    let end = close + 2 + near(&s[close + 2..], ")")? + 1;
    if close == i + 1 {
        return None;
    }
    let whole = at + i..at + end;
    out.push(span(at + i + 1..at + close, Look::Link, &whole));
    for m in [at + i..at + i + 1, at + close..at + end] {
        out.push(span(m, Look::Marker, &whole));
    }
    Some(end)
}

/// Folds overlapping spans into sorted runs, each with every look that covers it. One pass: the spans sorted by
/// start, the ones open at each cut kept aside (a few: nesting is shallow).
fn sweep(mut spans: Vec<Span>, caret: usize) -> Vec<(Range<usize>, Style)> {
    spans.sort_by_key(|s| s.range.start);
    let mut cuts: Vec<usize> = spans
        .iter()
        .flat_map(|s| [s.range.start, s.range.end])
        .collect();
    cuts.sort_unstable();
    cuts.dedup();
    let mut out: Vec<(Range<usize>, Style)> = Vec::new();
    let mut open: Vec<&Span> = Vec::new();
    let mut next = 0;
    for w in cuts.windows(2) {
        let (a, b) = (w[0], w[1]);
        open.retain(|s| s.range.end > a);
        while next < spans.len() && spans[next].range.start <= a {
            if spans[next].range.end > a {
                open.push(&spans[next]);
            }
            next += 1;
        }
        if open.is_empty() {
            continue;
        }
        let mut style = Style::default();
        for s in &open {
            match s.look {
                Look::Bold => style.bold = true,
                Look::Italic => style.italic = true,
                Look::Mono => style.mono = true,
                Look::Code => (style.mono, style.fill) = (true, true),
                Look::Strike => style.strike = true,
                Look::Muted if style.tone == Tone::Text => style.tone = Tone::Muted,
                Look::Link if style.tone == Tone::Text => style.tone = Tone::Link,
                Look::Marker => {
                    let inside = s.whole.start <= caret && caret <= s.whole.end;
                    style.tone = if inside { Tone::Muted } else { Tone::Faint };
                }
                Look::Muted | Look::Link => {}
            }
        }
        match out.last_mut() {
            Some((r, s)) if r.end == a && *s == style => r.end = b,
            _ => out.push((a..b, style)),
        }
    }
    out
}
