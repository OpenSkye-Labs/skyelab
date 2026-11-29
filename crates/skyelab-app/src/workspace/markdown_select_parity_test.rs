//! Own UI kit, stage 7d-2 (.agent/plans/2026-11-29-own-ui-kit-markdown-swap.md), criterion 1: a reply drawn by ours
//! selects and copies as the engine's on main, over the whole markdown corpus. Each gesture (drags, double and triple
//! clicks, Shift-click, a multi-click then a drag, a drag from a table cell) runs on both engines in a window built as
//! the app builds one (`ui::window_root`, 14 px rem), and Cmd-C, `ui::selection::selected_text` and the quads painted
//! in the selection color must match.

use crate::ui::markdown::{engine as markdown, own};
use crate::ui::{self, themes};
use gpui::{
    AnyElement, AppContext as _, ClipboardItem, Context, Entity, FocusHandle,
    InteractiveElement as _, IntoElement, Modifiers, MouseButton, ParentElement as _, Pixels, Point,
    Render, Styled as _, TestAppContext, VisualTestContext, Window, div, point, px, size,
};
use skyelab_core::{AppearanceSettings, ColorMode};

const WIDTH: f32 = 640.;
const HEIGHT: f32 = 16000.;

enum St {
    Theirs(Entity<markdown::TextViewState>),
    Ours(Entity<own::TextViewState>),
}

struct Page {
    st: St,
    focus: FocusHandle,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(ui::ActiveTheme::theme(&**cx).font_size);
        let view: AnyElement = match &self.st {
            St::Theirs(s) => markdown::TextView::new(s)
                .selectable(true)
                .markdown_block_parser(super::mermaid::parse_engine)
                .markdown_block_renderer(super::mermaid::NODE, |n, _, _| card(n.as_text()))
                .code_block_actions(|b, _, _| super::timeline_text::code_copy(b.code()))
                .table_actions(super::table_copy::actions_engine)
                .into_any_element(),
            St::Ours(s) => own::TextView::new(s)
                .selectable(true)
                .markdown_block_parser(super::mermaid::parse)
                .markdown_block_renderer(super::mermaid::NODE, |n, _, _| card(n.as_text()))
                .code_block_actions(|b, _, _| super::timeline_text::code_copy(b.code()))
                .table_actions(super::table_copy::actions)
                .into_any_element(),
        };
        // As the timeline holds a reply: its text color, body size, the chat width; blank space under it.
        div().size_full().track_focus(&self.focus).child(
            div()
                .w(px(WIDTH))
                .pb(px(48.))
                .text_color(ui::ActiveTheme::theme(&**cx).foreground)
                .text_size(ui::BODY)
                .child(
                    div()
                        .debug_selector(|| "md".into())
                        .w_full()
                        .max_w(ui::CHAT_MAX_W)
                        .child(view),
                ),
        )
    }
}

/// A stand-in for the mermaid card on both engines: the real one draws on worker threads, so its height depends on
/// timing (as in `markdown_draw_test`).
fn card(text: &str) -> AnyElement {
    div().p_2().border_1().child(text.to_owned()).into_any_element()
}

fn open<'a>(cx: &'a mut TestAppContext, src: &str, ours: bool) -> &'a mut VisualTestContext {
    cx.update(|cx| {
        gpui_component::init(cx);
        ui::install_theme(cx).expect("the bundled themes parse");
        ui::bind_keys(cx);
        themes::set(
            AppearanceSettings {
                mode: ColorMode::Light,
                ..Default::default()
            },
            cx,
        )
        .detach();
        markdown::install(cx);
    });
    cx.run_until_parked();
    let st = if ours {
        St::Ours(cx.new(|cx| own::TextViewState::markdown(src, cx)))
    } else {
        St::Theirs(cx.new(|cx| markdown::TextViewState::markdown(src, cx)))
    };
    let page = cx.update(|cx| {
        cx.new(|cx| Page {
            st,
            focus: cx.focus_handle(),
        })
    });
    let content = page.clone();
    let (_, vcx) =
        cx.add_window_view(move |window, cx| ui::window_root(content.clone().into(), window, cx));
    vcx.simulate_resize(size(px(1200.), px(HEIGHT)));
    vcx.run_until_parked();
    let focus = vcx.update(|_, cx| page.read(cx).focus.clone());
    vcx.update(|window, cx| window.focus(&focus, cx));
    // A fresh engine state parses without mermaid's parser until drawn once (kit-markdown.md, 7c).
    for _ in 0..2 {
        vcx.update(|window, _| window.refresh());
        vcx.run_until_parked();
    }
    vcx
}

