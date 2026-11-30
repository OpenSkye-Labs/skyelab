//! Characters that hide or reorder text when drawn raw (#129): bidi controls, zero-width and other invisible format
//! characters. [`reveal`] draws the [`hidden`] ones as visible tokens (`⟪RLO⟫`), and an input holding one is never
//! answered by a saved rule or a wide allow. [`invisible`] is a wider set (joiners and variation selectors too) that
//! only decides when an approval card shows its input as escaped JSON.

use serde_json::Value;
use std::borrow::Cow;

/// A character that, drawn raw, can hide or reorder text around it: zero-width, direction and tag marks, variation
/// selectors and line separators. An approval card with one in its input shows the input as escaped JSON.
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

/// [`reveal`] for markdown source: also a character reference that decodes to a hidden character (`&#x202E;`,
/// `&#8238;`, `&rlm;`) becomes its token, since the parser would turn it into the raw character.
pub fn reveal_markdown(s: &str) -> Cow<'_, str> {
    let revealed = reveal(s);
    if !revealed.contains('&') {
        return revealed;
    }
    let mut out = String::with_capacity(revealed.len());
    let mut rest = &*revealed;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        match entity(rest) {
            Some((c, len)) if hidden(c) => {
                out.push_str(&reveal(&c.to_string()));
                rest = &rest[len..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    if out == *revealed {
        revealed
    } else {
        Cow::Owned(out)
    }
}

/// The character a reference at the start of `s` (which starts with `&`) decodes to and the reference's length, for
/// the references that can decode to a [`hidden`] character: any number (as HTML, the `;` may be missing) and the
/// HTML5 names of the hidden ones. Reads at most a few dozen bytes, so a reply full of `&` stays linear.
fn entity(s: &str) -> Option<(char, usize)> {
    let b = s.as_bytes();
    if b.get(1) == Some(&b'#') {
        let (radix, start) = match b.get(2) {
            Some(b'x' | b'X') => (16, 3),
            _ => (10, 2),
        };
        let digits = b[start..]
            .iter()
            .take(64)
            .take_while(|c| c.is_ascii_digit() || (radix == 16 && c.is_ascii_hexdigit()))
            .count();
        let number = s[start..start + digits].trim_start_matches('0');
        if digits == 0 || number.len() > 8 {
            return None; // too long: the parsers decode it to U+FFFD
        }
        let c = char::from_u32(u32::from_str_radix(number, radix).unwrap_or(0))?;
        let end = start + digits;
        return Some((c, end + usize::from(b.get(end) == Some(&b';'))));
    }
    let name_len = b[1..]
        .iter()
        .take(32)
        .take_while(|c| c.is_ascii_alphanumeric())
        .count();
    let name = &s[1..1 + name_len];
    let semi = b.get(1 + name_len) == Some(&b';');
    let c = match name {
        "ZeroWidthSpace"
        | "NegativeVeryThinSpace"
        | "NegativeThinSpace"
        | "NegativeMediumSpace"
        | "NegativeThickSpace" => '\u{200B}',
        "NoBreak" => '\u{2060}',
        "af" | "ApplyFunction" => '\u{2061}',
        "it" | "InvisibleTimes" => '\u{2062}',
        "ic" | "InvisibleComma" => '\u{2063}',
        "lrm" => '\u{200E}',
        "rlm" => '\u{200F}',
        "shy" => '\u{00AD}',
        _ => return None,
    };
    // HTML also takes `&shy` without its `;` (a legacy name).
    (semi || name == "shy").then_some((c, 1 + name_len + usize::from(semi)))
}

/// Whether [`reveal`] draws `c` as a token: the characters that hide or reorder text and are never part of ordinary
/// words or emoji.
pub fn hidden(c: char) -> bool {
    token(c).is_some()
}

/// Whether [`reveal`] would change `s`.
pub fn has_hidden(s: &str) -> bool {
    s.chars().any(hidden)
}

/// Whether any string in `v` (keys and values, at any depth) holds a [`hidden`] character.
pub fn json_has_hidden(v: &Value) -> bool {
    match v {
        Value::String(s) => s.chars().any(hidden),
        Value::Array(a) => a.iter().any(json_has_hidden),
        Value::Object(o) => o
            .iter()
            .any(|(k, v)| k.chars().any(hidden) || json_has_hidden(v)),
        _ => false,
    }
}
