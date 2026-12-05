//! The timeline's richer rows, after T3's work log: thinking, the todo checklist, edit diffs, shell commands and
//! agent output. The question and plan cards are in `ask_cards.rs`. Plain data in, elements out; state lives in the
//! thread view.

use super::diff_view;
use super::thread_items::{ItemsView, clip};
use super::thread_model::ToolItem;
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::{Button, SkyeIcon};
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{AnyElement, Context, FontWeight, IntoElement, SharedString, div, prelude::*, px};
use skyelab_agent::{Todo, TodoStatus};

use skyelab_agent::timeline::cards::DIFF_LINES;
/// Most diff lines an edit card draws; the Changes tab has the whole file.
pub(super) use skyelab_agent::timeline::cards::{edit_lines, is_edit, is_shell};
/// The 24 px icon slot every work-log row starts with.
pub(super) fn slot(icon: SkyeIcon, color: gpui::Hsla) -> impl IntoElement {
    div()
        .w(px(24.))
        .flex()
        .justify_center()
        .flex_shrink_0()
        .child(Icon::new(icon).size_4().text_color(color))
}

pub(super) fn chevron(open: bool, cx: &gpui::App) -> impl IntoElement {
    Icon::new(if open {
        SkyeIcon::ChevronDown
    } else {
        SkyeIcon::ChevronRight
    })
    .size_3()
    .text_color(cx.theme().muted_foreground.opacity(0.7))
}

/// A row that expands: icon, label, a muted one-line preview, chevron.
fn header<V: ItemsView>(
    id: &str,
    icon: (SkyeIcon, gpui::Hsla),
    label: SharedString,
    preview: String,
    cx: &mut Context<V>,
) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let key = id.to_owned();
    h_flex()
        .id(SharedString::from(format!("row-{id}")))
        .role(gpui::accesskit::Role::Button)
        .aria_label(if preview.is_empty() {
            label.to_string()
        } else {
            format!("{label}: {preview}")
        })
        .min_h(px(28.))
        .gap_1p5()
        .px_1()
        .rounded(ui::RADIUS_MD)
        .cursor_pointer()
        .text_size(ui::BODY)
        .hover(|s| s.bg(theme.accent))
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_tool(&key, cx)))
        .child(slot(icon.0, icon.1))
        .child(
            div()
                .flex_shrink_0()
                .font_weight(FontWeight::MEDIUM)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(preview),
        )
}

/// Thinking, collapsed to "Thought" and its first line until opened. While it streams it says "Thinking…".
pub(super) fn render_thinking<V: ItemsView>(
    this: &V,
    id: &str,
    text: &str,
    live: bool,
    cx: &mut Context<V>,
) -> AnyElement {
    let text = &*skyelab_core::hidden_text::reveal(text);
    let open = this.is_expanded(id);
    let theme = cx.theme();
    let color = if live {
        theme.info
    } else {
        theme.muted_foreground
    };
    let first = thought_preview(text);
    let label = if live { "Thinking…" } else { "Thought" };
    let body = (open && !text.is_empty()).then(|| {
        let theme = cx.theme();
        div()
            .ml_7()
            .mt_1()
            .mb_2()
            .pl_3()
            .border_l_2()
            .border_color(theme.border)
            .text_size(ui::BODY)
            .text_color(theme.muted_foreground)
            .child(clip(text))
    });
    v_flex()
        .debug_selector(|| "thinking-row".into())
        .w_full()
        .child(
            header(id, (SkyeIcon::Asterisk, color), label.into(), first, cx)
                .child(chevron(open, cx)),
        )
        .children(body)
        .into_any_element()
}

/// A thought's collapsed preview: its first line with words, as plain text.
fn thought_preview(text: &str) -> String {
    text.lines()
        .map(skyelab_core::markdown::plain_line)
        .find(|l| !l.is_empty())
        .unwrap_or_default()
}