fn md(vcx: &mut VisualTestContext) -> gpui::Bounds<Pixels> {
    let b = vcx.debug_bounds("md").expect("the reply is drawn");
    assert!(b.bottom() < px(HEIGHT - 100.), "the whole document is in the window");
    b
}

fn at(vcx: &mut VisualTestContext, fx: f32, fy: f32) -> Point<Pixels> {
    let b = md(vcx);
    point(b.left() + b.size.width * fx, b.top() + b.size.height * fy)
}

fn drag(vcx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>, clicks: usize) {
    vcx.simulate_event(gpui::MouseDownEvent {
        button: MouseButton::Left,
        position: from,
        modifiers: Modifiers::none(),
        click_count: clicks,
        first_mouse: false,
    });
    for step in 1..=4 {
        let p = from + (to - from) * (step as f32 / 4.);
        vcx.simulate_mouse_move(p, Some(MouseButton::Left), Modifiers::none());
        vcx.run_until_parked();
    }
    vcx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    vcx.run_until_parked();
}

fn click(vcx: &mut VisualTestContext, p: Point<Pixels>, count: usize, shift: bool) {
    let modifiers = if shift { Modifiers::shift() } else { Modifiers::none() };
    for n in 1..=count {
        vcx.simulate_event(gpui::MouseDownEvent {
            button: MouseButton::Left,
            position: p,
            modifiers,
            click_count: n,
            first_mouse: false,
        });
        vcx.simulate_event(gpui::MouseUpEvent {
            button: MouseButton::Left,
            position: p,
            modifiers,
            click_count: n,
        });
    }
    vcx.run_until_parked();
}

/// What the gesture left: the Cmd-C text, the facade's text, and the selection quads.
fn read(vcx: &mut VisualTestContext) -> String {
    vcx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(String::new())));
    vcx.simulate_keystrokes(if cfg!(target_os = "macos") { "cmd-c" } else { "ctrl-c" });
    vcx.run_until_parked();
    let copied = vcx
        .update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()))
        .unwrap_or_default();
    let selected = selected_text(vcx);
    vcx.update(|window, cx| window.draw(cx).clear(cx));
    let color = vcx.update(|_, cx| ui::ActiveTheme::theme(cx).selection);
    let quads: Vec<String> = vcx.update(|window, _| {
        window
            .painted_quads()
            .iter()
            .filter(|q| q.background == color.into())
            .map(|q| format!("{:?}", q.bounds))
            .collect()
    });
    format!("copied={copied:?}\nselected={selected:?}\nquads={quads:?}")
}

fn reset(vcx: &mut VisualTestContext) {
    clear(vcx);
    vcx.run_until_parked();
}

/// Every gesture on the document on screen, with what each left.
fn gestures(
    vcx: &mut VisualTestContext,
    table: Option<gpui::Bounds<Pixels>>,
) -> Vec<(String, String)> {
    let rows = [0.03, 0.25, 0.5, 0.75, 0.97];
    let mut out = Vec::new();
    let mut record = |name: String, vcx: &mut VisualTestContext| {
        out.push((name, read(vcx)));
        reset(vcx);
    };
    let (a, z) = (at(vcx, 0.02, 0.01), at(vcx, 0.98, 0.995));
    drag(vcx, a, z, 1);
    record("drag whole".into(), vcx);
    let (a, z) = (at(vcx, 0.1, 0.03), at(vcx, 0.6, 0.5));
    drag(vcx, a, z, 1);
    record("drag top to middle".into(), vcx);
    let (a, z) = (at(vcx, 0.3, 0.5), at(vcx, 0.4, 0.75));
    drag(vcx, a, z, 1);
    record("drag middle to three quarters".into(), vcx);
    let b = md(vcx);
    let (a, z) = (point(b.left() + px(20.), b.bottom() + px(24.)), at(vcx, 0.5, 0.5));
    drag(vcx, a, z, 1);
    record("drag up from the blank space below".into(), vcx);
    for fy in rows {
        let p = at(vcx, 0.08, fy);
        click(vcx, p, 2, false);
        record(format!("double click at {fy}"), vcx);
        click(vcx, p, 3, false);
        record(format!("triple click at {fy}"), vcx);
    }
    let (a, z, s) = (at(vcx, 0.1, 0.03), at(vcx, 0.5, 0.25), at(vcx, 0.3, 0.75));
    drag(vcx, a, z, 1);
    click(vcx, s, 1, true);
    record("drag then shift-click".into(), vcx);
    let (a, z) = (at(vcx, 0.08, 0.25), at(vcx, 0.5, 0.5));
    click(vcx, a, 1, false);
    drag(vcx, a, z, 2);
    record("double click then drag".into(), vcx);
    if let Some(cell) = table {
        // Into the first body cell, out past the table's right and bottom.
        let from = point(cell.left() + px(6.), cell.top() + px(40.));
        let to = point(cell.right() + px(40.), cell.bottom() + px(40.));
        drag(vcx, from, to, 1);
        record("drag from a table cell".into(), vcx);
    }
    out
}

