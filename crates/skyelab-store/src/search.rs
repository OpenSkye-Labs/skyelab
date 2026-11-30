//! Thread search over titles and message text: every typed word must match, quoted text is one phrase.

use anyhow::Result;
use rusqlite::types::Value;

use crate::{Store, THREAD_COLS, Thread, thread_from_row};
use skyelab_core::markdown::plain_line;

/// A thread that matched, with the matched line of its newest matching message as plain text (none for a
/// title-only match) and where each typed word sits in it (byte ranges, in order).
#[derive(Debug, Clone)]
pub struct SearchHit {
    pub thread: Thread,
    pub snippet: Option<String>,
    pub marks: Vec<std::ops::Range<usize>>,
}

/// The most terms a query keeps, and the most characters a term keeps: each term is one SQL condition, and SQLite
/// refuses an expression over 1,000 deep or a LIKE pattern over 50,000 bytes (a pasted log would hit both).
const MAX_TERMS: usize = 32;
const MAX_TERM_CHARS: usize = 256;

/// One typed term: a word, or text inside double quotes.
#[derive(Debug, Clone)]
struct Term {
    text: String,
    quoted: bool,
}

impl Term {
    /// T3's rule: an unquoted word under four letters must start a word (`out` skips `about` and `stdout`), so a
    /// short common word doesn't match half the history; longer words and quoted text match anywhere. A term that
    /// starts with a symbol (`-x`, `#4`) has no word to start.
    fn starts_word(&self) -> bool {
        !self.quoted
            && self.text.chars().count() < 4
            && self.text.chars().next().is_some_and(char::is_alphanumeric)
    }
}

/// The query's terms: text inside double quotes is one term (an unclosed quote runs to the end), the rest is split
/// on whitespace. Repeats are dropped, and only the first [`MAX_TERMS`], each cut to [`MAX_TERM_CHARS`], are kept.
#[cfg(test)]
fn query_terms(query: &str) -> Vec<String> {
    parse(query).into_iter().map(|t| t.text).collect()
}

fn parse(query: &str) -> Vec<Term> {
    let mut terms: Vec<Term> = Vec::new();
    let parts = query
        .split('"')
        .enumerate()
        .flat_map(|(i, part)| match i % 2 {
            1 => vec![(part.trim(), true)],
            _ => part.split_whitespace().map(|w| (w, false)).collect(),
        });
    for (part, quoted) in parts.filter(|(t, _)| !t.is_empty()) {
        let text: String = part.chars().take(MAX_TERM_CHARS).collect();
        if !terms
            .iter()
            .any(|t| t.text.to_lowercase() == text.to_lowercase())
        {
            terms.push(Term { text, quoted });
        }
        if terms.len() == MAX_TERMS {
            break;
        }
    }
    terms
}

/// Whether `title` holds every term of `query` by the store's rules, for a list that filters titles live.
pub fn title_matches(title: &str, query: &str) -> bool {
    let terms = parse(query);
    !terms.is_empty() && terms.iter().all(|t| !hits(title, t).is_empty())
}

/// Where `term` sits in `hay` ignoring case, as byte ranges: every place, or only word starts when the term must
/// start a word.
fn hits(hay: &str, term: &Term) -> Vec<std::ops::Range<usize>> {
    let mut all = find_all_ci(hay, &term.text);
    if term.starts_word() {
        all.retain(|r| at_word_start(hay, r.start));
    }
    all
}

fn at_word_start(hay: &str, at: usize) -> bool {
    hay[..at]
        .chars()
        .next_back()
        .is_none_or(|c| !c.is_alphanumeric())
}

/// The SQL function `skyelab_word(text, needle)`: `needle` sits at a word start in `text`, ignoring case.
pub(crate) fn register(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    use rusqlite::functions::FunctionFlags;
    conn.create_scalar_function(
        "skyelab_word",
        2,
        FunctionFlags::SQLITE_UTF8
            | FunctionFlags::SQLITE_DETERMINISTIC
            | FunctionFlags::SQLITE_DIRECTONLY,
        |ctx| {
            let (text, needle) = (ctx.get::<Option<String>>(0)?, ctx.get::<String>(1)?);
            Ok(text.is_some_and(|text| {
                find_all_ci(&text, &needle)
                    .iter()
                    .any(|r| at_word_start(&text, r.start))
            }))
        },
    )
}

