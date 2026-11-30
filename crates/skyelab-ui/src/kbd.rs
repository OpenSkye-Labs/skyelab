//! T3's key cap (`ui/kbd.tsx`): 20 px tall, `px-1`, radius 4, 12 px muted text on a 7% foreground fill. The text is
//! the platform's spelling of the keystroke (⌘K on macOS, Ctrl+K elsewhere).

use super::{META, RADIUS_SM};
use crate::ActiveTheme as _;
use gpui::{
    Action, App, IntoElement, KeyContext, Keystroke, ParentElement as _, RenderOnce, SharedString,
    Styled as _, Window, div, prelude::*, px,
};

#[derive(IntoElement, Clone)]
pub struct Kbd {
    stroke: Keystroke,
    /// Plain text, no cap: inside a menu row or a button, where the row is the box.
    bare: bool,
    /// Words instead of the platform's symbol (T3's palette footer reads "Enter", not ↩).
    text: Option<SharedString>,
    /// Foreground text on an 8% fill: T3's palette footer caps.
    strong: bool,
}

impl Kbd {
    pub fn new(stroke: Keystroke) -> Self {
        Self {
            stroke,
            bare: false,
            text: None,
            strong: false,
        }
    }

    /// The key of the highest-precedence binding for `action` in `context` (`None`: anywhere); a chord shows its
    /// first stroke.
    pub fn for_action(action: &dyn Action, context: Option<&str>, window: &Window) -> Option<Self> {
        let binding = match context.and_then(|c| KeyContext::parse(c).ok()) {
            Some(context) => {
                window.highest_precedence_binding_for_action_in_context(action, context)
            }
            None => window.highest_precedence_binding_for_action(action),
        }?;
        Self::from_binding(&binding)
    }

    /// Like [`Self::for_action`], resolved where `focus` is.
    pub fn for_action_in(
        action: &dyn Action,
        focus: &gpui::FocusHandle,
        window: &Window,
    ) -> Option<Self> {
        Self::from_binding(&window.highest_precedence_binding_for_action_in(action, focus)?)
    }

    fn from_binding(binding: &gpui::KeyBinding) -> Option<Self> {
        let key = binding.keystrokes().first()?;
        Some(Self::new(Keystroke {
            modifiers: *key.modifiers(),
            key: key.key().into(),
            key_char: None,
        }))
    }

    pub fn with_label(mut self, text: impl Into<SharedString>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn bare(mut self) -> Self {
        self.bare = true;
        self
    }

    /// Foreground text on an 8% fill, as in T3's palette footer.
    pub fn strong(mut self) -> Self {
        self.strong = true;
        self
    }

    /// The keystroke as the platform writes it (see [`format_on`]).
    pub fn label(&self) -> SharedString {
        if let Some(text) = &self.text {
            return text.clone();
        }
        format_on(&self.stroke, cfg!(target_os = "macos")).into()
    }
}

/// A keystroke as macOS (`⌃⌥⇧⌘K`, Apple's order) or Windows and Linux (`Ctrl+Alt+Shift+Win+K`) write it. Escape is
/// "Esc" on both: macOS's ⎋ reads as a refresh arrow at 12 px, and T3 writes "Esc".
pub(super) fn format_on(key: &Keystroke, mac: bool) -> String {
    let m = &key.modifiers;
    let mods = [
        (m.control, "⌃", "Ctrl"),
        (m.alt, "⌥", "Alt"),
        (m.shift, "⇧", "Shift"),
        (m.platform, "⌘", "Win"),
    ];
    let mut parts: Vec<String> = mods
        .iter()
        .filter(|(on, ..)| *on)
        .map(|&(_, mac_name, name)| if mac { mac_name } else { name }.to_owned())
        .collect();
    let named = match key.key.as_str() {
        "ctrl" => Some(("⌃", "Ctrl")),
        "alt" => Some(("⌥", "Alt")),
        "shift" => Some(("⇧", "Shift")),
        "cmd" => Some(("⌘", "Win")),
        "backspace" => Some(("⌫", "Backspace")),
        // macOS writes Forward Delete as ⌦; the old kit wrote ⌫, kept.
        "delete" => Some(("⌫", "Delete")),
        "escape" => Some(("Esc", "Esc")),
        "enter" => Some(("⏎", "Enter")),
        "pagedown" => Some(("Page Down", "Page Down")),
        "pageup" => Some(("Page Up", "Page Up")),
        "left" => Some(("←", "Left")),
        "right" => Some(("→", "Right")),
        "up" => Some(("↑", "Up")),
        "down" => Some(("↓", "Down")),
        _ => None,
    };
    parts.push(match named {
        Some((mac_name, name)) => if mac { mac_name } else { name }.to_owned(),
        None => capitalized(&key.key),
    });
    parts.join(if mac { "" } else { "+" })
}

/// One-byte keys upper-cased whole (`k` → `K`), longer names on their first letter (`space` → `Space`, `f12` → `F12`).
fn capitalized(key: &str) -> String {
    if key.len() == 1 {
        return key.to_uppercase();
    }
    let mut chars = key.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

impl RenderOnce for Kbd {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let label = self.label();
        let el = div()
            // The selector the old kit's key cap recorded, kept for tests that look a drawn hint up.
            .debug_selector(|| format!("kbd:{}", self.stroke.unparse(cx.platform_info().os)))
            .flex_shrink_0()
            .text_size(META)
            .text_color(if self.strong {
                theme.foreground
            } else {
                theme.muted_foreground
            })
            .line_height(gpui::relative(1.));
        if self.bare {
            return el.child(label);
        }
        el.flex()
            .items_center()
            .justify_center()
            .h(px(20.))
            .min_w(px(20.))
            .px(px(4.))
            .rounded(RADIUS_SM)
            .bg(theme
                .foreground
                .opacity(if self.strong { 0.08 } else { 0.07 }))
            .child(label)
    }
}

/// A shortcut written in macOS glyphs (`"⌘⇧↩"`), spelled for this platform: unchanged on macOS, `Ctrl+Shift+Enter`
/// elsewhere. For tooltips and hints that name a key in running text.
pub fn keys(mac: &str) -> String {
    keys_on(mac, cfg!(target_os = "macos"))
}

fn keys_on(mac: &str, is_mac: bool) -> String {
    if is_mac {
        return mac.to_owned();
    }
    mac.chars()
        .map(|c| match c {
            '⌘' | '⌃' => "Ctrl".to_owned(),
            '⇧' => "Shift".to_owned(),
            '⌥' => "Alt".to_owned(),
            '↩' => "Enter".to_owned(),
            c => c.to_string(),
        })
        .collect::<Vec<_>>()
        .join("+")
}

#[cfg(test)]
#[test]
fn keys_are_spelled_per_platform() {
    assert_eq!(keys_on("⌘⇧↩", true), "⌘⇧↩");
    assert_eq!(keys_on("⌘⇧↩", false), "Ctrl+Shift+Enter");
    assert_eq!(keys_on("⌘.", false), "Ctrl+.");
    assert_eq!(keys_on("⌘N", false), "Ctrl+N");
}