fn corpus() -> Vec<(String, String)> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/markdown");
    let mut docs: Vec<(String, String)> = std::fs::read_dir(dir)
        .expect("the corpus folder")
        .map(|e| e.expect("an entry").path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .map(|p| {
            let name = p.file_name().expect("a name").to_string_lossy().into_owned();
            (name, std::fs::read_to_string(&p).expect("utf-8"))
        })
        .collect();
    docs.sort();
    assert!(docs.len() >= 20, "the corpus is there: {}", docs.len());
    docs
}

/// The gestures on `src` drawn by ours, then by the engine at the same points (the two lay out alike, 7d-1c); the
/// table gesture starts in the first table ours draws.
/// Each gesture's name and what it left.
type Results = Vec<(String, String)>;

fn run(cx: &mut TestAppContext, src: &str) -> (Results, Results) {
    let vcx = open(cx, src, true);
    let table = vcx.debug_bounds("own-table");
    let has_table = src.lines().any(|l| l.trim_start().starts_with('|') && l.contains("---"))
        || src.contains("<table");
    assert!(!has_table || table.is_some(), "a table document draws `own-table`, the table gesture's start");
    let ours = gestures(vcx, table);
    let vcx = open(cx, src, false);
    let theirs = gestures(vcx, table);
    (theirs, ours)
}

#[gpui::test]
fn our_selection_copies_and_paints_as_the_engine_s_over_the_corpus(cx: &mut TestAppContext) {
    let mut misses = Vec::new();
    for (name, src) in corpus() {
        let (theirs, ours) = run(cx, &src);
        assert!(
            theirs.iter().any(|(_, r)| !r.starts_with("copied=\"\"")),
            "{name}: the engine selected something (the gestures reach text)"
        );
        for ((gesture, t), (_, o)) in theirs.iter().zip(&ours) {
            super::markdown_draw_test::freeze(format_args!("{name} / {gesture}"), t);
            if t != o {
                // The first line (copied, selected, quads) that differs, and where.
                let (tl, ol) = t.lines().zip(o.lines()).find(|(a, b)| a != b).unwrap_or(("", ""));
                let at = tl.chars().zip(ol.chars()).take_while(|(a, b)| a == b).count();
                let cut = |l: &str| l.chars().skip(at.saturating_sub(40)).take(160).collect::<String>();
                misses.push(format!("{name} / {gesture}:\n engine …{}\n ours   …{}", cut(tl), cut(ol)));
            }
        }
    }
    let names: Vec<&str> = misses.iter().filter_map(|m| m.lines().next()).collect();
    assert!(
        misses.is_empty(),
        "{} gestures differ: {}\nfirst:\n{}",
        misses.len(),
        names.join(" | "),
        misses.iter().take(3).cloned().collect::<Vec<_>>().join("\n")
    );
}

/// The selected text on whichever engine draws the timeline: since 8g-2 the facade reads ours alone, and the engine
/// (the reference) registers with gpui-base's selection.
pub(super) fn selected_text(cx: &mut VisualTestContext) -> String {
    let ours = cx.update(ui::selection::selected_text);
    match ours.is_empty() {
        true => cx.update(gpui_base::TextSelection::selected_text),
        false => ours,
    }
}

/// Clears the selection on both engines, as the facade did before 8g-2.
pub(super) fn clear(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        ui::selection::clear(window, cx);
        gpui_base::TextSelection::clear(window, cx);
    });
}
