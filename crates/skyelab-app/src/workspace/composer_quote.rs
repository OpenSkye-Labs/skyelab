//! "Cite in composer" (T3's `AssistantSelectionToolbar`): text selected in an agent reply offers a small floating
//! button; it adds the selection to the composer as a Quote chip, sent as a markdown quote (`composer_context.rs`).
//! A message's right-click menu keeps "Quote into composer" for the whole reply. An open quote chip takes a comment,
//! sent after the quote, and "Go to source" finds the quoted words in the thread (T3's jump back to the source).
//!
//! The selection is the window's (`ui::selection`), which tells no one when a pointer selection changes: it
//! is read once the mouse comes up in the timeline (docs/gpui/elements.md).

use super::composer_context::ChipKind;
use super::thread::ThreadView;
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::SkyeIcon;
use crate::ui::selection::{self, KeepSelection as _};
use crate::ui::{Button, Icon, TextInput, TextInputEvent, h_flex};
use crate::workspace::thread_find::{FindHost as _, FindInThread};
use gpui::{
    AnyElement, Context, InteractiveElement as _, MouseButton, Pixels, Point, Window, anchored,
    deferred, div, point, prelude::*, px,
};

/// What "Go to source" finds: the quote's first non-blank line, at most 80 characters (find matches within a row).
fn source_needle(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty());
    line.unwrap_or_default().chars().take(80).collect()
}

/// The chip's label: the quote's first words.
fn label(text: &str) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match flat.char_indices().nth(48) {
        Some((at, _)) => format!("{}…", &flat[..at]),
        None => flat,
    }
}

impl ThreadView {
    /// The timeline's listeners: a mouse-up reads the selection it made, a scroll hides the button (it doesn't follow).
    pub(in crate::workspace) fn quote_listeners(
        &self,
        body: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        body.capture_any_mouse_up(cx.listener(|_, e: &gpui::MouseUpEvent, window, cx| {
            if e.button != MouseButton::Left {
                return;
            }
            let at = e.position;
            // After this event: the text view ends its drag, and a click on the button has already taken the quote.
            cx.defer_in(window, move |this, window, cx| {
                this.selection_ended(at, window, cx)
            });
        }))
        .on_scroll(cx.listener(|this, _, _, cx| {
            if this.composer.quote.take().is_some() {
                cx.notify();
            }
        }))
    }

    fn selection_ended(&mut self, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let text = selection::selected_text(window, cx);
        let quote = (!self.read_only && !text.trim().is_empty()).then_some((at, text));
        if self.composer.quote != quote {
            self.composer.quote = quote;
            cx.notify();
        }
    }

    /// Adds `text` as a Quote chip to the composer and focuses the prompt. Blank text adds nothing. `source` is the
    /// text as the timeline draws it, when that differs (a whole markdown reply), for "Go to source".
    pub(in crate::workspace) fn quote_text(
        &mut self,
        text: &str,
        source: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.quote_reply(text, source, None, window, cx);
    }

    /// [`Self::quote_text`] of a whole reply, timeline row `row`.
    pub(in crate::workspace) fn quote_reply(
        &mut self,
        text: &str,
        source: Option<String>,
        row: Option<u64>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.read_only || text.trim().is_empty() {
            return;
        }
        let text = skyelab_core::terminal_context::clip(text);
        if self.push_context(ChipKind::Quote, label(&text).into(), text, None, cx)
            && let Some(chip) = self.composer.contexts.last_mut()
        {
            chip.source = source;
            chip.row = row;
        }
        self.focus_prompt(window, cx);
    }

