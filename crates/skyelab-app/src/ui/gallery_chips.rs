//! The gallery's text area with inline tokens: an `@word` typed and followed by a space becomes a chip, as in the
//! composer. Read-only, an image paste and the program's edits can be tried on it, and it keeps its text and undo
//! history when the gallery is closed and opened again (the composer's move to another window).

use crate::ui::text_tokens::TokenError;
use crate::ui::{ActiveTheme as _, h_flex, v_flex};
use crate::ui::{
    Button, Icon, SkyeIcon, Switch, TextContent, TextField, TextInput, TextInputEvent, Token,
    TokenContext,
};
use gpui::{
    App, AppContext as _, ClipboardEntry, Context, Entity, FontWeight, Global, IntoElement,
    ParentElement as _, SharedString, Styled as _, Subscription, Window, div, prelude::*, px,
};
use std::ops::Range;

const MAX_CHIPS: usize = 64;

/// The sample's field while no gallery window holds it: the next one to open takes it.
struct Kept(Entity<TextInput>);
impl Global for Kept {}

pub(super) struct Chips {
    pub input: Entity<TextInput>,
    pub read_only: bool,
    pub note: Option<SharedString>,
    _sub: Subscription,
    _release: Subscription,
}

/// The `@word`s in `text` that a space or line break ends.
fn mentions(text: &str) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices() {
        match (c.is_whitespace(), start) {
            (false, None) => start = Some(i),
            (true, Some(s)) => {
                if text[s..i].len() > 1 && text[s..].starts_with('@') {
                    out.push(s..i);
                }
                start = None;
            }
            _ => {}
        }
    }
    out
}

/// Keeps the field's chips and adds one for each finished mention the selection isn't inside.
fn sync(input: &Entity<TextInput>, cx: &mut App) {
    let (content, selection) = {
        let i = input.read(cx);
        (i.content(), i.selected_range())
    };
    let text = content.text().clone();
    let inside = |r: &Range<usize>| {
        [selection.start, selection.end]
            .iter()
            .any(|&at| r.start < at && at < r.end)
    };
    let held = content
        .tokens()
        .iter()
        .map(|s| (s.range(), s.token().clone()));
    // shortcut: a debug sample, so at most MAX_CHIPS new chips a change (each add clones the content); the
    // composer's own sync (6c-2) is the one that must scale.
    let found = mentions(&text)
        .into_iter()
        .filter(|r| !inside(r))
        .take(MAX_CHIPS)
        .map(|r| {
            let word = &text[r.clone()];
            (
                r.clone(),
                Token::new(word.to_owned()).with_label(word[1..].to_owned()),
            )
        });
    let mut next = TextContent::new(text.clone());
    for (range, token) in held.chain(found) {
        // A mention a held chip already covers is refused as overlapping: the held one stays.
        next = next.clone().with_token(range, token).unwrap_or(next);
    }
    match input.update(cx, |i, cx| i.set_tokens(next, cx)) {
        // Mid-composition: the change after it tries again.
        Ok(()) | Err(TokenError::CompositionActive) => {}
        Err(e) => debug_assert!(false, "the field's own text and tokens were refused: {e:?}"),
    }
}

impl Chips {
    pub fn new(window: &mut Window, cx: &mut Context<super::UiGallery>) -> Self {
        let kept = cx.has_global::<Kept>().then(|| cx.remove_global::<Kept>());
        let input = match kept {
            Some(Kept(input)) => {
                input.update(cx, |i, cx| i.rebind(window, cx));
                input
            }
            None => {
                let input = cx.new(|cx| {
                    TextInput::new(window, cx)
                        .auto_grow(2, 6)
                        .placeholder("Type @README.md and a space")
                });
                input.update(cx, |i, cx| {
                    let text = "Ask about @README.md and @docs/gpui.md ";
                    let content = TextContent::new(text);
                    let content = [10..20, 25..38].into_iter().fold(content.clone(), |c, r| {
                        let word = &text[r.clone()];
                        c.clone()
                            .with_token(r, Token::new(word).with_label(&word[1..]))
                            .unwrap_or(c)
                    });
                    i.set_content(content, window, cx);
                });
                input
            }
        };
        let sub = cx.subscribe_in(&input, window, |_, input, e: &TextInputEvent, _, cx| {
            if *e == TextInputEvent::Change {
                sync(input, cx);
            }
        });
        let release = cx.on_release(|this: &mut super::UiGallery, cx: &mut App| {
            cx.set_global(Kept(this.chips.input.clone()));
        });
        Self {
            input,
            read_only: false,
            note: None,
            _sub: sub,
            _release: release,
        }
    }
}

