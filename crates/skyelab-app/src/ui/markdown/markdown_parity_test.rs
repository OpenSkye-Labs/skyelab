//! Own UI kit, stage 7b (.agent/plans/2026-11-29-own-ui-kit-markdown-skin.md), criterion 2: markdown drawn through
//! our skin (`ui::markdown`, our theme, our code colors) paints what gpui-component's skin paints, quad for quad and
//! underline for underline, at the app's 14 px rem, in light and dark, with find marks and a selection; and it
//! follows our theme, not gpui-component's.

use crate::ui::markdown::{self, RangeHighlight, TextViewState};
use crate::ui::{self, themes};
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, Styled as _,
    TestAppContext, VisualTestContext, Window, div, px,
};
use skyelab_core::{AppearanceSettings, ColorMode};

/// Every block the timeline draws, and the inline marks inside them.
const DOC: &str = "# Heading one\n\n## Heading two\n\n### Heading three\n\n#### Heading four\n\n\
A paragraph with **bold**, _italic_, ~~struck~~, `inline code` and a [link](https://example.com) and a \
reference [link][r].\n\n[r]: https://example.com/r\n\n\
- one\n- two\n  - nested\n\n1. first\n2. second\n\n- [x] done\n- [ ] open\n\n\
> A quote\n> over two lines\n\n---\n\n\
| Name | Size |\n|---|---:|\n| alpha | 1 |\n| beta | 22 |\n\n\
```rust\nfn main() {\n    let x = \"s\"; // note\n}\n```\n\n\
```python\ndef add(a, b):\n    return a + b  # sum\n```\n\n\
```json\n{\"a\": [1, true, null]}\n```\n\n```\nplain block\n```\n";

struct Doc {
    state: Entity<TextViewState>,
    theirs: bool,
}

impl Render for Doc {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The app's rem, as the window root sets it.
        window.set_rem_size(ui::ActiveTheme::theme(&**cx).font_size);
        let view = if self.theirs {
            gpui_component::text::TextView::new(&self.state)
                .selectable(true)
                .stream_fade(false)
                .into_any_element()
        } else {
            markdown::TextView::new(&self.state)
                .selectable(true)
                .motion(markdown::stream_fade(false))
                .into_any_element()
        };
        div()
            .w(px(640.))
            .text_size(ui::BODY)
            .child(div().w_full().max_w(ui::CHAT_MAX_W).child(view))
    }
}

type Frame = (Vec<String>, Vec<String>);

fn frame(cx: &mut VisualTestContext) -> Frame {
    cx.run_until_parked();
    cx.update(|window, _| {
        let quads = window
            .painted_quads()
            .iter()
            .map(|q| {
                format!(
                    "{:?} {:?} {:?} {:?} {:?} {:?}",
                    q.bounds,
                    q.background,
                    q.border_color,
                    q.border_widths,
                    q.corner_radii,
                    q.border_style
                )
            })
            .collect();
        let lines = window
            .painted_underlines()
            .iter()
            .map(|u| {
                format!(
                    "{:?} {:?} {:?} {:?}",
                    u.bounds, u.color, u.thickness, u.wavy
                )
            })
            .collect();
        (quads, lines)
    })
}

fn settings(dark: bool) -> AppearanceSettings {
    AppearanceSettings {
        mode: if dark {
            ColorMode::Dark
        } else {
            ColorMode::Light
        },
        ..Default::default()
    }
}

/// Shows `dark` in both themes, then installs gpui-component's markdown defaults (the bridge writes its theme last).
fn theirs_installed(dark: bool, cx: &mut TestAppContext) {
    cx.update(|cx| {
        let s = settings(dark);
        themes::set(s.clone(), cx).detach();
        let key = s.theme.clone();
        super::super::theme_bridge::write(
            [
                themes::adjusted(&key, &s, false),
                themes::adjusted(&key, &s, true),
            ],
            dark,
            cx,
        );
    });
}

