//! A permission request's card (T3's pending-approval row): the tool, what it wants to do, then the answers. A
//! file change shows as a diff, anything else as its description or escaped JSON (`ask_detail.rs`).

#[path = "ask_approval_cut.rs"]
mod cut;
#[path = "ask_approval_diff.rs"]
mod diff;

use super::ask_cards::waiting_row;
use super::ask_detail::{Detail, PREVIEW_LINES, detail};
use super::thread_items::ItemsView;
use super::thread_model::{ApprovalItem, Item};
use crate::ui;
use crate::ui::A11yScrollArea as _;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{
    AnyElement, Context, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px,
};
use skyelab_agent::Decision;
use skyelab_core::hidden_text::reveal;

/// How tall an approval's diff or JSON gets before it scrolls (T3's `max-h-40`), so the answers stay in view.
const DETAIL_MAX_H: f32 = 160.;

/// The label a decided request keeps.
fn decided(d: Decision) -> &'static str {
    match d {
        Decision::AllowOnce => "Allowed once",
        Decision::AllowThread => "Allowed for this thread",
        Decision::Deny => "Denied",
        Decision::Withdrawn => "Withdrawn",
    }
}

/// What was decided, naming the rule that answered for the user, so an allow nobody clicked is never silent (empty
/// while it waits).
pub(super) fn decision_text(a: &ApprovalItem) -> String {
    match (a.decision, &a.rule) {
        (None, _) => String::new(),
        (Some(Decision::AllowThread), Some(rule)) => format!("Allowed for this thread · {rule}"),
        (Some(_), Some(rule)) => format!("Allowed by project rule · {rule}"),
        (Some(d), None) => decided(d).to_owned(),
    }
}

/// Whether approval `a` draws no row of its own because its call's row says it: answered (or waiting in the composer's
/// dock), and that row shows its status. A rule's allow keeps its own row while a folded turn hides the call's, so it
/// is never silent; a page card shows no status, so its ask keeps its row.
pub(super) fn drawn_by_call<V: ItemsView>(this: &V, a: &ApprovalItem) -> bool {
    hidden_ask(
        this.items(),
        a,
        |key| this.is_expanded(key),
        this.docks_asks(&a.id),
    )
}

/// [`drawn_by_call`] for `items`, given which fold keys are open and whether the dock holds `a`.
pub(super) fn hidden_ask(
    items: &super::thread_model::Items,
    a: &ApprovalItem,
    open: impl Fn(&str) -> bool,
    docked: bool,
) -> bool {
    use super::timeline_fold::{fold_key, folded_by};
    let Some(ci) = super::shell_card::call_of(items, a) else {
        return false;
    };
    let Item::Tool(call) = &items[ci] else {
        return false;
    };
    let call_shown = folded_by(items, ci).is_none_or(|done| open(&fold_key(items, done)));
    (call_shown || a.rule.is_none())
        && super::html_card::page_of(call).is_none()
        && (a.decision.is_some() || docked)
}

/// What a request's row says it touches: a file change's path relative to the thread's folder (`~/…` outside it),
/// anything else as asked.
fn summary_text<V: ItemsView>(this: &V, a: &ApprovalItem) -> String {
    let file = matches!(a.tool.as_str(), "Write" | "Edit" | "MultiEdit")
        && a.raw["file_path"].as_str() == Some(a.summary.as_str());
    if file {
        ui::folder_path(&a.summary, this.files_root(), dirs::home_dir().as_deref())
    } else {
        a.summary.clone()
    }
}

/// What a pending card draws in mono for a plain command (one [`detail`] shows without its JSON): the whole command
/// as sent, lines kept, so nothing past the one-line summary's clip goes unseen. `None` for anything else.
pub(super) fn command_title(a: &ApprovalItem) -> Option<String> {
    matches!(detail(a, 0), Detail::Note(_) | Detail::Nothing)
        .then(|| a.raw["command"].as_str().map(str::to_owned))?
}

