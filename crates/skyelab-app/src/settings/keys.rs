//! Settings → Keybindings (T3's Keybindings page): every SkyeLab action with the keys that run it now,
//! searchable, and the button that opens keybindings.toml. Editing happens in the file; this page reads it back.

pub(super) use super::keys_areas::{Area, area};
use super::{Settings, SettingsEvent, widgets};
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::{Button, Kbd, TextField};
use crate::ui::{h_flex, v_flex};
use gpui::{AnyElement, App, AsKeystroke as _, Context, Keystroke, SharedString, div, prelude::*};

/// One action's row.
pub(super) struct KeyRow {
    name: SharedString,
    pub(super) id: SharedString,
    /// Where it works; the page lists rows under their area's heading (#254).
    pub(super) area: Area,
    pub(super) binds: Vec<Bind>,
    /// Name, id, keys and contexts, lowercased: what the search matches.
    haystack: String,
}

pub(super) struct Bind {
    keys: Vec<Keystroke>,
    pub(super) context: SharedString,
    pub(super) custom: bool,
}

/// Every listed action and its bindings, highest precedence first.
pub(super) fn rows(cx: &App) -> Vec<KeyRow> {
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    let mut rows: Vec<KeyRow> = cx
        .all_action_names()
        .iter()
        .filter(|n| crate::palette::listed(n))
        .filter_map(|&name| {
            let action = cx.build_action(name, None).ok()?;
            let binds: Vec<Bind> = keymap
                .bindings_for_action(action.as_ref())
                .rev()
                .map(|b| Bind {
                    keys: b
                        .keystrokes()
                        .iter()
                        .map(|k| k.as_keystroke().clone())
                        .collect(),
                    context: b
                        .predicate()
                        .map(|p| p.to_string())
                        .unwrap_or_default()
                        .into(),
                    custom: b.meta() == Some(crate::keymap::CUSTOM),
                })
                .collect();
            let label = crate::palette::humanize(name);
            let mut haystack = format!("{label} {name}");
            for b in &binds {
                for k in &b.keys {
                    haystack.push(' ');
                    haystack.push_str(&k.unparse(cx.platform_info().os));
                }
                haystack.push(' ');
                haystack.push_str(&b.context);
                haystack.push(' ');
                haystack.push_str(&context_words(&b.context)); // the words the row shows ("voice input")
            }
            Some(KeyRow {
                name: label.into(),
                id: name.into(),
                // An action the table misses (its test names it) still lists, last.
                area: area(name).unwrap_or(Area::App),
                binds,
                haystack: haystack.to_lowercase(),
            })
        })
        .collect();
    // By area, then bound commands first (#254): A–Z alone opened the page on a wall of unbound ones.
    rows.sort_by(|a, b| {
        (a.area, a.binds.is_empty(), &a.name).cmp(&(b.area, b.binds.is_empty(), &b.name))
    });
    rows
}

impl KeyRow {
    #[cfg(test)]
    pub(super) fn name(&self) -> &str {
        &self.name
    }
}

/// A binding's context as the page says it, a place: "ComposerDictation > SkyeTextInput" → "in voice input" (the
/// innermost place that isn't a plain text field). Any other predicate (`!`, `&&`, `==`) stays as written.
pub(super) fn context_words(context: &str) -> String {
    let parts: Vec<&str> = context.split(" > ").map(str::trim).collect();
    let plain = |p: &&str| !p.is_empty() && p.chars().all(char::is_alphanumeric);
    if !parts.iter().all(plain) {
        return format!("when {context}");
    }
    let place = parts
        .iter()
        .rev()
        .find(|p| **p != "SkyeTextInput")
        .or(parts.last())
        .copied()
        .unwrap_or(context);
    format!("in {}", place_name(place))
}

/// A key context's name in words: the table, else its CamelCase split, lowercase, without the kit's "Skye".
fn place_name(context: &str) -> String {
    const NAMES: &[(&str, &str)] = &[
        ("ComposerDictation", "voice input"),
        ("ComposerPrompt", "the prompt"),
        ("ComposerMenu", "the composer menu"),
        ("Composer", "the composer"),
        ("ModelPicker", "the model picker"),
        ("SkyeTextInput", "a text field"),
        ("SkyePalette", "the command palette"),
        ("SkyeDiff", "a diff"),
        ("SkyeDialog", "a dialog"),
        ("Thread", "a thread"),
    ];
    if let Some((_, name)) = NAMES.iter().find(|(c, _)| *c == context) {
        return (*name).to_owned();
    }
    let short = context
        .strip_prefix("Skye")
        .filter(|s| !s.is_empty())
        .unwrap_or(context);
    crate::palette::humanize(short).to_lowercase()
}

/// Whether every word of `query` is in the row.
fn matches(row: &KeyRow, query: &str) -> bool {
    query
        .to_lowercase()
        .split_whitespace()
        .all(|w| row.haystack.contains(w))
}

impl Settings {
    /// Re-reads the keymap and the search; called when either changes, never from render.
    pub(super) fn refresh_keys(&mut self, cx: &mut Context<Self>) {
        let query = self.keys_search.read(cx).value().to_string();
        self.keys = rows(cx)
            .into_iter()
            .filter(|r| matches(r, &query))
            .collect();
        cx.notify();
    }

