//! The cards that wait for the user: AskUserQuestion's questions (options, multi-select, "Other") and ExitPlanMode's
//! proposed plan. Their drafts live in the thread view (`thread_answers.rs`).

pub(super) use super::ask_approval::render_approval;
use super::ask_dock::option_mark;
use super::thread_items::ItemsView;
use super::thread_model::ApprovalItem;
use super::tool_cards::slot;
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::TestSupportExt as _;
use crate::ui::TextField;
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{
    AnyElement, Context, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px,
};
use skyelab_agent::Decision;
use skyelab_agent::timeline::cards::Question;
pub(super) use skyelab_agent::timeline::cards::questions;
use std::collections::BTreeSet;

/// The option index that means "Other" (typed text) in a question draft.
pub(super) const OTHER: usize = usize::MAX;

/// An unanswered AskUserQuestion's picks: per question, the option indexes (or [`OTHER`]) chosen.
#[derive(Default)]
pub(super) struct QuestionDraft {
    pub(super) picked: Vec<BTreeSet<usize>>,
    pub(super) other: Vec<Option<gpui::Entity<crate::ui::TextInput>>>,
    /// Files attached to each question's answer (T3's question attachments); the agent gets their paths.
    pub(super) files: Vec<Vec<std::path::PathBuf>>,
    /// The docked panel's question (T3 shows one at a time) and each question's answer typed in the composer, which
    /// replaces its picks.
    pub(super) step: usize,
    pub(super) typed: Vec<String>,
}

/// The label an answered question or plan keeps.
fn settled_label(tool: &str, d: Decision) -> &'static str {
    match (tool, d) {
        (_, Decision::Withdrawn) => "Withdrawn",
        (skyelab_agent::QUESTION_TOOL, Decision::Deny) => "Skipped",
        (skyelab_agent::QUESTION_TOOL, _) => "Answered",
        (_, Decision::Deny) => "Kept planning",
        (_, _) => "Plan approved",
    }
}

/// An answered question row's text: the title drawn (with several questions, how many), the full text (every question
/// and its pick) for the hover and the name, and the label after it (`Answered: SQLite` for one question).
fn answered_text(qs: &[Question], settled: &str) -> (String, String, String) {
    let pair = |q: &Question| format!("{} → {}", q.question, q.picked.join(", "));
    let title = match qs {
        [one] => one.question.clone(),
        _ => format!("{} questions", qs.len()),
    };
    if qs.iter().all(|q| q.picked.is_empty()) {
        return (title.clone(), title, settled.to_owned());
    }
    let meta = match qs {
        [one] => format!("{settled}: {}", one.picked.join(", ")),
        _ => settled.to_owned(),
    };
    let full = qs.iter().map(pair).collect::<Vec<_>>().join("\n");
    (title, full, meta)
}

fn settled_row(
    a: &ApprovalItem,
    (title, full): (&str, &str),
    meta: &str,
    d: Decision,
    cx: &Context<impl ItemsView>,
) -> AnyElement {
    let theme = cx.theme();
    let color = match d {
        Decision::Withdrawn | Decision::Deny => theme.muted_foreground,
        _ => theme.success,
    };
    let full = SharedString::from(full.to_owned());
    h_flex()
        .min_h(px(28.))
        .gap_1p5()
        .px_1()
        .text_size(ui::BODY)
        .child(slot(SkyeIcon::Check, color))
        .child(
            // One line cut inside the column (#155); the whole question on hover and as its name.
            div()
                .id(SharedString::from(format!("settled-{}", a.id)))
                .role(gpui::accesskit::Role::Label)
                .aria_label(full.clone())
                .min_w_0()
                .font_weight(FontWeight::MEDIUM)
                .tooltip({
                    let full = full.clone();
                    move |window, cx| ui::Tooltip::new(full.clone()).build(window, cx)
                })
                .child(
                    super::shown_text::label(format!("settled-text-{}", a.id), title.to_owned())
                        .truncate(),
                )
                .test_support(),
        )
        .child(
            div()
                .flex_shrink_0()
                .max_w(gpui::relative(0.5))
                .overflow_hidden()
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(
                    super::shown_text::label(format!("settled-meta-{}", a.id), meta.to_owned())
                        .truncate(),
                ),
        )
        .into_any_element()
}