/// Whether the card offers the answers that cover more than this one call (for this thread, a command prefix, for
/// this project): never for an input or tool name holding a hidden bidi or zero-width character (#129), which a
/// later call could hide differently. Allow once and Deny stay.
pub(super) fn wide_allows(a: &ApprovalItem) -> bool {
    use skyelab_core::hidden_text::{has_hidden, json_has_hidden};
    !json_has_hidden(&a.raw) && !has_hidden(&a.tool)
}

/// `decision` for ask `id`, with a thread allow made a one-time allow when the ask holds a hidden character, from any
/// client (a phone or another machine too): the desktop card doesn't offer it, and an agent's thread rule could cover a
/// later call that reads differently.
pub(in crate::workspace) fn narrowed(
    items: &crate::workspace::thread_model::Items,
    id: &str,
    decision: Decision,
) -> Decision {
    let hidden = items.iter().any(|i| {
        matches!(i, crate::workspace::thread_model::Item::Approval(a)
            if a.id == id && !wide_allows(a))
    });
    match decision {
        Decision::AllowThread if hidden => Decision::AllowOnce,
        d => d,
    }
}

/// A permission request, T3's pending-approval row: what the tool wants to do in mono, then the answers. Once
/// decided it shrinks to one line saying what was decided.
pub(super) fn render_approval<V: ItemsView>(
    this: &V,
    a: &ApprovalItem,
    docked: bool,
    window: &mut Window,
    cx: &mut Context<V>,
) -> AnyElement {
    if a.decision.is_none() && !docked && this.docks_asks(&a.id) {
        return waiting_row(SkyeIcon::TriangleAlert, &reveal(&a.tool), cx);
    }
    let theme = cx.theme();
    // Hidden bidi and zero-width characters are drawn as tokens wherever the card shows the agent's text (#129).
    let tool = reveal(&a.tool).into_owned();
    let shown_summary = reveal(&summary_text(this, a)).into_owned();
    let summary = div()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis_middle()
        .font_family(theme.mono_font_family.clone())
        .text_size(ui::META)
        .text_color(theme.muted_foreground)
        .child(shown_summary.clone());
    if let Some(d) = a.decision {
        let (icon, color) = match d {
            Decision::AllowOnce | Decision::AllowThread => {
                (SkyeIcon::Check, theme.muted_foreground)
            }
            Decision::Deny => (SkyeIcon::CircleAlert, theme.danger),
            Decision::Withdrawn => (SkyeIcon::CircleAlert, theme.muted_foreground),
        };
        return h_flex()
            .min_h(px(28.))
            .gap_1p5()
            .px_1()
            .text_size(ui::BODY)
            .child(
                div()
                    .w(px(24.))
                    .flex()
                    .justify_center()
                    .flex_shrink_0()
                    .child(Icon::new(icon).size_4().text_color(color)),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .font_weight(FontWeight::MEDIUM)
                    .child(tool.clone()),
            )
            .child(summary)
            .child(
                div()
                    .flex_shrink_0()
                    .text_size(ui::META)
                    .text_color(color)
                    .child(decision_text(a)),
            )
            .into_any_element();
    }
    let answerable = this.can_answer(cx);
    let theme = cx.theme();
    let button = |label: &'static str, key: &str, decision: Decision| {
        let id = a.id.clone();
        Button::new(SharedString::from(format!("{key}-{}", a.id)))
            .xsmall()
            .label(label)
            .on_click(
                cx.listener(move |this, _, window, cx| this.answer(&id, decision, window, cx)),
            )
    };
    let wide = wide_allows(a);
    let prefix = this.thread_prefix(a).filter(|_| wide);
    let actions = if answerable {
        h_flex()
            .flex_wrap()
            .gap_2()
            .child(
                button("Allow once", "allow-once", Decision::AllowOnce).primary(),
            )
            .when(wide, |d| {
                d.child(
                    button(
                        "Allow for this thread",
                        "allow-thread",
                        Decision::AllowThread,
                    )
                    .outline()
                    .tooltip(thread_allow_scope(&a.raw)),
                )
            })
            .when_some(prefix, |d, prefix| {
                let id = a.id.clone();
                d.child(
                    Button::new(SharedString::from(format!("allow-prefix-{}", a.id)))
                        .xsmall()
                        .outline()
                        .label(format!("Allow \"{prefix} …\" for this thread"))
                        .tooltip(format!(
                            "Commands starting with {prefix}, while this agent runs: one plain command each, never one \
                             that chains, pipes, substitutes or redirects"
                        ))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.allow_thread_prefix(&id, &prefix, window, cx)
                        })),
                )
            })
            .when(wide && this.offers_project_rule(&a.tool), |d| {
                let id = a.id.clone();
                d.child(
                    Button::new(SharedString::from(format!("allow-project-{}", a.id)))
                        .xsmall()
                        .outline()
                        .label("Allow for this project")
                        .tooltip(
                            "Save a rule for this project and account, shown before it is saved",
                        )
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.allow_for_project(&id, window, cx)
                        })),
                )
            })
            .child(
                button("Deny", "deny", Decision::Deny)
                    .ghost()
                    .when_some(this.ask_focus().filter(|_| docked), |b, h| b.track_focus(&h)),
            )
            .child(
                Button::new(SharedString::from(format!("interrupt-{}", a.id)))
                    .xsmall()
                    .ghost()
                    .label("Interrupt")
                    .tooltip(format!("Stop this turn instead ({})", crate::ui::keys("⌘.")))
                    .on_click(cx.listener(|this, _, window, cx| this.interrupt_turn(window, cx))),
            )
            .into_any_element()
    } else {
        div()
            .text_size(ui::META)
            .text_color(theme.muted_foreground)
            .child(
                "The agent isn't running, so this can't be answered. Send a message to continue.",
            )
            .into_any_element()
    };
    let d = detail(a, PREVIEW_LINES);
    let change = match &d {
        Detail::Diff(p) if a.tool == "Write" => format!(", {} lines", p.added),
        Detail::Diff(p) => format!(", +{} −{}", p.added, p.removed),
        _ => String::new(),
    };
    // A command with hidden characters shows whole, revealed: the one-line summary is clipped and collapses U+2028.
    let revealed = a.raw["command"]
        .as_str()
        .filter(|c| {
            !wide
                && !c
                    .chars()
                    .any(|ch| ch.is_control() && ch != '\n' && ch != '\t')
        })
        .map(|c| reveal(c).into_owned());
    let line = command_title(a).or(revealed).unwrap_or(shown_summary);
    // Never cut: a screen reader user approves what they heard, so a hidden tail would be a hidden command.
    let name = format!("{tool}: {line}{change}");
    // A long command scrolls in place, as the JSON does, so the answers stay in view; what it cuts off is said.
    let (command, command_cut) = {
        let cut = cut::cut(
            &format!("command-{}", super::ask_detail::ask_key(a)),
            window,
            cx,
        );
        let theme = cx.theme();
        let (rows, text_cut) = cut::text_rows(&line, "command");
        let fade_bg = ui::color::mix_oklab(theme.warning, theme.background, 0.08);
        let boxed = div()
            .relative()
            .overflow_hidden()
            .child(
                cut.measure(div())
                    .id(SharedString::from(format!("approval-command-{}", a.id)))
                    .debug_selector(|| "approval-command".into())
                    .test_support()
                    .role(gpui::accesskit::Role::Label)
                    .aria_label(name)
                    .max_h(px(DETAIL_MAX_H))
                    .overflow_y_scroll()
                    .a11y_scroll_area()
                    .font_family(theme.mono_font_family.clone())
                    .text_size(ui::BODY)
                    .children(rows),
            )
            .children(cut.fade("approval-command-fade", fade_bg));
        let title = format!("{tool} command");
        let note = cut::not_shown(
            &a.id,
            "command",
            text_cut.hidden(cut.below),
            move |_: &mut V, _, window, cx| {
                cut::view_all(title.clone(), cut::numbered(&line), Vec::new(), window, cx)
            },
            cx,
        );
        (boxed, note)
    };
    let (shown, shown_cut) = match d {
        Detail::Diff(p) => (
            Some(diff::approval_diff(a, p, this.files_root(), window, cx)),
            None,
        ),
        Detail::Json => {
            let (boxed, note) = json_box(a, window, cx);
            (Some(boxed), note)
        }
        Detail::Note(note) => (
            Some(
                super::shown_text::label(
                    format!("approval-note-{}", a.id),
                    reveal(&note).into_owned(),
                )
                .whitespace_normal()
                .text_size(ui::META)
                .text_color(cx.theme().muted_foreground)
                .into_any_element(),
            ),
            None,
        ),
        Detail::Nothing => (None, None),
    };
    let theme = cx.theme();
    v_flex()
        .debug_selector(|| "pending-approval".into())
        .w_full()
        .gap_2()
        .px_3()
        .py_2p5()
        .rounded(ui::RADIUS_LG)
        .bg(theme.warning.opacity(0.08))
        .border_1()
        .border_color(theme.warning.opacity(0.35))
        .child(
            h_flex()
                .gap_1p5()
                .text_size(ui::BODY)
                .child(
                    Icon::new(SkyeIcon::TriangleAlert)
                        .size_4()
                        .text_color(ui::ink(theme, theme.warning)),
                )
                .child(div().font_weight(FontWeight::MEDIUM).child(tool.clone()))
                .child(
                    div()
                        .text_size(ui::META)
                        .text_color(if answerable {
                            ui::ink(theme, theme.warning)
                        } else {
                            theme.muted_foreground
                        })
                        // With its agent gone it waits on nothing; the line under it says how to go on.
                        // A node, so a screen reader hears the card's state, not only its buttons (#211).
                        .child(ui::body_text(
                            SharedString::from(format!("approval-status-{}", a.id)),
                            if answerable {
                                "Waiting for approval"
                            } else {
                                "Not answered"
                            },
                        )),
                ),
        )
        .child(command)
        .when(!wide, |d| {
            d.child(
                super::shown_text::label(
                    "approval-hidden-warning",
                    "This input contains hidden characters (shown as ⟪…⟫) that can make it read as something else. \
                     Check it before you allow it.",
                )
                .whitespace_normal()
                .text_size(ui::META)
                .font_weight(FontWeight::MEDIUM)
                .text_color(ui::ink(theme, theme.warning)),
            )
        })
        .children(shown)
        // Right above the answers: what the boxes don't show.
        .children(command_cut)
        .children(shown_cut)
        .child(actions)
        .into_any_element()
}