#[cfg(test)]
#[test]
fn a_thought_preview_drops_markdown_marks() {
    assert_eq!(
        thought_preview("\n**Checking** the `value` field\nmore"),
        "Checking the value field"
    );
    assert_eq!(thought_preview("---\nNext the parser"), "Next the parser");
}

/// The turn's todo list, T3's plan card: done / total, then each step with its state.
pub(super) fn render_todo(todos: &[Todo], cx: &Context<impl ItemsView>) -> AnyElement {
    let theme = cx.theme();
    let done = todos
        .iter()
        .filter(|t| t.status == TodoStatus::Completed)
        .count();
    let rows = todos.iter().map(|t| {
        let (icon, color) = match t.status {
            TodoStatus::Completed => (SkyeIcon::CircleCheck, theme.success),
            TodoStatus::InProgress => (SkyeIcon::LoaderCircle, theme.info),
            TodoStatus::Pending => (SkyeIcon::Square, theme.muted_foreground.opacity(0.6)),
        };
        h_flex()
            .min_h(px(24.))
            .gap_2()
            .text_size(ui::BODY)
            .child(Icon::new(icon).size_3p5().text_color(color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(t.status == TodoStatus::Completed, |d| {
                        d.line_through().text_color(theme.muted_foreground)
                    })
                    .when(t.status == TodoStatus::InProgress, |d| {
                        d.font_weight(FontWeight::MEDIUM)
                    })
                    .child(skyelab_core::hidden_text::reveal(&t.content).into_owned()),
            )
    });
    v_flex()
        .debug_selector(|| "todo-card".into())
        .w_full()
        .gap_1()
        .px_3()
        .py_2p5()
        .rounded(ui::RADIUS_LG)
        .border_1()
        .border_color(theme.border)
        .bg(theme.muted.opacity(0.5))
        .child(
            h_flex()
                .gap_2()
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(div().font_weight(FontWeight::MEDIUM).child("Todos"))
                .child(format!("{done}/{}", todos.len())),
        )
        .children(rows)
        .into_any_element()
}

/// An edit, T3's inline diff: the file (click to show it in Changes) with `+N −N`, then its lines (`diff_view`).
pub(super) fn render_edit<V: ItemsView + 'static>(
    this: &V,
    tool: &ToolItem,
    cx: &mut Context<V>,
) -> AnyElement {
    let live = this.tool_live(&tool.id);
    let path = tool.raw["file_path"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let size: usize = ["old_string", "new_string", "content"]
        .iter()
        .map(|k| tool.raw[k].as_str().map_or(0, str::len))
        .chain(tool.raw["edits"].as_array().map(Vec::len))
        .sum();
    // The input only grows while it streams, and the result's place renumbers it once.
    let key = format!("edit:{}:{size}:{:?}", tool.id, tool.edit_start);
    let p = diff_view::prepared(&key, &path, || edit_lines(tool));
    let (added, removed) = (p.added, p.removed);
    let theme = cx.theme();
    // While its ask waits, the approval card shows the diff (numbered by the file): the row is just its header.
    let waits = super::shell_card::waits(this.items(), tool);
    let queued = live && super::shell_card::queued(this.items(), tool);
    let (icon, color) = match (&tool.result, tool.is_error) {
        (None, _) => super::shell_card::open_icon(this.items(), tool, live, theme),
        (Some(_), true) => (SkyeIcon::CircleAlert, theme.danger),
        (Some(_), false) => (SkyeIcon::FileText, theme.muted_foreground),
    };
    let name = std::path::Path::new(&path)
        .file_name()
        .map_or(path.clone(), |n| n.to_string_lossy().into_owned());
    let name = skyelab_core::hidden_text::reveal(&name).into_owned();
    let open_path = path.clone();
    let asked = super::shell_card::ask_status(this.items(), tool)
        .or_else(|| queued.then(|| "queued".to_owned()))
        .unwrap_or_default();
    let head = h_flex()
        .gap_2()
        .px_3()
        .h(px(32.))
        .bg(theme.muted)
        .border_b_1()
        .border_color(theme.border)
        .text_size(ui::META)
        .child(Icon::new(icon).size_3p5().text_color(color))
        .child(
            div()
                .flex_shrink_0()
                .font_weight(FontWeight::MEDIUM)
                .child(tool.name.clone()),
        )
        .child(
            div()
                .id(SharedString::from(format!("path-{}", tool.id)))
                .role(gpui::accesskit::Role::Button)
                .aria_label(format!("Open {}", name))
                .debug_selector(|| "card-path".into())
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis_middle()
                .cursor_pointer()
                .text_color(theme.link)
                .hover(|s| s.underline())
                .on_click(cx.listener(move |this, _, _, cx| this.open_path(&open_path, cx)))
                .child(name),
        )
        .child(div().flex_1())
        .when(!asked.is_empty(), |d| {
            d.child(
                div()
                    .flex_shrink_0()
                    .text_color(theme.muted_foreground)
                    .child(asked),
            )
        })
        .child(
            h_flex()
                .gap_1()
                .font_family(theme.mono_font_family.clone())
                .child(
                    div()
                        .text_color(ui::count_ink(theme, added as u64, theme.success))
                        .child(format!("+{added}")),
                )
                .child(
                    div()
                        .text_color(ui::count_ink(theme, removed as u64, theme.danger))
                        .child(format!("−{removed}")),
                ),
        );
    let error = tool.result.as_deref().filter(|_| tool.is_error).map(|why| {
        div()
            .px_3()
            .py_1p5()
            .text_size(ui::META)
            .text_color(ui::ink(theme, theme.danger))
            .child(clip(why))
    });
    // A Write past the lines a card holds (`input_lines` gives one more than it draws).
    let cut = tool.name == "Write" && p.lines.len() > DIFF_LINES;
    let (body, rows) = diff_view::body(this, &tool.id, p, cx);
    let theme = cx.theme();
    let all = this.is_expanded(&diff_view::all_key(&tool.id));
    // Show all draws up to DIFF_LINES rows of a long Edit too.
    let cut = cut || (all && rows > DIFF_LINES);
    let key = diff_view::all_key(&tool.id);
    let foot = (rows > diff_view::MAX_ROWS || cut).then(|| {
        h_flex()
            .px_2()
            .h(px(28.))
            .gap_2()
            .border_t_1()
            .border_color(theme.border)
            .text_size(ui::META)
            .text_color(theme.muted_foreground)
            .when(rows > diff_view::MAX_ROWS, |d| {
                d.child(
                    Button::new(SharedString::from(format!("edit-all-{}", tool.id)))
                        .debug_selector(|| "edit-show-all".into())
                        .ghost()
                        .xsmall()
                        .label(if all {
                            "Show less".to_owned()
                        } else {
                            "Show all".to_owned()
                        })
                        .on_click(cx.listener(move |this, _, _, cx| this.toggle_tool(&key, cx))),
                )
            })
            .when(cut, |d| d.child("The rest of the file is in Changes."))
    });
    v_flex()
        .debug_selector(|| "edit-card".into())
        .w_full()
        .my_1()
        .rounded(ui::RADIUS)
        .border_1()
        .border_color(theme.border)
        .overflow_hidden()
        .child(head)
        .children(error)
        .when(!waits, |d| {
            d.child(
                div()
                    .bg(theme.background)
                    .font_family(theme.mono_font_family.clone())
                    .text_size(theme.mono_font_size)
                    .child(body),
            )
            .children(foot)
        })
        .into_any_element()
}

/// A copy button for `text`.
pub(super) fn copy(
    id: impl Into<gpui::ElementId>,
    text: impl Into<SharedString>,
) -> crate::ui::CopyButton {
    crate::ui::CopyButton::new(id).value(text).tooltip("Copy")
}

/// A reply's copy button. Every reply has one: its first words tell them apart.
pub(super) fn copy_reply(id: impl Into<gpui::ElementId>, text: &str) -> crate::ui::CopyButton {
    // What is copied is what is drawn: hidden bidi and zero-width characters as tokens (#129).
    let text = skyelab_core::hidden_text::reveal_markdown(text).into_owned();
    let first = super::timeline_text::first_words(&text);
    copy(id, text).accessibility_label(format!("Copy reply: {first}"))
}

/// The agent's stderr, collapsed to one line until opened.
pub(super) fn render_output<V: ItemsView>(
    this: &V,
    id: &str,
    text: &str,
    cx: &mut Context<V>,
) -> AnyElement {
    let text = &*skyelab_core::hidden_text::reveal(text);
    let theme = cx.theme();
    let open = this.is_expanded(id);
    let first = text
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_default()
        .to_owned();
    let key = id.to_owned();
    let header = h_flex()
        .id(SharedString::from(id.to_owned()))
        .role(gpui::accesskit::Role::Button)
        .aria_label(if first.is_empty() {
            "Agent output".to_owned()
        } else {
            format!("Agent output: {first}")
        })
        .aria_expanded(open)
        .min_h(px(28.))
        .gap_1p5()
        .px_1()
        .rounded(ui::RADIUS_MD)
        .cursor_pointer()
        .text_size(ui::BODY)
        .hover(|s| s.bg(theme.accent))
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_tool(&key, cx)))
        .child(
            div()
                .w(px(24.))
                .flex()
                .justify_center()
                .flex_shrink_0()
                .child(
                    Icon::new(SkyeIcon::CircleAlert)
                        .size_4()
                        .text_color(theme.danger),
                ),
        )
        .child(
            div()
                .flex_shrink_0()
                .font_weight(FontWeight::MEDIUM)
                .child("Agent output"),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(theme.mono_font_family.clone())
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(first),
        )
        .child(
            Icon::new(if open {
                SkyeIcon::ChevronDown
            } else {
                SkyeIcon::ChevronRight
            })
            .size_3()
            .text_color(theme.muted_foreground.opacity(0.7)),
        );
    v_flex()
        .w_full()
        .child(header)
        .when(open, |this| {
            this.child(
                div()
                    .ml_7()
                    .mt_1()
                    .mb_2()
                    .px_3()
                    .py_2()
                    .rounded(ui::RADIUS)
                    .bg(theme.muted)
                    .border_1()
                    .border_color(theme.border)
                    .font_family(theme.mono_font_family.clone())
                    .text_size(ui::META)
                    .text_color(theme.muted_foreground)
                    .child(clip(text)),
            )
        })
        .into_any_element()
}

