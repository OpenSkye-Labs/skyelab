//! How a subagent card looks: T3's work-log row for the Agent call (status icon, type, what it was asked, status and
//! time), opening to the calls it made and its report.

use super::{SubagentItem, SubagentStatus};
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::{Icon, h_flex, v_flex};
use crate::workspace::thread_items::{ItemsView, clip, tool_summary};
use gpui::{AnyElement, Context, FontWeight, SharedString, div, prelude::*, px};
use skyelab_core::hidden_text::reveal;

/// "Running · 4s", "Done · 1m 02s", "Failed".
pub fn status_text(s: &SubagentItem) -> String {
    let label = match s.status {
        SubagentStatus::Running => "Running",
        SubagentStatus::Done => "Done",
        SubagentStatus::Failed => "Failed",
        SubagentStatus::Stopped => "Stopped",
    };
    match s.duration_ms {
        Some(ms) => format!("{label} · {}", ui::elapsed(ms as i64)),
        None => label.to_owned(),
    }
}

/// The calls a subagent made, one row each: status, tool, what it touched (relative to `root`).
pub fn calls<V>(
    s: &SubagentItem,
    root: Option<&std::path::Path>,
    cx: &Context<V>,
) -> Vec<gpui::Div> {
    let theme = cx.theme();
    let mono = theme.mono_font_family.clone();
    let home = dirs::home_dir();
    s.tools
        .iter()
        .map(|t| {
            let (icon, color) = match (&t.result, t.is_error) {
                (None, _) => (SkyeIcon::LoaderCircle, theme.info),
                (Some(_), true) => (SkyeIcon::CircleAlert, theme.danger),
                (Some(_), false) => (SkyeIcon::Check, theme.muted_foreground),
            };
            h_flex()
                .min_h(px(24.))
                .gap_1p5()
                .text_size(ui::META)
                .child(slot(icon, color))
                .child(
                    div()
                        .flex_shrink_0()
                        .font_weight(FontWeight::MEDIUM)
                        .child(reveal(&t.name).into_owned()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(mono.clone())
                        .text_color(theme.muted_foreground)
                        .child(tool_summary(t, root, home.as_deref())),
                )
        })
        .collect()
}

/// Its final report, once it is no longer running.
pub fn report<V>(s: &SubagentItem, cx: &Context<V>) -> Option<gpui::Div> {
    let theme = cx.theme();
    s.summary
        .as_deref()
        .filter(|_| s.status != SubagentStatus::Running)
        .map(|r| {
            div()
                .mt_1()
                .px_3()
                .py_2()
                .rounded(ui::RADIUS)
                .bg(theme.muted)
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(clip(r))
        })
}

fn slot(icon: SkyeIcon, color: gpui::Hsla) -> gpui::Div {
    div()
        .w(px(24.))
        .flex()
        .justify_center()
        .flex_shrink_0()
        .child(Icon::new(icon).size_4().text_color(color))
}

pub fn render<V: ItemsView>(this: &V, s: &SubagentItem, cx: &mut Context<V>) -> AnyElement {
    // A running one whose agent is gone (it died, or was stopped) shows as stopped, not spinning.
    let cut;
    let s = if s.status == SubagentStatus::Running && !this.agent_alive() {
        cut = SubagentItem {
            status: SubagentStatus::Stopped,
            ..s.clone()
        };
        &cut
    } else {
        s
    };
    let theme = cx.theme();
    let open = this.is_expanded(&s.id);
    let (icon, color) = match s.status {
        SubagentStatus::Running => (SkyeIcon::LoaderCircle, theme.info),
        SubagentStatus::Done => (SkyeIcon::Check, theme.muted_foreground),
        SubagentStatus::Failed => (SkyeIcon::CircleAlert, theme.danger),
        SubagentStatus::Stopped => (SkyeIcon::CircleAlert, theme.muted_foreground),
    };
    let (id, chevron_id) = (s.id.clone(), s.id.clone());
    let name = format!("Subagent {}, {}", reveal(&s.kind), reveal(&s.description));
    // T3's: the card opens the subagent's timeline in a right-panel tab; the chevron still opens it in place
    // (a thread that can't show the panel, another machine's, opens it in place from the card too).
    let header = h_flex()
        .id(SharedString::from(format!("subagent-{}", s.id)))
        .role(gpui::accesskit::Role::Button)
        .aria_label(name.clone())
        .flex_1()
        .min_w_0()
        .min_h(px(32.))
        .gap_1p5()
        .px_1()
        .rounded(ui::RADIUS_MD)
        .cursor_pointer()
        .text_size(ui::BODY)
        .hover(|st| st.bg(theme.accent))
        .on_click(cx.listener(move |this, _, window, cx| {
            if !this.open_subagent(&id, window, cx) {
                this.toggle_tool(&id, cx)
            }
        }))
        .child(slot(icon, color))
        .child(
            div()
                .flex_shrink_0()
                .font_weight(FontWeight::MEDIUM)
                .child(format!("Subagent · {}", reveal(&s.kind))),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(theme.muted_foreground)
                .child(reveal(&s.description).into_owned()),
        )
        .child(
            div()
                .flex_shrink_0()
                .text_size(ui::META)
                .text_color(match s.status {
                    SubagentStatus::Running => ui::ink(theme, theme.info),
                    SubagentStatus::Failed => ui::ink(theme, theme.danger),
                    SubagentStatus::Done | SubagentStatus::Stopped => theme.muted_foreground,
                })
                .child(status_text(s)),
        );
    let chevron = Button::new(SharedString::from(format!("subagent-calls-{}", s.id)))
        .ghost()
        .xsmall()
        .icon(if open {
            SkyeIcon::ChevronDown
        } else {
            SkyeIcon::ChevronRight
        })
        .tooltip(if open {
            "Hide calls"
        } else {
            "Show calls here"
        })
        .accessibility_label("Calls in place")
        .accessibility_expanded(open)
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_tool(&chevron_id, cx)));
    let header = h_flex()
        .gap_1()
        .child(header.test_support())
        .child(chevron);
    // While it runs, what it is doing now; folded, how many calls it made.
    let activity = match (s.status, open) {
        (SubagentStatus::Running, false) => s.activity.as_deref().map(|a| reveal(a).into_owned()),
        (_, false) if !s.tools.is_empty() => Some(match s.tools.len() {
            1 => "1 tool call".to_owned(),
            n => format!("{n} tool calls"),
        }),
        _ => None,
    };
    v_flex()
        .debug_selector(|| "subagent-card".into())
        .w_full()
        .p_1()
        .rounded(ui::RADIUS_LG)
        .border_1()
        .border_color(theme.border)
        .child(header)
        .children(activity.map(|a| {
            div()
                .pl(px(34.))
                .pb_1()
                .truncate()
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(a)
        }))
        .when(open, |el| {
            el.child(
                v_flex()
                    .debug_selector(|| "subagent-calls".into())
                    .pl_2()
                    .pb_1()
                    .children(calls(s, this.files_root(), cx))
                    .children(report(s, cx)),
            )
        })
        .into_any_element()
}
