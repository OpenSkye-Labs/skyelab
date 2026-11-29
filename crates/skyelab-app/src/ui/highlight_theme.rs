//! Code colors: a theme's `highlight` object (its `syntax` names, `keyword`, `string`, ...) as styles. The default
//! for each mode is `code_colors.json`, gpui-component's default code colors (NOTICE.md).

use anyhow::Context as _;
use gpui::{FontStyle, FontWeight, HighlightStyle, Hsla};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

/// The highlight names a theme may color (the names gpui-component's themes define).
pub(crate) const NAMES: [&str; 41] = [
    "attribute",
    "boolean",
    "comment",
    "comment.doc",
    "constant",
    "constructor",
    "embedded",
    "emphasis",
    "emphasis.strong",
    "enum",
    "function",
    "hint",
    "keyword",
    "label",
    "link_text",
    "link_uri",
    "number",
    "operator",
    "predictive",
    "preproc",
    "primary",
    "property",
    "punctuation",
    "punctuation.bracket",
    "punctuation.delimiter",
    "punctuation.list_marker",
    "punctuation.special",
    "string",
    "string.escape",
    "string.regex",
    "string.special",
    "string.special.symbol",
    "tag",
    "tag.doctype",
    "text.code.span",
    "text.literal",
    "title",
    "type",
    "variable",
    "variable.special",
    "variant",
];

static DEFAULTS: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("code_colors.json")).expect("code_colors.json is JSON")
});

#[derive(Debug, Clone, PartialEq)]
pub struct HighlightTheme {
    pub name: String,
    pub dark: bool,
    styles: HashMap<&'static str, HighlightStyle>,
    /// The code editor's caret line fill (`editor.active_line.background`).
    pub active_line: Option<Hsla>,
}

impl HighlightTheme {
    /// `highlight` is a theme file's `highlight` object; names outside [`NAMES`] are ignored.
    pub fn from_json(name: &str, dark: bool, highlight: &Value) -> anyhow::Result<Self> {
        let mut styles = HashMap::new();
        let syntax = highlight["syntax"]
            .as_object()
            .context("no syntax colors")?;
        for (key, entry) in syntax {
            let Some(name) = NAMES.iter().find(|n| **n == key) else {
                continue;
            };
            if entry.is_null() {
                continue;
            }
            styles.insert(
                *name,
                style(entry).with_context(|| format!("syntax {key}"))?,
            );
        }
        let active_line = match highlight.get("editor.active_line.background") {
            Some(c) if !c.is_null() => Some(
                serde_json::from_value::<Hsla>(c.clone())
                    .context("editor.active_line.background")?,
            ),
            _ => None,
        };
        Ok(Self {
            name: name.to_owned(),
            dark,
            styles,
            active_line,
        })
    }

    /// The default code colors of a mode.
    #[cfg(test)]
    pub fn default(dark: bool) -> std::sync::Arc<Self> {
        use std::sync::Arc;
        static THEMES: LazyLock<[Arc<HighlightTheme>; 2]> = LazyLock::new(|| {
            [false, true].map(|dark| {
                let json = HighlightTheme::default_json(dark);
                let name = if dark {
                    "Default Dark"
                } else {
                    "Default Light"
                };
                Arc::new(
                    HighlightTheme::from_json(name, dark, json)
                        .expect("code_colors.json parses (markdown_code_test)"),
                )
            })
        });
        THEMES[usize::from(dark)].clone()
    }

    /// The default `highlight` object of a mode, as the theme files would spell it.
    pub fn default_json(dark: bool) -> &'static Value {
        &DEFAULTS[if dark { "dark" } else { "light" }]
    }

    /// The style for `name`; a dotted name the theme doesn't color falls back to its first part
    /// (`keyword.control` to `keyword`).
    pub fn style(&self, name: &str) -> Option<HighlightStyle> {
        self.styles.get(name).copied().or_else(|| {
            let (prefix, _) = name.split_once('.')?;
            self.style(prefix)
        })
    }
}

fn style(entry: &Value) -> anyhow::Result<HighlightStyle> {
    let color = match entry.get("color") {
        Some(c) if !c.is_null() => Some(serde_json::from_value::<Hsla>(c.clone())?),
        _ => None,
    };
    let font_style = match entry.get("font_style").and_then(Value::as_str) {
        Some("italic") => Some(FontStyle::Italic),
        // gpui has no underline style; gpui-component draws it as normal too.
        Some("normal" | "underline") => Some(FontStyle::Normal),
        Some(other) => anyhow::bail!("font_style {other:?}"),
        None => None,
    };
    let font_weight = match entry.get("font_weight") {
        Some(w) if !w.is_null() => match w.as_u64() {
            Some(n @ 100..=900) if n % 100 == 0 => Some(FontWeight(n as f32)),
            _ => anyhow::bail!("font_weight {w} is not 100, 200, ... 900"),
        },
        _ => None,
    };
    Ok(HighlightStyle {
        color,
        font_style,
        font_weight,
        ..Default::default()
    })
}