/// A pending ask's line in the timeline while the panel on the composer holds it.
pub(super) fn waiting_row(icon: SkyeIcon, label: &str, cx: &Context<impl ItemsView>) -> AnyElement {
    let theme = cx.theme();
    h_flex()
        .debug_selector(|| "waiting-row".into())
        .min_h(px(28.))
        .gap_1p5()
        .px_1()
        .text_size(ui::BODY)
        .child(slot(icon, ui::ink(theme, theme.warning)))
        .child(
            div()
                .font_weight(FontWeight::MEDIUM)
                .child(label.to_owned()),
        )
        .child(
            div()
                .text_size(ui::META)
                .text_color(ui::ink(theme, theme.warning))
                .child("Waiting for your answer below"),
        )
        .into_any_element()
}

pub(super) fn card(theme: &crate::ui::Theme) -> gpui::Div {
    v_flex()
        .w_full()
        .gap_2()
        .px_4()
        .py_3()
        .rounded(ui::RADIUS_XL)
        .border_1()
        .border_color(theme.border)
        .bg(theme.popover)
}

/// An AskUserQuestion input's questions as drawn: every text with hidden bidi and zero-width characters as tokens
/// (#129). Only for drawing: answers are built from the raw input, so the agent gets its own labels back.
pub(super) fn shown_questions(
    raw: &serde_json::Value,
) -> Vec<skyelab_agent::timeline::cards::Question> {
    use skyelab_core::hidden_text::reveal;
    let shown = |s: String| reveal(&s).into_owned();
    questions(raw)
        .into_iter()
        .map(|mut q| {
            q.header = shown(q.header);
            q.question = shown(q.question);
            q.options = q
                .options
                .into_iter()
                .map(|(l, d)| (shown(l), shown(d)))
                .collect();
            q.picked = q.picked.into_iter().map(shown).collect();
            q
        })
        .collect()
}

