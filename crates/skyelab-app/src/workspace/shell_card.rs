//! Shell commands, T3's command block: the command, how it ended, and its output with escape sequences dropped.

use super::thread_items::{ItemsView, clip};
use super::thread_model::{ApprovalItem, Item, ToolItem};
use super::tool_cards::chevron;
use crate::ui;
use crate::ui::A11yScrollArea as _;
use crate::ui::ActiveTheme as _;
use crate::ui::SkyeIcon;
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};
pub(super) use skyelab_agent::timeline::cards::{exit_status, plain_output};

/// A shell command, T3's command block: `$ command` in mono with how it ended; opened, its output in a scroll box.
pub(super) fn render_bash<V: ItemsView>(
    this: &V,
    tool: &ToolItem,
    cx: &mut Context<V>,
) -> AnyElement {
    let open = this.is_expanded(&tool.id);
    let theme = cx.theme();
    // Hidden bidi and zero-width characters drawn as tokens (#129): this row is often the only place a command shows.
    let command = tool.raw["command"].as_str().map_or_else(
        || tool.raw["command"].to_string(),
        |c| skyelab_core::hidden_text::reveal(c).into_owned(),
    );
    let status = exit_status(tool);
    let live = tool.result.is_some() || this.tool_live(&tool.id);
    let state = shell_status(this.items(), tool, live);
    let decision = shell_decision(this.items(), tool).filter(|_| open);
    let (icon, color) = match (&tool.result, &status) {
        (None, _) => open_icon(this.items(), tool, live, theme),
        (Some(_), Some(_)) => (SkyeIcon::CircleAlert, theme.danger),
        (Some(_), None) => (SkyeIcon::SquareTerminal, theme.muted_foreground),
    };
    let key = tool.id.clone();
    // A command can span lines (`node -e '…'`): the icon, `$` and chevron sit on its first line, each icon in a box
    // one line tall (#261).
    // The text's own line height (GPUI's default, 1.618 × the row's META size), so the row keeps its height.
    let line_h = gpui::rems(12. / 14. * 1.618);
    let first_line = move |el: AnyElement| h_flex().flex_shrink_0().h(line_h).child(el);
    let line = h_flex()
        .id(SharedString::from(format!("bash-{}", tool.id)))
        .role(gpui::accesskit::Role::Button)
        .aria_label(if state.is_empty() {
            format!("Shell command: {command}")
        } else {
            format!("Shell command: {command}, {state}")
        })
        .aria_expanded(open)
        .items_start()
        .gap_2()
        .px_3()
        .py_2()
        .cursor_pointer()
        .hover(|s| s.bg(theme.accent))
        .on_click(cx.listener(move |this, _, _, cx| this.toggle_tool(&key, cx)))
        .child(
            first_line(
                Icon::new(icon)
                    .size_3p5()
                    .text_color(color)
                    .into_any_element(),
            )
            .debug_selector(|| "bash-icon".into()),
        )
        .child(
            div()
                .debug_selector(|| "bash-prompt".into())
                .flex_shrink_0()
                .text_color(theme.muted_foreground)
                .child("$"),
        )
        .child(
            super::shown_text::label(format!("bash-command-{}", tool.id), command.clone())
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(theme.foreground.opacity(0.85)),
        )
        .children(status.map(|s| {
            div()
                .flex_shrink_0()
                .text_color(ui::ink(theme, theme.danger))
                .child(s)
        }))
        .when(!state.is_empty(), |d| {
            d.child(
                div()
                    .flex_shrink_0()
                    .text_color(if tool.result.is_none() {
                        color
                    } else {
                        theme.muted_foreground
                    })
                    .child(state),
            )
        })
        .child(first_line(chevron(open, cx).into_any_element()));
    let theme = cx.theme();
    let output = tool.result.as_deref().filter(|_| open).map(|r| {
        let text = plain_output(r);
        div()
            .id(SharedString::from(format!("bash-output-{}", tool.id)))
            .debug_selector(|| "bash-output".into())
            .max_h(px(256.))
            .overflow_y_scroll()
            .a11y_scroll_area()
            .px_3()
            .py_2()
            .border_t_1()
            .border_color(theme.border)
            .text_color(theme.muted_foreground)
            .children(decision.map(|d| div().pb_1().child(d)))
            .child(if text.trim().is_empty() {
                "(no output)".to_owned()
            } else {
                clip(text.trim_end())
            })
    });
    v_flex()
        .debug_selector(|| "bash-card".into())
        .w_full()
        .my_1()
        .rounded(ui::RADIUS)
        .border_1()
        .border_color(theme.border)
        .bg(theme.muted.opacity(0.5))
        .overflow_hidden()
        .font_family(theme.mono_font_family.clone())
        .text_size(ui::META)
        .child(line)
        .children(output)
        .into_any_element()
}