/// The trigram index needs three characters; shorter terms are checked as substrings instead.
fn indexed(term: &str) -> bool {
    term.chars().count() >= 3
}

fn like(term: &str) -> Value {
    let escaped = term
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    Value::Text(format!("%{escaped}%"))
}

impl Store {
    /// Threads whose title holds every term of `query`, or one of whose messages (prompts, assistant text) does,
    /// in `project` or in every project: those holding the terms written together at a word start (a title or a
    /// message) first, then the rest, each most recently updated first. Deleted threads, side chats and removed
    /// projects are left out. Messages are found through a trigram index, so a query whose terms are all under
    /// three characters finds a message only when they are written together and that is three or more.
    #[cfg_attr(feature = "hotpath", hotpath::measure)]
    #[tracing::instrument(name = "store.search_threads", skip_all)]
    pub fn search_threads(
        &self,
        query: &str,
        project: Option<i64>,
        limit: usize,
    ) -> Result<Vec<SearchHit>> {
        let terms = parse(query);
        if terms.is_empty() {
            return Ok(Vec::new());
        }
        let mut args = vec![
            project.map_or(Value::Null, Value::Integer),
            Value::Integer(i64::try_from(limit).unwrap_or(i64::MAX)),
        ];
        let mut arg = |v: Value| {
            args.push(v);
            format!("?{}", args.len())
        };
        let title = terms
            .iter()
            .map(|t| holds(&mut arg, "t.title", t))
            .collect::<Vec<_>>()
            .join(" AND ");
        // The terms joined by single spaces, at a word start: a thread holding them together lists first (#79).
        let phrase = (terms.len() > 1).then(|| Term {
            text: terms
                .iter()
                .map(|t| t.text.as_str())
                .collect::<Vec<_>>()
                .join(" "),
            quoted: false,
        });
        let (title_phrase, phrase_join, phrase_row) = match &phrase {
            Some(p) => {
                let at = arg(Value::Text(p.text.clone()));
                let title_phrase = format!("skyelab_word(t.title, {at})");
                if indexed(&p.text) {
                    let m = arg(Value::Text(fts_string(&p.text)));
                    (
                        title_phrase,
                        format!(
                            "LEFT JOIN (SELECT thread_id, max(rowid) AS row FROM event_text
                               WHERE event_text MATCH {m} AND skyelab_word(body, {at}) GROUP BY thread_id) ph
                             ON ph.thread_id = t.id"
                        ),
                        "ph.row",
                    )
                } else {
                    (title_phrase, String::new(), "NULL")
                }
            }
            None => ("0".to_owned(), String::new(), "NULL"),
        };
        // Each indexed term is a quoted FTS5 string, so its text is never read as syntax (NEAR, *, -, :, ^).
        let mut phrases: Vec<String> = terms
            .iter()
            .filter(|t| indexed(&t.text))
            .map(|t| fts_string(&t.text))
            .collect();
        // Only short words (`go to`, `PR #4`): the index can still find them written together.
        if let Some(p) = phrase
            .as_ref()
            .filter(|p| phrases.is_empty() && indexed(&p.text))
        {
            phrases.push(fts_string(&p.text));
        }
        let (hits, hit_row) = if phrases.is_empty() {
            (String::new(), "NULL")
        } else {
            let mut cond = format!("event_text MATCH {}", arg(Value::Text(phrases.join(" "))));
            // Terms the index can't hold to the rule: too short for trigrams, or one that must start a word.
            for t in terms
                .iter()
                .filter(|t| !indexed(&t.text) || t.starts_word())
            {
                cond += &format!(" AND {}", holds(&mut arg, "body", t));
            }
            (
                format!(
                    "LEFT JOIN (SELECT thread_id, max(rowid) AS row FROM event_text WHERE {cond} GROUP BY thread_id) h
                     ON h.thread_id = t.id"
                ),
                "h.row",
            )
        };
        // The hit row follows the thread's columns: the phrase's message when there is one.
        let hit_col = THREAD_COLS.split(", ").count();
        let cols = THREAD_COLS
            .split(", ")
            .map(|c| format!("t.{c}"))
            .collect::<Vec<_>>()
            .join(", ");
        let sql = format!(
            "SELECT {cols}, COALESCE({phrase_row}, {hit_row}) FROM threads t JOIN projects p ON p.id = t.project_id
               {hits} {phrase_join}
             WHERE t.deleted_at IS NULL AND t.side_of IS NULL AND p.removed_at IS NULL
               AND (?1 IS NULL OR t.project_id = ?1)
               AND (({title}) OR {hit_row} IS NOT NULL)
             ORDER BY ({phrase_row} IS NOT NULL OR {title_phrase}) DESC, t.updated_at DESC, t.id DESC LIMIT ?2"
        );
        let found: Vec<(Thread, Option<i64>)> = self
            .conn
            .prepare(&sql)?
            .query_map(rusqlite::params_from_iter(args), |r| {
                Ok((thread_from_row(r)?, r.get(hit_col)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        // Bodies are read for the listed hits only, after the limit.
        let mut body = self
            .conn
            .prepare_cached("SELECT body FROM event_text WHERE rowid = ?1")?;
        found
            .into_iter()
            .map(|(thread, row)| {
                let snippet = match row {
                    Some(row) => Some(match_line(
                        &body.query_row([row], |r| r.get::<_, String>(0))?,
                        &terms,
                        phrase.as_ref(),
                    )),
                    None => None,
                };
                let marks = snippet
                    .as_deref()
                    .map_or_else(Vec::new, |s| marks(s, &terms));
                Ok(SearchHit {
                    thread,
                    snippet,
                    marks,
                })
            })
            .collect()
    }
}

/// The SQL condition that `col` holds `t`, at a word start when it must start one.
fn holds(arg: &mut impl FnMut(Value) -> String, col: &str, t: &Term) -> String {
    // Not `LIKE` too: it folds ASCII case only, so `été` would miss `ÉTÉ`; skyelab_word folds any case.
    if t.starts_word() {
        format!("skyelab_word({col}, {})", arg(Value::Text(t.text.clone())))
    } else {
        format!("{col} LIKE {} ESCAPE '\\'", arg(like(&t.text)))
    }
}

fn fts_string(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

/// How far before the match a snippet starts, so a one-line row still shows the match.
const SNIPPET_LEAD: usize = 24;
/// A snippet's most characters, ellipses included.
const SNIPPET_LEN: usize = 120;

/// Where the snippet of `body` starts reading: the phrase where it starts a word (as the SQL ranks it), else the
/// earliest term.
fn anchor(body: &str, terms: &[Term], phrase: Option<&Term>) -> Option<usize> {
    phrase
        .and_then(|p| {
            hits(body, p)
                .into_iter()
                .find(|r| at_word_start(body, r.start))
                .map(|r| r.start)
        })
        .or_else(|| {
            terms
                .iter()
                .filter_map(|t| hits(body, t).first().map(|r| r.start))
                .min()
        })
}

/// The snippet of `body` around the match: from its plain text, or from the text as written when the match sits
/// only where the plain text drops it (fenced code, a link target).
fn match_line(body: &str, terms: &[Term], phrase: Option<&Term>) -> String {
    let plain = plain_line(body);
    match anchor(&plain, terms, phrase) {
        Some(at) => snippet(&plain, at),
        None => snippet(body, anchor(body, terms, phrase).unwrap_or(0)),
    }
}

/// Where `needle` starts in `hay` ignoring case, each match after the last, as byte ranges of `hay`.
fn find_all_ci(hay: &str, needle: &str) -> Vec<std::ops::Range<usize>> {
    let needle: Vec<char> = needle.chars().flat_map(char::to_lowercase).collect();
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    if needle.is_empty() {
        return out;
    }
    for (i, _) in hay.char_indices() {
        if out.last().is_some_and(|r| i < r.end) {
            continue;
        }
        let mut lower = Vec::new();
        let mut end = i;
        for c in hay[i..].chars() {
            lower.extend(c.to_lowercase());
            end += c.len_utf8();
            if lower.len() >= needle.len() {
                break;
            }
        }
        if lower.starts_with(&needle) {
            out.push(i..end);
        }
    }
    out
}

/// Every place a term sits in `snippet` (a short word only at a word start), in order, overlaps merged.
fn marks(snippet: &str, terms: &[Term]) -> Vec<std::ops::Range<usize>> {
    let mut all: Vec<_> = terms.iter().flat_map(|t| hits(snippet, t)).collect();
    all.sort_by_key(|r| r.start);
    let mut out: Vec<std::ops::Range<usize>> = Vec::new();
    for r in all {
        match out.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

/// One line of `body` around byte `hit`: from a word start a little before it, whitespace collapsed, emphasis and
/// code marks dropped, `…` where it was cut.
fn snippet(body: &str, hit: usize) -> String {
    let mut start = body[..hit]
        .char_indices()
        .rev()
        .nth(SNIPPET_LEAD - 1)
        .map_or(0, |(i, _)| i);
    if start > 0
        && let Some((i, c)) = body[start..hit]
            .char_indices()
            .find(|(_, c)| c.is_whitespace())
    {
        start += i + c.len_utf8();
    }
    let text = body[start..].replace("**", "").replace('`', "");
    let mut words = text.split_whitespace();
    let budget = SNIPPET_LEN - usize::from(start > 0) - 1;
    let mut out = String::new();
    let mut cut = false;
    for word in words.by_ref() {
        let sep = usize::from(!out.is_empty());
        if out.chars().count() + sep + word.chars().count() > budget {
            let room = budget.saturating_sub(out.chars().count() + sep);
            if room > 0 {
                out.push_str(&" ".repeat(sep));
                out.extend(word.chars().take(room));
            }
            cut = true;
            break;
        }
        out.push_str(&" ".repeat(sep));
        out.push_str(word);
    }
    format!(
        "{}{out}{}",
        if start > 0 { "…" } else { "" },
        if cut { "…" } else { "" }
    )
}

#[cfg(test)]
mod tests {
    use super::{query_terms, snippet};

    fn find_ci(hay: &str, needle: &str) -> Option<usize> {
        super::find_all_ci(hay, needle).first().map(|r| r.start)
    }

    #[test]
    fn terms() {
        assert_eq!(query_terms("  foo   bar "), ["foo", "bar"]);
        assert_eq!(query_terms("a \"b c\" d"), ["a", "b c", "d"]);
        assert_eq!(query_terms("x \"open phrase"), ["x", "open phrase"]);
        assert_eq!(query_terms("\"\" \" \""), Vec::<String>::new());
        assert_eq!(query_terms("say\"hi\"now"), ["say", "hi", "now"]);
        assert_eq!(query_terms("Foo foo FOO bar"), ["Foo", "bar"]);
        let many = (0..100)
            .map(|n| format!("w{n}"))
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(query_terms(&many).len(), super::MAX_TERMS);
        assert_eq!(
            query_terms(&"é".repeat(1000))[0].chars().count(),
            super::MAX_TERM_CHARS
        );
    }

    #[test]
    fn finds_ignoring_case() {
        assert_eq!(find_ci("Hello ZEBRA", "zebra"), Some(6));
        assert_eq!(find_ci("Ünïcode ÉCOLE", "école"), Some(10));
        assert_eq!(find_ci("abc", "abcd"), None);
    }

    #[test]
    fn snippets() {
        // The snippet reads from where the match starts.
        let t = |body: &str, s: &str| find_ci(body, s).expect("the word is there");
        let short = "short **zebra** `text`";
        assert_eq!(snippet(short, t(short, "zebra")), "short zebra text");
        let long = format!("{}zebra{}", "word ".repeat(20), " tail".repeat(40));
        let s = snippet(&long, t(&long, "ZEBRA"));
        assert!(s.starts_with("…word"), "{s}");
        assert!(s.ends_with('…'), "{s}");
        assert_eq!(s.chars().count(), 120, "{s}");
        // Multibyte text cuts between characters.
        let wide = format!("{}é zebra", "é".repeat(200));
        let s = snippet(&wide, t(&wide, "zebra"));
        assert!(s.contains("zebra"), "{s}");
    }
}