/// AskUserQuestion: each question with its options (radio or checkbox), plus "Other" with a text field; Submit
/// sends every answer.
pub(super) fn render_questions<V: ItemsView>(
    this: &mut V,
    a: &ApprovalItem,
    window: &mut Window,
    cx: &mut Context<V>,
) -> AnyElement {
    let qs = shown_questions(&a.raw);
    if let Some(d) = a.decision {
        let (title, full, meta) = answered_text(&qs, settled_label(&a.tool, d));
        return settled_row(a, (&title, &full), &meta, d, cx);
    }
    if this.docks_asks(&a.id) {
        return waiting_row(SkyeIcon::Info, "Question", cx);
    }
    let answerable = this.can_answer_questions(cx);
    let attachable = answerable && this.can_attach_answer_files(cx);
    let mut blocks = Vec::new();
    for (qi, q) in qs.iter().enumerate() {
        let picked = this
            .draft(&a.id)
            .and_then(|d| d.picked.get(qi).cloned())
            .unwrap_or_default();
        let other = if answerable && picked.contains(&OTHER) {
            this.other_input(&a.id, qi, window, cx)
        } else {
            None
        };
        let attach = attachable.then(|| {
            let files = this
                .draft(&a.id)
                .and_then(|d| d.files.get(qi).cloned())
                .unwrap_or_default();
            super::ask_files::answer_files(&a.id, qi, &files, cx).into_any_element()
        });
        let theme = cx.theme();
        let mut rows = Vec::new();
        let choices = q
            .options
            .iter()
            .enumerate()
            .map(|(i, (l, d))| (i, l.clone(), d.clone()))
            .chain(std::iter::once((OTHER, "Other".to_owned(), String::new())));
        for (oi, label, description) in choices {
            let on = picked.contains(&oi);
            let id = a.id.clone();
            let multi = q.multi;
            let mark = option_mark(on, q.multi, theme);
            rows.push(
                h_flex()
                    .id(SharedString::from(format!("opt-{}-{qi}-{oi}", a.id)))
                    .role(if q.multi {
                        gpui::accesskit::Role::CheckBox
                    } else {
                        gpui::accesskit::Role::RadioButton
                    })
                    .aria_label(if description.is_empty() {
                        label.clone()
                    } else {
                        format!("{label}, {description}")
                    })
                    .aria_toggled(on.into())
                    .debug_selector(move || format!("question-option-{qi}-{oi}"))
                    .items_start()
                    .gap_2p5()
                    .py_1p5()
                    .px_1p5()
                    .rounded(ui::RADIUS_MD)
                    .when(answerable, |d| {
                        d.cursor_pointer().hover(|s| s.bg(theme.accent))
                    })
                    .text_color(if on {
                        theme.foreground
                    } else {
                        theme.foreground.opacity(0.7)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.pick(&id, qi, oi, multi, cx)))
                    .child(div().h(px(20.)).flex().items_center().child(mark))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_size(ui::BODY)
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(label),
                            )
                            .when(!description.is_empty(), |d| {
                                d.child(
                                    div()
                                        .text_size(ui::MICRO)
                                        .text_color(theme.muted_foreground)
                                        .child(description),
                                )
                            }),
                    )
                    .into_any_element(),
            );
        }
        blocks.push(
            v_flex()
                .gap_1()
                .child(
                    h_flex()
                        .gap_2()
                        .text_size(ui::META)
                        .child(
                            div()
                                .px_1p5()
                                .rounded(ui::RADIUS_SM)
                                .bg(theme.secondary)
                                .text_color(theme.muted_foreground)
                                .child(q.header.clone()),
                        )
                        .when(q.multi, |d| {
                            d.child(div().text_color(theme.muted_foreground).child("Pick any"))
                        }),
                )
                .child(
                    div()
                        .text_size(ui::BODY)
                        .text_color(theme.foreground.opacity(0.85))
                        .child(q.question.clone()),
                )
                .children(rows)
                .children(other.map(|input| {
                    div().pl_7().child(
                        TextField::new(&input)
                            .small()
                            .accessibility_label(format!("{} other answer", q.header)),
                    )
                }))
                .children(attach),
        );
    }
    let actions = if answerable {
        let (submit, skip) = (a.id.clone(), a.id.clone());
        Some(
            h_flex()
                .gap_2()
                .child(
                    Button::new(SharedString::from(format!("submit-{}", a.id)))
                        .xsmall()
                        .primary()
                        .label("Submit answers")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.submit_answers(&submit, window, cx)
                        })),
                )
                .child(
                    Button::new(SharedString::from(format!("skip-{}", a.id)))
                        .xsmall()
                        .ghost()
                        .label("Skip")
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.answer(&skip, Decision::Deny, window, cx)
                        })),
                )
                .into_any_element(),
        )
    } else if this.agent_alive() {
        Some(
            div()
                .text_size(ui::META)
                .text_color(cx.theme().muted_foreground)
                .child("Answer this in the thread on the machine that runs it.")
                .into_any_element(),
        )
    } else {
        // A local thread whose agent ended (a restart, a crash) before the answer: the line over the composer
        // already says so, once.
        None
    };
    let theme = cx.theme();
    card(theme)
        .debug_selector(|| "question-card".into())
        .gap_3()
        .child(
            h_flex()
                .gap_1p5()
                .text_size(ui::META)
                .text_color(ui::ink(theme, theme.info))
                .child(Icon::new(SkyeIcon::Info).size_3p5())
                .child("The agent has a question"),
        )
        .children(blocks)
        .children(actions)
        .into_any_element()
}

