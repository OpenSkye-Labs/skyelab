//! Lists: each item's marker hangs in an indent column (bullets by depth, numbers or letters), a task item shows
//! its box, and an item's later blocks line up with its text.

use super::blocks::{Draw, Opts};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Div, Image, ImageFormat, IntoElement, ParentElement as _, Pixels, Styled as _,
    Window, div, img, px, rems,
};
use skyelab_core::markdown::Block;
use std::sync::{Arc, LazyLock};

const BULLETS: [&str; 5] = ["•", "◦", "▪", "‣", "⁃"];

/// The check in a done task's box: dark on a light accent in a dark theme, white otherwise.
fn check(dark: bool) -> Arc<Image> {
    fn svg(stroke: &str) -> Arc<Image> {
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none"><path d="m3.25 8.25 3 3 6.5-7" stroke="{stroke}" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
        );
        Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()))
    }
    static LIGHT: LazyLock<Arc<Image>> = LazyLock::new(|| svg("white"));
    static DARK: LazyLock<Arc<Image>> = LazyLock::new(|| svg("black"));
    if dark { DARK.clone() } else { LIGHT.clone() }
}

/// The marker of item `ix`: a bullet by depth, a number at the top or after a `0` start, letters below it.
fn prefix(ix: usize, start: Option<u32>, ordered: bool, depth: usize) -> String {
    if !ordered {
        return BULLETS[depth.min(BULLETS.len() - 1)].to_owned();
    }
    let ordinal = start
        .unwrap_or(1)
        .saturating_add(u32::try_from(ix).unwrap_or(u32::MAX));
    if depth == 0 || start == Some(0) {
        return format!("{ordinal}.");
    }
    let first = if depth == 1 { b'A' } else { b'a' };
    let (mut rest, mut letters) = (ordinal, Vec::new());
    while rest > 0 {
        rest -= 1;
        letters.push((first + (rest % 26) as u8) as char);
        rest /= 26;
    }
    format!("{}.", letters.into_iter().rev().collect::<String>())
}

impl Draw<'_> {
    pub fn list(
        &self,
        ordered: bool,
        start: Option<u32>,
        items: &[Block],
        opts: Opts,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let mb = if opts.is_last {
            rems(0.)
        } else {
            self.style.paragraph_gap
        };
        let mut n = 0;
        let mut rows = Vec::with_capacity(items.len());
        for (ix, item) in items.iter().enumerate() {
            let opts = Opts {
                ix,
                ordered,
                start,
                ..opts
            };
            rows.push(self.item(item, n, opts, window, cx));
            if matches!(item, Block::Item { .. }) {
                n += 1;
            }
        }
        div()
            .w_full()
            .min_w_0()
            .pb(mb)
            .children(rows)
            .into_any_element()
    }

    fn row(
        &self,
        content: AnyElement,
        ix: usize,
        opts: Opts,
        checked: Option<bool>,
        line_height: Pixels,
        indent: Pixels,
    ) -> Div {
        let style = &self.style;
        div()
            .flex()
            .flex_row()
            .items_center()
            .w_full()
            .min_w_0()
            .relative()
            .items_start()
            .content_start()
            .when(!opts.todo && checked.is_none(), |d| {
                d.child(
                    div()
                        .flex_none()
                        .min_w(indent)
                        .pr(indent * 0.3)
                        .text_right()
                        .text_color(style.muted)
                        .child(prefix(ix, opts.start, opts.ordered, opts.depth)),
                )
            })
            .when_some(checked, |d, checked| {
                d.child(
                    div()
                        .flex()
                        .mr_2()
                        .h(line_height)
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .flex()
                                .size(rems(0.9375))
                                .items_center()
                                .justify_center()
                                .rounded(px(4.))
                                .border(px(1.5))
                                .border_color(style.muted)
                                .when(checked, |b| {
                                    b.bg(style.link)
                                        .border_color(style.link)
                                        .child(img(check(style.dark)).size(rems(0.75)))
                                }),
                        ),
                )
            })
            .child(
                div()
                    .flex_auto()
                    .min_w_0()
                    .overflow_hidden()
                    .when(checked == Some(true), |d| d.text_color(style.muted))
                    .child(content),
            )
    }

    fn item(
        &self,
        item: &Block,
        ix: usize,
        opts: Opts,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let Block::Item {
            children,
            spread,
            checked,
            ..
        } = item
        else {
            return div().into_any_element();
        };
        let indent = self.body * 1.4;
        let inner = Opts {
            depth: opts.depth + 1,
            todo: checked.is_some(),
            is_last: true,
            ..opts
        };
        let mut rows: Vec<Div> = Vec::with_capacity(children.len());
        for (child_ix, child) in children.iter().enumerate() {
            let indented = |block: AnyElement| {
                div()
                    .w_full()
                    .min_w_0()
                    .pl(indent)
                    .overflow_hidden()
                    .child(block)
            };
            match child {
                Block::Paragraph(_) => {
                    let text = self.block(child, inner, window, cx);
                    let after_text =
                        child_ix > 0 && !matches!(children[child_ix - 1], Block::List { .. });
                    if after_text && let Some(previous) = rows.pop() {
                        rows.push(
                            div()
                                .child(previous)
                                .child(div().w_full().pl(indent).overflow_hidden().child(text)),
                        );
                    } else if child_ix > 0 {
                        rows.push(indented(text));
                    } else {
                        rows.push(self.row(text, ix, opts, *checked, window.line_height(), indent));
                    }
                }
                Block::List { .. } => {
                    rows.push(div().ml(indent).child(self.block(child, inner, window, cx)))
                }
                Block::Item { .. }
                | Block::Break { .. }
                | Block::Definition { .. }
                | Block::Unknown => {}
                _ => {
                    let block = self.block(child, inner, window, cx);
                    if child_ix == 0 {
                        rows.push(self.row(
                            block,
                            ix,
                            opts,
                            *checked,
                            window.line_height(),
                            indent,
                        ));
                    } else {
                        rows.push(indented(block));
                    }
                }
            }
        }
        div()
            .w_full()
            .min_w_0()
            .when(ix > 0, |d| d.pt(self.body * 0.25))
            .when(*spread, |d| d.child(div()))
            .children(rows)
            .into_any_element()
    }
}
