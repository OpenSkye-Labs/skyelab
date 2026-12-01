//! A generic tool call's timeline row (T3's work-log row): icon, name, argument, state, and its output when open.

use super::super::thread_model::ToolItem;
use super::{ItemsView, clip, tool_path, tool_summary};
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::SkyeIcon;
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{AnyElement, Context, FontWeight, IntoElement, SharedString, div, prelude::*, px};

pub(super) fn render_tool<V: ItemsView>(
    this: &V,
    tool: &ToolItem,
    cx: &mut Context<V>,
) -> AnyElement {
    let theme = cx.theme();
    let open = this.is_expanded(&tool.id);
    let live = tool.result.is_some() || this.tool_live(&tool.id);
    // SkyeLab's delegation tools read as actions, linking the child (as T3's own tools do).
    let ours =
        super::super::skyelab_tools::row(tool, this.tool_live(&tool.id), |id| this.child_title(id));
    // Claude's ToolSearch reads as the tools it loaded, by friendly name (#145).
    let search = super::super::skyelab_tools::tool_search(tool, this.tool_live(&tool.id));
    let summary = match (&ours, &search) {
        (Some(r), _) => r
            .child
            .as_ref()
            .map(|c| c.1.to_string())
            .unwrap_or_default(),
        (None, Some((_, loaded))) => loaded.clone(),
        (None, None) => tool_summary(tool, this.files_root(), dirs::home_dir().as_deref()),
    };
    let label = match (&ours, &search) {
        (Some(r), _) => &r.label,
        (None, Some((label, _))) => label,
        (None, None) => &tool.name,
    };
    let name: SharedString = skyelab_core::hidden_text::reveal(label).into_owned().into();
    let full_path = tool_path(tool).map(|p| skyelab_core::hidden_text::reveal(&p).into_owned());
    let state = match super::super::shell_card::call_status(this.items(), tool, live) {
        s if s.is_empty() && tool.is_error => "error".to_owned(),
        s => s,
    };
    // A child waiting on the user makes the call that waits on it say so, as the strip does (#145).
    let state = match ours.as_ref().and_then(|r| r.child.as_ref()) {
        Some((child, _)) => super::super::skyelab_tools::child_state(
            this.child_ask(*child),
            &state,
            tool.result.is_none(),
        ),
        None => state,
    };
    let id = tool.id.clone();
    let (icon, icon_color) = match (&tool.result, tool.is_error) {
        (None, _) => super::super::shell_card::open_icon(this.items(), tool, live, theme),
        (Some(_), true) => (SkyeIcon::CircleAlert, theme.danger),
        (Some(_), false) => (SkyeIcon::Check, theme.muted_foreground),
    };
    // T3's work-log row: 24 px icon slot, the tool's name, its argument in mono, a chevron that turns when open.
    let header = h_flex()
        .id(SharedString::from(format!("tool-{}", tool.id)))
        .role(gpui::accesskit::Role::Button)
        .aria_label(match (summary.is_empty(), state.is_empty()) {
            (true, true) => name.to_string(),
            (true, false) => format!("{name}, {state}"),
            (false, true) => format!("{name}: {summary}"),
            (false, false) => format!("{name}: {summary}, {state}"),
        })
        .aria_expanded(open)
        .min_h(px(28.))
        .gap_1p5()
        .px_1()
        .rounded(ui::RADIUS_MD)
        .cursor_pointer()
        .text_size(ui::BODY)
        .hover(|s| s.bg(theme.accent))
        .when_some(full_path, |d, full| d.tooltip(ui::Tooltip::text(full)))
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_tool(&id, cx)))
        .child(
            div()
                .w(px(24.))
                .flex()
                .justify_center()
                .flex_shrink_0()
                .child(Icon::new(icon).size_4().text_color(icon_color)),
        )
        .child(
            div()
                .flex_shrink_0()
                .font_weight(FontWeight::MEDIUM)
                .child(name.clone()),
        )
        .when_some(
            ours.as_ref().and_then(|r| r.child.clone()),
            |d, (id, title)| d.child(super::super::skyelab_tools::child_link(id, title, theme)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                // A path keeps its end, the part that tells rows apart.
                .text_ellipsis_middle()
                .font_family(theme.mono_font_family.clone())
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .when(ours.is_none(), |d| d.child(summary)),
        )
        .when(!state.is_empty(), |this| {
            this.child(
                div()
                    .text_size(ui::META)
                    .text_color(icon_color)
                    .child(state),
            )
        })
        .child(
            Icon::new(if open {
                SkyeIcon::ChevronDown
            } else {
                SkyeIcon::ChevronRight
            })
            .size_3()
            .text_color(theme.muted_foreground.opacity(0.7)),
        );
    let block = |label: &'static str, text: String| {
        v_flex()
            .gap_1()
            .child(
                div()
                    .text_size(ui::META)
                    .text_color(theme.muted_foreground)
                    .child(label),
            )
            .child(
                div()
                    .px_3()
                    .py_2()
                    .rounded(ui::RADIUS)
                    .bg(theme.muted)
                    .border_1()
                    .border_color(theme.border)
                    .font_family(theme.mono_font_family.clone())
                    .text_size(ui::META)
                    .text_color(theme.muted_foreground)
                    .child(text),
            )
    };
    v_flex()
        .w_full()
        .child(header)
        .when(open, |this| {
            this.child(
                v_flex()
                    .gap_2()
                    .ml_7()
                    .pt_1()
                    .pb_2()
                    .child(block(
                        "Input",
                        clip(
                            ours.as_ref()
                                .and_then(|r| r.input.as_deref())
                                .unwrap_or(&tool.input),
                        ),
                    ))
                    .children(tool.result.as_deref().map(|r| block("Result", clip(r)))),
            )
        })
        .into_any_element()
}
