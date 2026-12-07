//! What a code block's header names it by (#333, T3's fence-title convention).

use super::Code;

impl Code {
    /// The file name the fence gives: a `title=`, `file=` or `filename=` attribute in its meta (quoted or bare), else
    /// the first meta word that looks like a file name (` ```rust src/main.rs `).
    pub fn title(&self) -> Option<&str> {
        let meta = self.meta.as_deref()?;
        attribute(meta).or_else(|| meta.split_whitespace().find(|w| file_name(w).is_some()))
    }

    /// The header's label: the title, else the language, else "text".
    pub fn label(&self) -> &str {
        self.title()
            .or(self.lang.as_deref().filter(|l| !l.is_empty()))
            .unwrap_or("text")
    }
}

fn attribute(meta: &str) -> Option<&str> {
    meta.split_whitespace().find_map(|word| {
        let (key, _) = word.split_once('=')?;
        if !["title", "file", "filename"]
            .iter()
            .any(|k| k.eq_ignore_ascii_case(key))
        {
            return None;
        }
        // The value starts in the word but a quoted one may run past it, so read it from the meta.
        let start = word.as_ptr() as usize - meta.as_ptr() as usize + key.len() + 1;
        let value = &meta[start..];
        let quoted = value
            .chars()
            .next()
            .filter(|q| matches!(q, '"' | '\''))
            .and_then(|q| value[1..].split_once(q))
            .map(|(v, _)| v);
        match quoted {
            Some(v) => (!v.is_empty()).then_some(v),
            // A bare value runs to the next space; `title=` followed by a space names nothing.
            None => value
                .split(char::is_whitespace)
                .next()
                .filter(|v| !v.is_empty()),
        }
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