    /// Adds the selection as a Quote chip and clears it.
    fn quote_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, text)) = self.composer.quote.take() else {
            return;
        };
        // Cleared since (a click outside the timeline): nothing is selected any more.
        if selection::selected_text(window, cx).trim().is_empty() {
            return cx.notify();
        }
        selection::clear(window, cx);
        self.quote_text(&text, None, window, cx);
    }

    /// A quote chip was opened: its comment field, focused, its edits kept on the chip.
    pub(in crate::workspace) fn edit_quote_note(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(chip) = self.composer.contexts.iter().find(|c| c.id == id) else {
            return;
        };
        let comment = chip.comment.clone();
        let input = cx.new(|cx| {
            let mut i = TextInput::new(window, cx).placeholder("Comment on the quote");
            i.set_value(&comment, window, cx);
            i
        });
        let sub = cx.subscribe_in(&input, window, move |this, input, e, window, cx| match e {
            TextInputEvent::Change => {
                let text = input.read(cx).value().to_string();
                if let Some(c) = this.composer.contexts.iter_mut().find(|c| c.id == id) {
                    c.comment = text;
                }
            }
            TextInputEvent::PressEnter { .. } => this.focus_prompt(window, cx),
            _ => {}
        });
        input.update(cx, |i, cx| i.focus(window, cx));
        self.composer.extras.quote_note = Some((id, input, sub));
    }

    /// Opens Find in thread on the quote's first line, which scrolls to where it was quoted from. A whole reply whose
    /// text finds nothing (an image alone) scrolls to its row instead.
    pub(in crate::workspace) fn go_to_quote_source(
        &mut self,
        id: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(c) = self.composer.contexts.iter().find(|c| c.id == id) else {
            return;
        };
        let needle = source_needle(c.source.as_deref().unwrap_or(&c.text));
        let row = c
            .row
            .and_then(|key| (0..self.items.len()).find(|&ix| self.items.key(ix) == key));
        // Nothing to find (an image alone): straight to its row, whatever an open Find holds.
        if let Some(ix) = row.filter(|_| needle.is_empty()) {
            return self.reveal_row(ix, cx);
        }
        self.find_in_thread(&FindInThread, window, cx);
        if let Some(input) = self.timeline.find.input.clone() {
            // Counted as a new query each time, so a repeat scrolls back to the quote's first match.
            self.timeline.find.query.clear();
            input.update(cx, |i, cx| i.set_value(&needle, window, cx));
            self.find_query_changed(cx);
        }
        if let Some(ix) = row.filter(|_| self.timeline.find.matches.is_empty()) {
            self.reveal_row(ix, cx);
        }
    }

    /// Quote chip `id`'s comment field and "Go to source", under its open text, when its field is the one open.
    pub(in crate::workspace) fn render_quote_note(
        &self,
        id: u64,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let (_, input, _) = (self.composer.extras.quote_note.as_ref()).filter(|n| n.0 == id)?;
        Some(
            h_flex()
                .gap_1p5()
                .child(
                    div().flex_1().child(
                        ui::TextField::new(input).accessibility_label("Comment on the quote"),
                    ),
                )
                .child(
                    Button::new(("quote-source", id))
                        .ghost()
                        .xsmall()
                        .label("Go to source")
                        .tooltip("Find the quoted text in this thread")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.go_to_quote_source(id, window, cx)
                        })),
                )
                .into_any_element(),
        )
    }

    /// The floating button, just above where the selection ended.
    pub(in crate::workspace) fn render_quote_button(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let (at, _) = self.composer.quote.as_ref()?;
        let theme = cx.theme();
        let button = h_flex()
            .id("quote-selection")
            .role(gpui::accesskit::Role::Button)
            .aria_label("Cite in composer")
            .debug_selector(|| "quote-selection".into())
            .keep_selection("quote-selection-keep")
            .h(px(26.))
            .px_2()
            .gap_1()
            .rounded(ui::RADIUS)
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .shadow_md()
            .text_size(ui::META)
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(theme.foreground)
            .cursor_pointer()
            .hover(|this| this.bg(cx.theme().accent))
            .child(
                Icon::new(SkyeIcon::Quote)
                    .size_3()
                    .text_color(theme.muted_foreground),
            )
            .child("Cite in composer")
            .on_click(cx.listener(|this, _, window, cx| this.quote_selection(window, cx)));
        Some(
            deferred(
                anchored()
                    .position(*at + point(px(4.), px(-34.)))
                    .snap_to_window_with_margin(px(8.))
                    .child(div().child(button)),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn label_is_the_first_words() {
        assert_eq!(super::label("  a\n b  "), "a b");
        let long = "word ".repeat(20);
        let l = super::label(&long);
        assert!(l.ends_with('…') && l.chars().count() == 49, "{l}");
    }

    #[test]
    fn source_needle_is_the_first_line_capped() {
        assert_eq!(
            super::source_needle("\n  first line \nsecond"),
            "first line"
        );
        assert_eq!(super::source_needle(&"x".repeat(100)).len(), 80);
        assert_eq!(super::source_needle("  \n"), "");
    }
}