    fn open_keys_file(&mut self, cx: &mut Context<Self>) {
        match skyelab_core::keymap::default_path() {
            Some(path) => cx.emit(SettingsEvent::OpenKeysFile { path }),
            None => {
                self.error = Some("no config directory on this OS".into());
                cx.notify();
            }
        }
    }

    pub(super) fn render_keys(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let toolbar = widgets::row(true, cx)
            .flex_wrap()
            .child(
                div().flex_1().min_w(gpui::px(200.)).child(
                    TextField::new(&self.keys_search)
                        .small()
                        .cleanable(true)
                        .accessibility_label("Filter shortcuts"),
                ),
            )
            .child(
                Button::new("open-keys-file")
                    .outline()
                    .small()
                    .label("Open keybindings file")
                    .on_click(cx.listener(|this, _, _, cx| this.open_keys_file(cx))),
            );
        let problems: Vec<AnyElement> = cx
            .try_global::<crate::keymap::Keymap>()
            .map(|k| k.problems.iter().map(|p| p.to_string()).collect::<Vec<_>>())
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .map(|(i, p)| {
                widgets::row(i == 0, cx)
                    .text_color(ui::ink(cx.theme(), cx.theme().danger))
                    .child(format!("keybindings.toml {p}"))
                    .into_any_element()
            })
            .collect();
        let theme = cx.theme();
        let rows: Vec<(Area, AnyElement)> = self
            .keys
            .iter()
            .enumerate()
            .map(|(i, row)| {
                let first = i == 0 || self.keys[i - 1].area != row.area;
                let keys = if row.binds.is_empty() {
                    div()
                        .text_size(ui::META)
                        .text_color(muted)
                        .child("Unbound")
                        .into_any_element()
                } else {
                    v_flex()
                        .items_end()
                        .gap_1()
                        .children(row.binds.iter().enumerate().map(|(i, b)| {
                            h_flex()
                                .gap_1()
                                .when(b.custom, |el| {
                                    el.child(
                                        div()
                                            .px_1()
                                            .rounded(ui::RADIUS_SM)
                                            .bg(theme.primary.opacity(0.12))
                                            .text_size(ui::META)
                                            .text_color(ui::ink(theme, theme.primary))
                                            .child("Custom"),
                                    )
                                })
                                // Where the key works, as words: a raw context name read like another key. The
                                // raw one (what keybindings.toml takes) shows on hover.
                                // No context (a global key such as ⌘Q) works everywhere, as Workspace does.
                                .when(!matches!(b.context.as_ref(), "" | "Workspace"), |el| {
                                    let key = format!("key-context:{}:{i}", row.id);
                                    el.child(
                                        div()
                                            .id(SharedString::from(key.clone()))
                                            .debug_selector(move || key)
                                            .text_size(ui::META)
                                            .text_color(muted)
                                            .tooltip(ui::Tooltip::text(format!(
                                                "context = \"{}\"",
                                                b.context
                                            )))
                                            .child(context_words(&b.context)),
                                    )
                                })
                                .children(b.keys.iter().map(|k| Kbd::new(k.clone())))
                        }))
                        .into_any_element()
                };
                let el = widgets::row(first, cx)
                    .justify_between()
                    // The raw action ID (what keybindings.toml takes) on hover, not under every label (#262).
                    .child({
                        let key = format!("key-name:{}", row.id);
                        div()
                            .id(SharedString::from(key.clone()))
                            .debug_selector(move || key)
                            .min_w_0()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .aria_description(row.id.clone())
                            .tooltip(ui::Tooltip::text(row.id.clone()))
                            .child(row.name.clone())
                    })
                    .child(keys)
                    .into_any_element();
                (row.area, el)
            })
            .collect();
        // One heading and card per area that has rows, in the table's order (rows are sorted by area).
        let mut areas: Vec<AnyElement> = Vec::new();
        let mut rows = rows.into_iter().peekable();
        while let Some((area, el)) = rows.next() {
            let mut group = vec![el];
            while let Some((_, el)) = rows.next_if(|(a, _)| *a == area) {
                group.push(el);
            }
            let key = format!("keys-area-{}", area.title());
            areas.push(
                v_flex()
                    .gap_3()
                    // A subsection title, a step below the page's own heading.
                    .child(
                        ui::subsection_title(area.title(), cx.theme()).debug_selector(move || key),
                    )
                    .child(ui::group(cx.theme()).children(group))
                    .into_any_element(),
            );
        }
        let empty = areas.is_empty().then(|| {
            widgets::row(true, cx)
                .justify_center()
                .py_8()
                .text_color(muted)
                .child("No shortcuts match your search.")
                .into_any_element()
        });
        v_flex()
            .gap_4()
            .child(widgets::section(
                "Keyboard shortcuts",
                "Rules in keybindings.toml go on top of these defaults and win. Saved changes apply at once.",
                [toolbar.into_any_element()],
                cx,
            ))
            .when(!problems.is_empty(), |el| {
                el.child(widgets::section("Problems in your file", "", problems, cx))
            })
            .children(areas)
            .children(empty.map(|e| ui::group(cx.theme()).child(e)))
            .into_any_element()
    }
}