fn chip(t: &TokenContext, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let icon = if t.token().text().starts_with("@") {
        SkyeIcon::File
    } else {
        SkyeIcon::Sparkles
    };
    h_flex()
        .id(("g-chip", t.range().start))
        .h(t.line_height())
        .max_w(t.available_width())
        .gap(px(3.))
        .px(px(1.))
        .rounded(crate::ui::RADIUS_SM)
        .when(t.is_selected(), |d| d.bg(theme.selection))
        .text_color(crate::ui::ink(theme, theme.primary))
        .font_weight(FontWeight::MEDIUM)
        .child(Icon::new(icon).size(px(14.)).flex_shrink_0())
        .child(div().min_w_0().truncate().child(t.token().label().clone()))
}

impl super::UiGallery {
    pub(super) fn chips_sample(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let input = self.chips.input.clone();
        let view = cx.entity().downgrade();
        let field = TextField::new(&input)
            .accessibility_label("Sample prompt with chips")
            .read_only(self.chips.read_only)
            .token(|t: &TokenContext, _: &mut Window, cx: &mut App| chip(t, cx))
            .on_paste(move |item, _, cx| {
                let image = item
                    .entries()
                    .iter()
                    .any(|e| matches!(e, ClipboardEntry::Image(_)));
                if image {
                    let _ = view.update(cx, |this, cx| {
                        this.chips.note = Some("Image pasted: the composer attaches it.".into());
                        cx.notify();
                    });
                }
                image
            });
        let edit = |id: &'static str, label: &'static str, text: &'static str, insert: bool| {
            let input = input.clone();
            Button::new(id)
                .small()
                .outline()
                .label(label)
                .on_click(move |_, window, cx| {
                    input.update(cx, |i, cx| match insert {
                        true => i.insert(text, window, cx),
                        false => i.replace(text, window, cx),
                    });
                })
        };
        let select_all = {
            let input = input.clone();
            Button::new("g-chips-all")
                .small()
                .outline()
                .label("Select all")
                .on_click(move |_, _, cx| {
                    input.update(cx, |i, cx| i.set_selected_range(0..i.value().len(), cx));
                })
        };
        let chips = input.read(cx).tokens().len();
        v_flex()
            .gap_2()
            .w(px(420.))
            .child(field)
            .child(
                h_flex()
                    .gap_2()
                    .child(edit(
                        "g-chips-insert",
                        "Insert @Cargo.toml",
                        "@Cargo.toml ",
                        true,
                    ))
                    .child(edit(
                        "g-chips-replace",
                        "Replace selection",
                        "@src/main.rs ",
                        false,
                    ))
                    .child(select_all),
            )
            .child(
                h_flex()
                    .gap_3()
                    .child(
                        Switch::new("g-chips-read-only")
                            .label("Read-only")
                            .checked(self.chips.read_only)
                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                this.chips.read_only = *on;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .text_size(crate::ui::META)
                            .text_color(cx.theme().muted_foreground)
                            .child(format!("{chips} chips"))
                            .children(self.chips.note.clone().map(|n| format!(" · {n}"))),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_mention_counts_once_whitespace_ends_it() {
        let text = "see @a and @b.rs\nthen @c";
        let words: Vec<_> = super::mentions(text)
            .into_iter()
            .map(|r| &text[r])
            .collect();
        assert_eq!(words, ["@a", "@b.rs"], "the last word is still being typed");
    }
}