/// The input as escaped JSON, scrolling past a few lines so the answers stay in view, and what it doesn't show.
fn json_box<V: ItemsView>(
    a: &ApprovalItem,
    window: &mut Window,
    cx: &mut Context<V>,
) -> (AnyElement, Option<AnyElement>) {
    let cut = cut::cut(
        &format!("json-{}", super::ask_detail::ask_key(a)),
        window,
        cx,
    );
    let theme = cx.theme();
    let (rows, text_cut) = cut::text_rows(&a.input, "json");
    let boxed = div()
        .relative()
        .overflow_hidden()
        .px_3()
        .py_2()
        .rounded(ui::RADIUS)
        .bg(theme.muted)
        .border_1()
        .border_color(theme.border)
        .child(
            cut.measure(div())
                .id(SharedString::from(format!("approval-json-{}", a.id)))
                .debug_selector(|| "approval-json".into())
                .max_h(px(DETAIL_MAX_H))
                .overflow_y_scroll()
                .a11y_scroll_area()
                .font_family(theme.mono_font_family.clone())
                .text_size(ui::META)
                .children(rows),
        )
        .children(cut.fade("approval-json-fade", theme.muted))
        .into_any_element();
    let below = cut.below;
    let (title, input) = (format!("{} input", reveal(&a.tool)), a.input.clone());
    let note = cut::not_shown(
        &a.id,
        "json",
        text_cut.hidden(below),
        move |_: &mut V, _, window, cx| {
            cut::view_all(title.clone(), cut::numbered(&input), Vec::new(), window, cx)
        },
        cx,
    );
    (boxed, note)
}

/// What "Allow for this thread" covers, as its tooltip says it: a command allows only itself again (each agent's
/// thread allow is the exact command), anything else calls like it; neither outlives the agent or is saved.
pub(super) fn thread_allow_scope(raw: &serde_json::Value) -> &'static str {
    if raw["command"].is_string() {
        "Only this exact command, until this agent stops. Any other command still asks."
    } else {
        "Calls like this one, until this agent stops. Nothing is saved."
    }
}