/// ExitPlanMode: the proposed plan as markdown, then Approve or Keep planning.
pub(super) fn render_plan<V: ItemsView>(
    this: &V,
    a: &ApprovalItem,
    window: &mut Window,
    cx: &mut Context<V>,
) -> AnyElement {
    let plan = a.raw["plan"].as_str().unwrap_or_default().to_owned();
    // T3's: titled by the plan's first heading, which then leaves the body; the menu has Copy, Download, Save.
    let title = skyelab_core::plan_text::title(&plan).unwrap_or_else(|| "Proposed plan".into());
    let menu = super::plan_menu::plan_menu(&a.id, &plan, this.files_root());
    let plan = skyelab_core::plan_text::without_title(&plan).to_owned();
    // Settled, it keeps the plan under its answer (T3's card stays): the call's row that held it is not drawn.
    if let Some(d) = a.decision {
        return v_flex()
            .gap_1()
            .child(
                h_flex()
                    .child(div().flex_1().min_w_0().child(settled_row(
                        a,
                        (&title, &title),
                        settled_label(&a.tool, d),
                        d,
                        cx,
                    )))
                    .child(menu),
            )
            .child(div().pl_8().child(plan_body(this, a, &plan, window, cx)))
            .into_any_element();
    }
    let answerable = this.can_answer(cx);
    let actions = answerable.then(|| {
        let (yes, no) = (a.id.clone(), a.id.clone());
        h_flex()
            .debug_selector(|| "plan-actions".into())
            .gap_2()
            .child(
                Button::new(SharedString::from(format!("approve-{}", a.id)))
                    .xsmall()
                    .primary()
                    .label("Approve")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.answer_plan(&yes, true, window, cx)
                    })),
            )
            .child(
                Button::new(SharedString::from(format!("keep-{}", a.id)))
                    .xsmall()
                    .outline()
                    .label("Keep planning")
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.answer_plan(&no, false, window, cx)
                    })),
            )
    });
    let theme = cx.theme();
    card(theme)
        .debug_selector(|| "plan-card".into())
        .child(
            h_flex()
                .gap_1p5()
                .text_size(ui::BODY)
                .font_weight(FontWeight::MEDIUM)
                .child(
                    Icon::new(SkyeIcon::Map)
                        .size_4()
                        .text_color(theme.muted_foreground),
                )
                .child(div().min_w_0().truncate().child(ui::body_text(
                    SharedString::from(format!("plan-title-{}", a.id)),
                    title,
                )))
                // Like the other asks: it waits on the user, nothing runs.
                .when(answerable, |d| {
                    d.child(
                        div()
                            .debug_selector(|| "plan-waiting".into())
                            .font_weight(FontWeight::NORMAL)
                            .text_size(ui::META)
                            .text_color(ui::ink(theme, theme.warning))
                            .child(ui::body_text(
                                SharedString::from(format!("plan-status-{}", a.id)),
                                "Waiting for approval",
                            )),
                    )
                })
                .child(div().flex_1())
                .child(menu),
        )
        .child(plan_body(this, a, &plan, window, cx))
        .children(actions)
        .into_any_element()
}

/// The plan as markdown. A long one (T3's rule: over 20 lines or 900 characters) shows a capped preview with a fade
/// and Expand plan; open, it shows whole with Collapse plan. A short one always shows whole.
fn plan_body<V: ItemsView>(
    this: &V,
    a: &ApprovalItem,
    plan: &str,
    window: &mut Window,
    cx: &mut Context<V>,
) -> AnyElement {
    let long = plan.chars().count() > 900 || plan.lines().count() > 20;
    let key = format!("plan-expand:{}", super::ask_detail::ask_key(a));
    let cut = long && !this.is_expanded(&key);
    let md = super::timeline_text::markdown(
        SharedString::from(format!("plan-md-{}", a.id)),
        ("Plan", plan, false),
        (false, false, (false, false)),
        this.files_root(),
        None,
        window,
        cx,
    );
    let theme = cx.theme();
    let body = div()
        .id(SharedString::from(format!("plan-{}", a.id)))
        .relative()
        .text_size(ui::BODY)
        .when(cut, |d| d.max_h(px(416.)).overflow_hidden())
        .child(md)
        .when(cut, |d| {
            d.child(
                div()
                    .debug_selector(|| "plan-fade".into())
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .h(px(96.))
                    .bg(gpui::linear_gradient(
                        180.,
                        gpui::linear_color_stop(theme.popover.opacity(0.), 0.),
                        gpui::linear_color_stop(theme.popover.opacity(0.95), 1.),
                    )),
            )
        });
    let toggle = long.then(|| {
        h_flex().justify_center().child(
            Button::new(SharedString::from(format!("plan-expand-{}", a.id)))
                .debug_selector(|| "plan-expand".into())
                .xsmall()
                .outline()
                .label(if cut { "Expand plan" } else { "Collapse plan" })
                .on_click(cx.listener(move |this, _, _, cx| this.toggle_tool(&key, cx))),
        )
    });
    v_flex()
        .gap_2()
        .child(body)
        .children(toggle)
        .into_any_element()
}