/// Whether call `tool` waits on an approval still open in its turn: it is drawn as waiting, not running.
pub(super) fn waits(items: &[Item], tool: &ToolItem) -> bool {
    tool.result.is_none() && approval_of(items, tool).is_some_and(|a| a.decision.is_none())
}

/// The icon of a call with no result: a warning clock while its ask waits, a muted one while it is [`queued`], a
/// spinner while it runs, an alert once its agent can't finish it.
pub(super) fn open_icon(
    items: &[Item],
    tool: &ToolItem,
    live: bool,
    theme: &crate::ui::Theme,
) -> (SkyeIcon, gpui::Hsla) {
    if waits(items, tool) {
        (SkyeIcon::Clock, ui::ink(theme, theme.warning))
    } else if live && queued(items, tool) {
        (SkyeIcon::Clock, theme.muted_foreground)
    } else if live {
        (SkyeIcon::LoaderCircle, theme.info)
    } else {
        (SkyeIcon::CircleAlert, theme.muted_foreground)
    }
}

/// Whether call `tool` comes after a call of its turn that waits on an approval, with no result or ask of its own:
/// Claude runs it only after that answer (and may ask for it in turn), so it hasn't started.
pub(super) fn queued(items: &[Item], tool: &ToolItem) -> bool {
    let Some(at) = items
        .iter()
        .position(|i| matches!(i, Item::Tool(t) if t.id == tool.id))
    else {
        return false;
    };
    let start = items[..at]
        .iter()
        .rposition(|i| matches!(i, Item::Prompt(_)))
        .map_or(0, |p| p + 1);
    tool.result.is_none()
        && approval_of(items, tool).is_none()
        && items[start..at]
            .iter()
            .any(|i| matches!(i, Item::Tool(t) if waits(items, t)))
}

/// Whether approval `a` may be for call `tool`: the same tool (or two shell tools) and the same input, or the same
/// command (Codex's ask carries more fields than its call).
fn same_call(a: &ApprovalItem, tool: &ToolItem) -> bool {
    let same_tool = a.tool == tool.name || (is_shell_tool(&a.tool) && is_shell_tool(&tool.name));
    same_tool
        && (a.raw == tool.raw
            || (a.raw["command"].is_string() && a.raw["command"] == tool.raw["command"]))
}

fn is_shell_tool(name: &str) -> bool {
    super::tool_cards::is_shell(name)
}

/// The turn around row `at` paired up: each permission ask with the earliest call before it in the turn that is the
/// same call and has no ask yet. Questions and plans keep their own rows.
fn turn_pairs(items: &[Item], at: usize) -> Vec<(usize, usize)> {
    let is_prompt = |i: &Item| matches!(i, Item::Prompt(_));
    let start = items[..at].iter().rposition(is_prompt).map_or(0, |p| p + 1);
    let end = items[at..]
        .iter()
        .position(is_prompt)
        .map_or(items.len(), |p| at + p);
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for ai in start..end {
        let Item::Approval(a) = &items[ai] else {
            continue;
        };
        if a.tool == skyelab_agent::QUESTION_TOOL || a.tool == skyelab_agent::PLAN_TOOL {
            continue;
        }
        let call = (start..ai).find(|&ti| {
            matches!(&items[ti], Item::Tool(t) if same_call(a, t))
                && !pairs.iter().any(|&(paired, _)| paired == ti)
        });
        pairs.extend(call.map(|ti| (ti, ai)));
    }
    pairs
}

