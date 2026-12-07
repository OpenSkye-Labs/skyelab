//! What a code block's header names it by (#333, T3's fence-title convention).

use super::Code;

impl Code {
    /// The file name the fence gives: a `title=`, `file=` or `filename=` attribute in its meta (quoted or bare), else
    /// the first meta word that looks like a file name (` ```rust src/main.rs `).
    pub fn title(&self) -> Option<&str> {
        let meta = self.meta.as_deref()?;
        attribute(meta).or_else(|| words(meta).find(|w| file_name(w).is_some()))
    }

    /// The header's label: the title, else the language, else "text".
    pub fn label(&self) -> &str {
        self.title()
            .or(self.lang.as_deref().filter(|l| !l.is_empty()))
            .unwrap_or("text")
    }
}

fn attribute(meta: &str) -> Option<&str> {
    words(meta).find_map(|word| {
        let (key, value) = word.split_once('=')?;
        if !["title", "file", "filename"]
            .iter()
            .any(|k| k.eq_ignore_ascii_case(key))
        {
            return None;
        }
        let value = match value.chars().next() {
            Some(q @ ('"' | '\'')) => value[1..].strip_suffix(q).unwrap_or(&value[1..]),
            _ => value,
        };
        (!value.is_empty()).then_some(value)
    })
}

/// The meta's words, a quoted run (`caption="see title=x.rs"`) staying inside its word so its contents are never read
/// as attributes of their own.
fn words(meta: &str) -> impl Iterator<Item = &str> {
    let mut rest = meta;
    std::iter::from_fn(move || {
        rest = rest.trim_start();
        if rest.is_empty() {
            return None;
        }
        let mut quote = None;
        let end = rest
            .char_indices()
            .find(|&(_, c)| match quote {
                Some(q) => {
                    if c == q {
                        quote = None;
                    }
                    false
                }
                None if c == '"' || c == '\'' => {
                    quote = Some(c);
                    false
                }
                None => c.is_whitespace(),
            })
            .map_or(rest.len(), |(i, _)| i);
        let (word, tail) = rest.split_at(end);
        rest = tail;
        Some(word)
    })
}

/// A word like `src/main.rs`: starts with a letter, digit, `_` or `@`, holds only those and `./-`, and ends in an
/// extension.
fn file_name(word: &str) -> Option<()> {
    let word_char = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '@';
    let first = word.chars().next()?;
    let (_, ext) = word.rsplit_once('.')?;
    (word_char(first)
        && word.chars().all(|c| word_char(c) || "./-".contains(c))
        && !ext.is_empty()
        && ext.chars().all(|c| c.is_ascii_alphanumeric()))
    .then_some(())
}