/// The absolute file a call reads or changes (`file_path`, `notebook_path`), when its input names one.
pub(super) fn tool_path(tool: &ToolItem) -> Option<String> {
    ["file_path", "notebook_path"]
        .iter()
        .find_map(|k| tool.raw[*k].as_str())
        .filter(|p| std::path::Path::new(p).is_absolute())
        .map(str::to_owned)
}

/// The first argument's value, as T3 shows it (`ls crates`, not `"command": "ls crates"`); a file it touches as
/// [`ui::folder_path`] shows it (relative to the thread's folder `root`, `~/…` under `home`).
pub(super) fn tool_summary(
    tool: &ToolItem,
    root: Option<&std::path::Path>,
    home: Option<&std::path::Path>,
) -> String {
    // A file the call reads or changes: relative to the folder, as shell rows and edit cards show it.
    if let Some(path) = tool_path(tool) {
        return skyelab_core::hidden_text::reveal(&ui::folder_path(&path, root, home)).into_owned();
    }
    let first: String = tool
        .input
        .lines()
        .filter_map(|l| l.split_once(':').map(|(_, v)| v.trim()))
        // A nested list or object (`"questions": [`) says nothing; its first plain value does.
        .find(|v| !v.starts_with(['[', '{']))
        .unwrap_or_default()
        .trim_end_matches(',')
        .trim_matches('"')
        .chars()
        .take(80)
        .collect();
    skyelab_core::hidden_text::reveal(&first).into_owned()
}
