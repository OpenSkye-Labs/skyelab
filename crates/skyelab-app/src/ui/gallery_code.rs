//! The UI Gallery's code editor: an editable and a read-only `ui::CodeEditor` over a short Rust file with indents, a
//! line that wraps and a tab, a search for `total` open so its matches show, a block folded in the read-only one.

use crate::ui::ActiveTheme as _;
use crate::ui::{Button, CodeEditor, META, TextInput, h_flex, v_flex};
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Styled as _, Window, div, px,
};

/// `SAMPLE`'s `for` line (the editable one's caret, so its chevron shows) and its `if` line (folded in the other).
const FOR_LINE: usize = 3;
const IF_LINE: usize = 4;

const SAMPLE: &str = "/// Adds up the order's lines.
fn total(lines: &[Line]) -> u64 {
    let mut total = 0;
    for line in lines {
        if line.quantity > 0 {
            total += line.price * line.quantity; // a comment long enough to wrap onto the next row of the editor
        }
    }
\ttotal
}
";

pub(super) struct CodeSample {
    editable: Entity<TextInput>,
    read_only: Entity<TextInput>,
}

impl CodeSample {
    pub fn new(window: &mut Window, cx: &mut Context<super::UiGallery>) -> Self {
        let make = |window: &mut Window, cx: &mut Context<super::UiGallery>| {
            let input = cx.new(|cx| TextInput::new(window, cx).code_editor());
            input.update(cx, |i, cx| {
                i.set_language("rs", cx);
                i.set_value(SAMPLE, window, cx);
                i.set_cursor_line(FOR_LINE, window, cx);
            });
            input
        };
        let (editable, read_only) = (make(window, cx), make(window, cx));
        editable.update(cx, |i, cx| i.set_search("total", cx));
        read_only.update(cx, |i, cx| i.toggle_fold(IF_LINE, cx));
        Self {
            editable,
            read_only,
        }
    }
}

impl super::UiGallery {
    pub(super) fn code_sample(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let (border, muted) = (cx.theme().border, cx.theme().muted_foreground);
        let input = self.code.editable.read(cx);
        let found = match input.search_current() {
            Some(i) => format!("match {} of {}", i + 1, input.search_matches().len()),
            None => "no matches".into(),
        };
        let status = format!("{found} · line {}", input.cursor_line() + 1);
        let step =
            |id: &'static str, label: &'static str, forward: bool, cx: &mut Context<Self>| {
                let editor = self.code.editable.clone();
                Button::new(id)
                    .outline()
                    .xsmall()
                    .label(label)
                    .on_click(cx.listener(move |_, _, _, cx| {
                        editor.update(cx, |i, cx| i.search_step(forward, cx));
                        cx.notify();
                    }))
            };
        let editor = self.code.editable.clone();
        let find = h_flex()
            .gap_2()
            .text_size(META)
            .text_color(muted)
            .child(status)
            .child(step("g-code-prev", "Previous", false, cx))
            .child(step("g-code-next", "Next", true, cx))
            .child(
                Button::new("g-code-clear")
                    .ghost()
                    .xsmall()
                    .label("Clear")
                    .on_click(cx.listener(move |_, _, _, cx| {
                        editor.update(cx, |i, cx| i.clear_search(cx));
                        cx.notify();
                    })),
            );
        let framed = |editor: CodeEditor| {
            div()
                .h(px(220.))
                .w_full()
                .border_1()
                .border_color(border)
                .rounded_md()
                .overflow_hidden()
                .child(editor)
        };
        v_flex()
            .gap_3()
            .child(find)
            .child(framed(
                CodeEditor::new(&self.code.editable).accessibility_label("Sample code"),
            ))
            .child(framed(
                CodeEditor::new(&self.code.read_only)
                    .read_only(true)
                    .accessibility_label("Sample code, read-only"),
            ))
    }
}
