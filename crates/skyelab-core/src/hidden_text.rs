//! Characters that hide or reorder text when drawn raw (#129): bidi controls, zero-width and other invisible format
//! characters. [`reveal`] draws them as visible tokens (`⟪RLO⟫`); [`invisible`] is the wider set that keeps an input
//! away from any automatic allow.

use serde_json::Value;
use std::borrow::Cow;

/// A character that, drawn raw, hides or reorders text around it: zero-width, direction and tag marks, variation
/// selectors and line separators. An input holding one is never allowed without the user reading it.
pub fn invisible(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{2028}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{E0000}'..='\u{E01EF}'
    )
}

/// The token [`reveal`] draws for `c`, or `None` when `c` is drawn as it is. Joiners (U+200C, U+200D) and variation
/// selectors are left out: emoji and Persian or Indic words need them, and they reorder nothing.
fn token(c: char) -> Option<Cow<'static, str>> {
    let name = match c {
        '\u{202A}' => "LRE",
        '\u{202B}' => "RLE",
        '\u{202C}' => "PDF",
        '\u{202D}' => "LRO",
        '\u{202E}' => "RLO",
        '\u{2066}' => "LRI",
        '\u{2067}' => "RLI",
        '\u{2068}' => "FSI",
        '\u{2069}' => "PDI",
        '\u{200E}' => "LRM",
        '\u{200F}' => "RLM",
        '\u{061C}' => "ALM",
        '\u{200B}' => "ZWSP",
        '\u{00AD}'
        | '\u{180E}'
        | '\u{2028}'
        | '\u{2029}'
        | '\u{2060}'..='\u{2064}'
        | '\u{206A}'..='\u{206F}'
        | '\u{FEFF}'
        | '\u{FFF9}'..='\u{FFFB}'
        | '\u{E0000}'..='\u{E007F}' => {
            return Some(format!("⟪U+{:04X}⟫", c as u32).into());
        }
        _ => return None,
    };
    Some(format!("⟪{name}⟫").into())
}

/// `s` with every hidden bidi or invisible format character drawn as a token, e.g. `abc⟪RLO⟫def`. Borrowed when there
/// is none. Char by char, so `reveal(a + b) == reveal(a) + reveal(b)` (a streamed reply stays a prefix of itself).
pub fn reveal(s: &str) -> Cow<'_, str> {
    if !s.chars().any(|c| token(c).is_some()) {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len() + 16);
    for c in s.chars() {
        match token(c) {
            Some(t) => out.push_str(&t),
            None => out.push(c),
        }
    }
    Cow::Owned(out)
}

/// Whether [`reveal`] would change `s`.
pub fn has_hidden(s: &str) -> bool {
    s.chars().any(|c| token(c).is_some())
}

/// Whether any string in `v` (keys and values, at any depth) holds an [`invisible`] character.
pub fn json_has_invisible(v: &Value) -> bool {
    match v {
        Value::String(s) => s.chars().any(invisible),
        Value::Array(a) => a.iter().any(json_has_invisible),
        Value::Object(o) => o
            .iter()
            .any(|(k, v)| k.chars().any(invisible) || json_has_invisible(v)),
        _ => false,
    }
}