/// The approval asked for call `tool` (see [`turn_pairs`]).
pub(super) fn approval_of<'a>(items: &'a [Item], tool: &ToolItem) -> Option<&'a ApprovalItem> {
    let at = items
        .iter()
        .position(|i| matches!(i, Item::Tool(t) if t.id == tool.id))?;
    let (_, ai) = turn_pairs(items, at)
        .into_iter()
        .find(|&(ti, _)| ti == at)?;
    match &items[ai] {
        Item::Approval(a) => Some(a),
        _ => None,
    }
}

/// The row of the call approval `a` was asked for (see [`turn_pairs`]).
pub(super) fn call_of(items: &[Item], a: &ApprovalItem) -> Option<usize> {
    let at = items
        .iter()
        .position(|i| matches!(i, Item::Approval(x) if x.id == a.id))?;
    turn_pairs(items, at)
        .into_iter()
        .find_map(|(ti, ai)| (ai == at).then_some(ti))
}

/// Whether approval `a` has a call row that can carry it.
pub(super) fn folded(items: &[Item], a: &ApprovalItem) -> bool {
    call_of(items, a).is_some()
}

/// A call's approval state: waiting while it waits, then what was decided and by which rule.
pub(super) fn ask_status(items: &[Item], tool: &ToolItem) -> Option<String> {
    let a = approval_of(items, tool)?;
    match a.decision {
        None if tool.result.is_none() => Some("waiting for approval".into()),
        None => None,
        Some(_) => Some(super::ask_approval::decision_text(a)),
    }
}

/// What a call's row says after its name: its approval's state when it has one, else `queued` behind another's
/// open approval, `running` / `interrupted` until it ends (`live`: its agent can still finish it), then nothing.
pub(super) fn call_status(items: &[Item], tool: &ToolItem, live: bool) -> String {
    match ask_status(items, tool) {
        Some(s) => s,
        None if tool.result.is_some() => String::new(),
        None if live && queued(items, tool) => "queued".into(),
        None if live => "running".into(),
        None => "interrupted".into(),
    }
}

/// A shell row's right end: how the command ended once it ran (#252: an allow there read like its outcome), else
/// [`call_status`]. A denied call keeps saying so.
pub(super) fn shell_status(items: &[Item], tool: &ToolItem, live: bool) -> String {
    match shell_decision(items, tool) {
        Some(_) => String::new(),
        None => call_status(items, tool, live),
    }
}

/// The allow a shell call that ran was given, for its opened details ([`shell_status`] leaves it out of the row).
pub(super) fn shell_decision(items: &[Item], tool: &ToolItem) -> Option<String> {
    let a = approval_of(items, tool)?;
    let allowed = matches!(
        a.decision,
        Some(skyelab_agent::Decision::AllowOnce | skyelab_agent::Decision::AllowThread)
    );
    (allowed && tool.result.is_some()).then(|| super::ask_approval::decision_text(a))
}

/// Whether `tool` is the ExitPlanMode call right before its plan's ask in its turn: the plan card is its row, so the call
/// draws none (no raw name or escaped plan, no "running" while it waits, no error once the turn is stopped).
pub(super) fn plan_call(items: &[Item], tool: &ToolItem) -> bool {
    if tool.name != skyelab_agent::PLAN_TOOL {
        return false;
    }
    let Some(at) = items
        .iter()
        .position(|i| matches!(i, Item::Tool(t) if t.id == tool.id))
    else {
        return false;
    };
    // The next plan row in its turn: a plan card pairs with the call right before it, not an earlier one.
    items[at + 1..]
        .iter()
        .take_while(|i| !matches!(i, Item::Prompt(_)))
        .find_map(|i| match i {
            Item::Approval(a) if a.tool == skyelab_agent::PLAN_TOOL => Some(true),
            Item::Tool(t) if t.name == skyelab_agent::PLAN_TOOL => Some(false),
            _ => None,
        })
        .unwrap_or(false)
}
