//! A permission request's card (T3's pending-approval row): the tool, what it wants to do, then the answers. A
//! file change shows as a diff, anything else as its description or escaped JSON (`ask_detail.rs`).

use super::ask_cards::waiting_row;
use super::ask_detail::{Detail, PREVIEW_LINES, Preview, detail, file_text, located, whole};
use super::diff_view;
use super::diff_viewer::DiffViewer;
use super::thread_items::{ItemsView, clip};
use super::thread_model::{ApprovalItem, Item};
use crate::ui;
use crate::ui::A11yScrollArea as _;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{
    AnyElement, App, Context, Focusable as _, FontWeight, IntoElement, SharedString, Window, div,
    prelude::*, px,
};
use skyelab_agent::Decision;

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

/// A permission request, T3's pending-approval row: what the tool wants to do in mono, then the answers. Once
/// decided it shrinks to one line saying what was decided.
pub(super) fn render_approval<V: ItemsView>(
    this: &V,
    a: &ApprovalItem,
    docked: bool,
    cx: &mut Context<V>,
) -> AnyElement {
    if a.decision.is_none() && !docked && this.docks_asks(&a.id) {
        return waiting_row(SkyeIcon::TriangleAlert, &a.tool, cx);
    }
    let theme = cx.theme();
    let shown_summary = summary_text(this, a);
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
                    .child(a.tool.clone()),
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
    let prefix = this.thread_prefix(a);
    let actions = if answerable {
        h_flex()
            .flex_wrap()
            .gap_2()
            .child(button("Allow once", "allow-once", Decision::AllowOnce).primary())
            .child(
                button(
                    "Allow for this thread",
                    "allow-thread",
                    Decision::AllowThread,
                )
                .outline()
                .tooltip(thread_allow_scope(&a.raw)),
            )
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
            .when(this.offers_project_rule(&a.tool), |d| {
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
            .child(button("Deny", "deny", Decision::Deny).ghost())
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
    // Said with the answers, so a screen reader user hears what they approve (#36): "Edit src/main.rs, +2 −1".
    let change = match &d {
        Detail::Diff(p) if a.tool == "Write" => format!(", {} lines", p.added),
        Detail::Diff(p) => format!(", +{} −{}", p.added, p.removed),
        _ => String::new(),
    };
    let line = command_title(a).unwrap_or(shown_summary);
    let said: String = line.chars().take(200).collect();
    let name = format!("{}: {said}{change}", a.tool);
    let shown = match d {
        Detail::Diff(p) => Some(approval_diff(a, p, this.files_root(), cx)),
        Detail::Json => Some(json_box(a, cx)),
        Detail::Note(note) => Some(
            div()
                .text_size(ui::META)
                .text_color(cx.theme().muted_foreground)
                .child(note)
                .into_any_element(),
        ),
        Detail::Nothing => None,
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
                .child(div().font_weight(FontWeight::MEDIUM).child(a.tool.clone()))
                .child(
                    div()
                        .text_size(ui::META)
                        .text_color(if answerable {
                            ui::ink(theme, theme.warning)
                        } else {
                            theme.muted_foreground
                        })
                        // With its agent gone it waits on nothing; the line under it says how to go on.
                        .child(if answerable {
                            "Waiting for approval"
                        } else {
                            "Not answered"
                        }),
                ),
        )
        .child(
            // A long command scrolls in place, as the JSON did, so the answers stay in view.
            div()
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
                .child(line),
        )
        .children(shown)
        .child(actions)
        .into_any_element()
}

/// The input as escaped JSON, scrolling past a few lines so the answers stay in view.
fn json_box<V: ItemsView>(a: &ApprovalItem, cx: &Context<V>) -> AnyElement {
    let theme = cx.theme();
    div()
        .id(SharedString::from(format!("approval-json-{}", a.id)))
        .max_h(px(DETAIL_MAX_H))
        .overflow_y_scroll()
        .a11y_scroll_area()
        .px_3()
        .py_2()
        .rounded(ui::RADIUS)
        .bg(theme.muted)
        .border_1()
        .border_color(theme.border)
        .font_family(theme.mono_font_family.clone())
        .text_size(ui::META)
        .child(clip(&a.input))
        .into_any_element()
}

/// A Write / Edit / MultiEdit as T3 shows a file change: its size, then the first lines as the edit card draws them
/// (a line between MultiEdit's edits), and when that is a part, "Showing N of M lines" with View all.
fn approval_diff<V: ItemsView>(
    a: &ApprovalItem,
    p: Preview,
    root: Option<&std::path::Path>,
    cx: &mut Context<V>,
) -> AnyElement {
    let theme = cx.theme();
    let mono = theme.mono_font_family.clone();
    let size = if a.tool == "Write" {
        h_flex().child(format!(
            "{} line{}",
            p.added,
            if p.added == 1 { "" } else { "s" }
        ))
    } else {
        h_flex()
            .gap_1()
            .child(
                div()
                    .text_color(ui::ink(theme, theme.success))
                    .child(format!("+{}", p.added)),
            )
            .child(
                div()
                    .text_color(ui::ink(theme, theme.danger))
                    .child(format!("−{}", p.removed)),
            )
    }
    .font_family(mono.clone())
    .text_size(ui::META)
    .text_color(theme.muted_foreground)
    .when(p.replace_all, |d| d.child("· replaces every match"));
    let (shown, total) = (p.lines.len(), p.lines.len() + p.more);
    let breaks = p.breaks;
    let key = format!("approval:{}:{shown}", a.id);
    // The file is read only when the card first draws (the diff is kept by its key).
    let d = diff_view::prepared(&key, &a.summary, || {
        let file = file_text(&a.summary, root);
        located(a, PREVIEW_LINES, file.as_deref()).map_or(p.lines, |l| l.lines)
    });
    let rows = (0..d.lines.len()).flat_map(|ix| {
        let divider = breaks
            .contains(&ix)
            .then(|| diff_view::break_line(theme).into_any_element());
        // Wrapped, never clipped: what a long line hides past the edge would still be written.
        let row = diff_view::line_row(&d, ix, true, theme).into_any_element();
        divider.into_iter().chain(std::iter::once(row))
    });
    let lines = div()
        .rounded(ui::RADIUS)
        .border_1()
        .border_color(theme.border)
        .overflow_hidden()
        .child(
            v_flex()
                .id(SharedString::from(format!("approval-diff-{}", a.id)))
                .debug_selector(|| "approval-diff".into())
                .max_h(px(DETAIL_MAX_H))
                .overflow_y_scroll()
                .a11y_scroll_area()
                .bg(theme.background)
                .font_family(mono.clone())
                .text_size(theme.mono_font_size)
                .children(rows),
        );
    let id = a.id.clone();
    // Said plainly whenever the card holds only a part: the rest is one click away, never just "not shown".
    let part = (p.more > 0).then(|| {
        h_flex()
            .gap_2()
            .text_size(ui::META)
            .text_color(theme.muted_foreground)
            .child(format!(
                "Showing {} of {} lines",
                thousands(shown),
                thousands(total)
            ))
            .child(
                Button::new(SharedString::from(format!("approval-view-all-{}", a.id)))
                    .debug_selector(|| "approval-view-all".into())
                    .ghost()
                    .xsmall()
                    .label("View all")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        let a = this.items().iter().find_map(|i| match i {
                            Item::Approval(a) if a.id == id => Some(a),
                            _ => None,
                        });
                        let root = this.files_root();
                        if let Some((path, change)) = a.and_then(|a| {
                            let file = file_text(&a.summary, root);
                            Some((a.summary.clone(), whole(a, file.as_deref())?))
                        }) {
                            view_all(path, change, window, cx);
                        }
                    })),
            )
    });
    v_flex()
        .gap_1()
        .child(size)
        .child(lines)
        .children(part)
        .into_any_element()
}

/// `2000` as `2,000`.
fn thousands(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The whole change in a dialog, so a 2,000-line Write is all there to read before it is allowed. The viewer has the
/// focus, so the keyboard reads it at once.
fn view_all(path: String, change: Preview, window: &mut Window, cx: &mut App) {
    let viewer = cx.new(|cx| DiffViewer::new(&path, change.lines, change.breaks, cx));
    let focus = viewer.focus_handle(cx);
    let height = window.viewport_size().height * 0.7;
    crate::ui::open_dialog(window, cx, move |dialog, _, _| {
        dialog.w(px(960.)).title(path.clone()).child(
            div()
                .debug_selector(|| "approval-view-all-dialog".into())
                .w_full()
                .h(height)
                .child(viewer.clone()),
        )
    });
    window.focus(&focus, cx);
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