/// Theirs, then ours, of the same text in the same window, with `mark` applied to the state before each frame.
fn both(
    cx: &mut TestAppContext,
    dark: bool,
    mark: fn(&mut TextViewState, &mut Context<TextViewState>),
) -> (Frame, Frame, Entity<Doc>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        ui::install_theme(cx).expect("the bundled themes parse");
    });
    theirs_installed(dark, cx);
    let state = cx.new(|cx| TextViewState::markdown(DOC, cx));
    let (view, cx) = cx.add_window_view(|_, _| Doc {
        state: state.clone(),
        theirs: true,
    });
    cx.run_until_parked();
    state.update(cx, mark);
    let theirs = frame(cx);
    cx.update(|_, cx| markdown::install(cx));
    view.update(cx, |v, cx| {
        v.theirs = false;
        cx.notify();
    });
    let _ = frame(cx);
    state.update(cx, mark);
    let ours = frame(cx);
    (theirs, ours, view, cx)
}

fn assert_same(
    what: &str,
    (theirs, ours, ..): (Frame, Frame, Entity<Doc>, &mut VisualTestContext),
) {
    assert!(!theirs.0.is_empty(), "{what}: theirs painted quads");
    assert_eq!(theirs.0, ours.0, "{what}: quads");
    assert_eq!(theirs.1, ours.1, "{what}: underlines");
}

fn none(_: &mut TextViewState, _: &mut Context<TextViewState>) {}

fn find_marks(s: &mut TextViewState, cx: &mut Context<TextViewState>) {
    let text = s.rendered_text().as_str().to_owned();
    let marks: Vec<_> = text
        .match_indices("one")
        .map(|(i, m)| RangeHighlight::new(i..i + m.len(), gpui::red().opacity(0.25)))
        .collect();
    assert!(marks.len() >= 2, "the doc has matches");
    s.set_range_highlights(marks, cx)
        .expect("marks in the rendered text");
}

fn select_all(s: &mut TextViewState, cx: &mut Context<TextViewState>) {
    s.select_all(cx);
}

#[gpui::test]
fn light_blocks_paint_the_same(cx: &mut TestAppContext) {
    assert_same("light", both(cx, false, none));
}

#[gpui::test]
fn dark_blocks_paint_the_same(cx: &mut TestAppContext) {
    assert_same("dark", both(cx, true, none));
}

#[gpui::test]
fn find_marks_paint_the_same(cx: &mut TestAppContext) {
    assert_same("find marks", both(cx, false, find_marks));
}

#[gpui::test]
fn a_selection_paints_the_same(cx: &mut TestAppContext) {
    assert_same("selection, dark", both(cx, true, select_all));
}

/// Ours reads our theme: with our selection and code background colors changed (gpui-component's left alone), the
/// selection and the code blocks take them.
#[gpui::test]
fn ours_follows_our_theme(cx: &mut TestAppContext) {
    let (theirs, ours, view, cx) = both(cx, false, select_all);
    assert_eq!(theirs.0, ours.0);
    let probe = gpui::hsla(0.5, 1., 0.5, 0.3);
    let code = gpui::hsla(0.8, 1., 0.5, 1.);
    cx.update(|_, cx| {
        let mut theme = ui::ActiveTheme::theme(cx).clone();
        theme.selection = probe;
        theme.muted = code;
        cx.set_global(theme);
        markdown::install(cx);
    });
    view.update(cx, |_, cx| cx.notify());
    let (quads, _) = frame(cx);
    let probe = format!("{:?}", gpui::Background::from(probe));
    assert!(
        quads.iter().any(|q| q.contains(&probe)),
        "the selection is painted in our theme's selection color"
    );
    let code = format!("{:?}", gpui::Background::from(code));
    assert!(
        quads.iter().any(|q| q.contains(&code)),
        "code blocks are filled with our theme's muted color"
    );
}
