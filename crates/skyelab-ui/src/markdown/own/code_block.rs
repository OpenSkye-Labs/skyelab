//! Code blocks: our highlighter's colors, and T3's header with the file name or language, Wrap lines and the actions
//! hook (#333).

use super::blocks::Draw;
use super::blocks::{Opts, gapped};
use super::paragraph::faded;
use super::text::{Run, Text};
use gpui::{
    AnyElement, App, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px, relative,
};
use skyelab_core::markdown::Code;
use std::sync::Arc;

impl Draw<'_> {
    pub fn code_block(
        &self,
        code: &Code,
        opts: &Opts,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let key = super::blocks::block_key(&code.span);
        let styles = match &code.lang {
            Some(lang) => self
                .highlights
                .borrow_mut()
                .get(lang, &code.code, &self.style.colors),
            None => Arc::default(),
        };
        let runs = styles
            .iter()
            .map(|(r, style)| {
                (
                    r.clone(),
                    Run {
                        style: *style,
                        family: None,
                        code: false,
                    },
                )
            })
            .collect();
        let text = Text::new(code.code.clone().into(), faded(runs, self.leaf_fades(key)))
            .backgrounds(self.leaf_marks(key, code.code.len()))
            .pick(self.pick(super::select::leaf_key(key, code), 0));
        // Span starts are even and sibling places odd, so a fence at offset 0 and a span-less `<pre>` at
        // place 0 never share a toggle.
        let id = key.map_or(opts.ix * 2 + 1, |k| k.0 * 2);
        // shortcut: the wrap state is keyed like the table's scroll (by span start, else place among siblings): two
        // span-less HTML `<pre>`s at the same place under different parents may share it, and a live reply split into rows past 2 KB re-keys a block, so a toggle made
        // while it streams resets when the turn settles; key by reply and span if users hit it.
        // T3's header: the file name or language, then Wrap lines and the app's actions (Copy).
        let wrapped = window.use_keyed_state(("code-wrap", id), cx, |_, _| true);
        let is_wrapped = *wrapped.read(cx);
        let label = SharedString::from(code.label().to_owned());
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .gap_2()
            .pt(px(6.))
            .pr(px(6.))
            .pl(px(12.))
            .child(
                div()
                    .debug_selector({
                        let label = label.clone();
                        move || format!("code-label {label}")
                    })
                    .min_w_0()
                    .truncate()
                    .text_size(crate::META)
                    .text_color(self.style.muted)
                    .child(label),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .child(wrap_toggle(id, wrapped, is_wrapped, cx))
                    .children(
                        self.hooks
                            .code_actions
                            .as_ref()
                            .map(|actions| actions(&super::CodeBlock(code), window, cx)),
                    ),
            );
        let body = div()
            .debug_selector(|| "code-body".into())
            .px(px(12.))
            .pt_1()
            .pb(px(12.))
            .child(text);
        let body = if is_wrapped {
            body.into_any_element()
        } else {
            // Off, a line keeps its one row and the block scrolls sideways (a vertical wheel passes on), with the
            // table's edge fades over what it hides.
            let scroll = window
                .use_keyed_state(("code-scroll", id), cx, |_, _| gpui::ScrollHandle::new())
                .read(cx)
                .clone();
            let (left, right, fades_check) =
                crate::edge_fade::edge_fades(&scroll, px(0.), self.style.code_background, window);
            div()
                .relative()
                .child(
                    div()
                        .id(("code-scroller", id))
                        .overflow_x_scroll()
                        .restrict_scroll_to_axis()
                        .track_scroll(&scroll)
                        .whitespace_nowrap()
                        // A row whose one child keeps its own width, so the line's full width is what scrolls.
                        .flex()
                        .child(body.flex_none().min_w_full()),
                )
                .children(left.map(|d| d.debug_selector(|| "code-fade-left".into())))
                .children(right.map(|d| d.debug_selector(|| "code-fade-right".into())))
                .child(fades_check)
                .into_any_element()
        };
        let block = div()
            .id(("codeblock", id))
            .w_full()
            .min_w_0()
            .overflow_hidden()
            .bg(self.style.code_background)
            .border_1()
            .border_color(self.style.border)
            .font_family(self.style.mono.clone())
            .text_size(self.style.mono_size)
            .line_height(relative(1.6))
            .rounded(self.style.radius)
            .child(header)
            .child(body)
            .into_any_element();
        gapped(block, self.gap(opts))
    }
}

/// The header's Wrap lines toggle, drawn like the copy button beside it.
fn wrap_toggle(id: usize, wrapped: gpui::Entity<bool>, on: bool, cx: &App) -> impl IntoElement {
    let theme = crate::ActiveTheme::theme(cx);
    crate::Button::new(("code-wrap", id))
        .debug_selector(|| "code-wrap".into())
        .ghost()
        .xsmall()
        .square()
        .size_5()
        .rounded(theme.radius)
        .child(
            crate::Icon::new(crate::SkyeIcon::TextWrap)
                .size_3()
                .text_color(theme.secondary_foreground),
        )
        .selected(on)
        .toggled(on)
        .accessibility_label("Wrap lines")
        .tooltip(if on {
            "Disable line wrap"
        } else {
            "Wrap lines"
        })
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            wrapped.update(cx, |w, cx| {
                *w = !*w;
                cx.notify();
            });
        })
}
