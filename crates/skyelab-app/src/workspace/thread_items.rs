//! How a thread's items look, shared by local (`ThreadView`) and remote (`RemoteThreadView`) thread tabs.

use super::ask_cards::{self, QuestionDraft};
use super::thread_model::{Item, Items, ToolItem};
use super::timeline_fold;
use super::timeline_text::{divider_text, limited_text};
use super::tool_cards;
pub(super) use super::tool_cards::{tool_path, tool_summary};
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::SkyeIcon;
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px,
};
use skyelab_agent::{Decision, DeltaKind};

/// Longest tool input or result shown when a row is expanded; the store keeps the whole text.
const TOOL_PREVIEW: usize = 4000;

pub(super) fn clip(s: &str) -> String {
    match s.char_indices().nth(TOOL_PREVIEW) {
        Some((at, _)) => format!("{}\n…", &s[..at]),
        None => s.to_owned(),
    }
}

#[cfg(test)]
thread_local! {
    static ROWS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many rows `render_item` has built on this thread, so tests can check a frame builds only visible rows.
#[cfg(test)]
pub(super) fn rows_built() -> usize {
    ROWS_BUILT.with(|n| n.get())
}

/// What the item renderer needs from a thread view, local or remote, so both draw items the same way.
pub(super) trait ItemsView: Sized + 'static {
    fn items(&self) -> &Items;
    fn is_expanded(&self, tool_id: &str) -> bool;
    fn toggle_tool(&mut self, tool_id: &str, cx: &mut Context<Self>);
    /// Whether an agent is there to answer a pending permission request.
    fn can_answer(&self, cx: &App) -> bool;
    /// Sends a prompt that never reached the agent again; `None` where the agent keeps every prompt.
    fn resend(&self) -> Option<super::timeline_menu::Resend<Self>> {
        None
    }
    fn answer(&mut self, id: &str, decision: Decision, window: &mut Window, cx: &mut Context<Self>);
    /// Whether a pending call to `tool` offers "Allow for this project" (a local thread's own agent).
    fn offers_project_rule(&self, _tool: &str) -> bool {
        false
    }
    /// The words "Allow `…` for this thread" would allow commands by, for a pending Codex shell ask that can take one.
    fn thread_prefix(&self, _a: &super::thread_model::ApprovalItem) -> Option<String> {
        None
    }
    /// Allows ask `id`, and later commands in this thread starting with `prefix`.
    fn allow_thread_prefix(
        &mut self,
        _id: &str,
        _prefix: &str,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
    }
    /// Opens the dialog that shows the project rule for ask `id` before saving it.
    fn allow_for_project(&mut self, _id: &str, _window: &mut Window, _cx: &mut Context<Self>) {}
    /// Stops the running turn instead of answering (T3 keeps Interrupt beside a pending ask).
    fn interrupt_turn(&mut self, window: &mut Window, cx: &mut Context<Self>);
    /// Shows `path` (a tool card's file) in the Changes tab. Remote tabs have no local files.
    fn open_path(&mut self, _path: &str, _cx: &mut Context<Self>) {}
    /// The local folder reply links resolve in; `None` (remote) links no paths and opens no file links.
    fn files_root(&self) -> Option<&std::path::Path> {
        None
    }
    /// The images a message with this shown text carried, while this tab still holds them.
    fn sent_images(&self, _text: &str) -> Option<&super::image_viewer::Sent> {
        None
    }
    /// Shows a file a reply links to in the Preview tab, at `line`.
    fn preview_path(&mut self, _path: &str, _line: Option<u32>, _cx: &mut Context<Self>) {}
    /// Scrolls to the card of the plan the agent wrote to `path` for review (false: none).
    fn reveal_plan(&mut self, _path: &str, _cx: &mut Context<Self>) -> bool {
        false
    }
    /// The checkpoint turn and changed files of the turn whose divider is row `done`.
    fn turn_files(&self, _done: usize) -> Option<(u32, &[super::turn_files::FileStat])> {
        None
    }
    /// Shows `path` (absolute) in the Changes tab, scoped to checkpoint turn `turn`.
    fn open_turn_file(&mut self, _turn: u32, _path: &std::path::Path, _cx: &mut Context<Self>) {}
    /// The find bar's query for row `ix` when it matches, and which of its matches is the current one.
    fn find_words(&self, _ix: usize) -> Option<(&str, Option<usize>)> {
        None
    }
    /// "Fork from here" on reply row `ix` (local threads with a row only).
    fn fork(&self, _ix: usize) -> Option<super::thread_extras::fork::ForkThread> {
        None
    }
    /// Whether AskUserQuestion answers can be sent from here.
    fn can_answer_questions(&self, _cx: &App) -> bool {
        false
    }
    /// Pending asks are answered in a panel docked on the composer (T3's): the timeline shows one line. Remote
    /// threads keep the cards.
    fn docks_asks(&self, _id: &str) -> bool {
        false
    }
    /// Whether tool `id`, with no result yet, may still get one (its turn's agent runs); else it shows interrupted.
    fn tool_live(&self, _id: &str) -> bool {
        true
    }
    /// The title of thread `id` when this thread delegated it (its Lineage), for a delegation row's link.
    fn child_title(&self, _id: i64) -> Option<SharedString> {
        None
    }
    /// Whether an agent process runs: a subagent can outlive its turn (Claude's background tasks), not its agent.
    fn agent_alive(&self) -> bool {
        true
    }
    fn draft(&self, _id: &str) -> Option<&QuestionDraft> {
        None
    }
    /// Picks option `option` (or [`ask_cards::OTHER`]) of question `q`.
    fn pick(
        &mut self,
        _id: &str,
        _q: usize,
        _option: usize,
        _multi: bool,
        _cx: &mut Context<Self>,
    ) {
    }
    /// The text field of question `q`'s "Other" answer.
    fn other_input(
        &mut self,
        _id: &str,
        _q: usize,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<gpui::Entity<crate::ui::TextInput>> {
        None
    }
    /// Whether files can go with a question's answer: only where the agent runs here (it gets their paths).
    fn can_attach_answer_files(&self, _cx: &App) -> bool {
        false
    }
    /// Opens the file picker for question `q`'s answer.
    fn attach_answer_files(&mut self, _id: &str, _q: usize, _cx: &mut Context<Self>) {}
    /// Drops file `ix` from question `q`'s answer.
    fn remove_answer_file(&mut self, _id: &str, _q: usize, _ix: usize, _cx: &mut Context<Self>) {}
    fn submit_answers(&mut self, _id: &str, _window: &mut Window, _cx: &mut Context<Self>) {}
    /// ExitPlanMode: approve the plan (the agent may start), or keep planning (it's told no).
    fn answer_plan(
        &mut self,
        id: &str,
        approve: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let d = if approve {
            Decision::AllowOnce
        } else {
            Decision::Deny
        };
        self.answer(id, d, window, cx)
    }
    fn message_menu(
        &mut self,
        _is_markdown: bool,
        _text: String,
        _at: gpui::Point<gpui::Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
    }
}

/// One row of a thread's item list, folded into its finished turn's header when the turn folds it.
#[cfg_attr(feature = "hotpath", hotpath::measure)]
pub(super) fn render_item<V: ItemsView>(
    this: &mut V,
    ix: usize,
    window: &mut Window,
    cx: &mut Context<V>,
) -> AnyElement {
    #[cfg(test)]
    ROWS_BUILT.with(|n| n.set(n.get() + 1));
    let _render = crate::debug_renders::count("timeline row");
    let row = timeline_fold::fold_row(this, ix, |this, cx| render_row(this, ix, window, cx), cx);
    super::find_marks::mark_row(this, ix, row, cx)
}

fn render_row<V: ItemsView>(
    this: &mut V,
    ix: usize,
    window: &mut Window,
    cx: &mut Context<V>,
) -> AnyElement {
    // The finished turn this row is the reply of: its time goes on the copy row; a folded turn's divider is its header.
    let reply_at = timeline_fold::reply_of(this.items(), ix).and_then(|d| match this.items()[d] {
        Item::Done { at_ms, .. } => at_ms,
        _ => None,
    });
    // The turn's "Worked for …" line is drawn above its work or its reply (`timeline_fold`): the divider row keeps only
    // its changed files.
    let divider_folded =
        matches!(this.items()[ix], Item::Done { .. }) && timeline_fold::headed(this.items(), ix);
    // Element ids by row key, not index: rows go in above others, and element state must stay with its row.
    let key = this.items().key(ix);
    let root = this.files_root().map(std::path::Path::to_path_buf);
    let files = super::turn_files::render(this, ix, cx);
    let theme = cx.theme();
    // T3's chat column: 736 wide, centered; rows 16 apart.
    let column = |child: AnyElement| {
        h_flex()
            .w_full()
            .justify_center()
            .px_6()
            .child(div().w_full().max_w(ui::CHAT_MAX_W).py_2().child(child))
            .into_any_element()
    };
    // Tool rows sit close together, like T3's work log.
    let tight = |child: AnyElement| {
        h_flex()
            .w_full()
            .justify_center()
            .px_6()
            .child(div().w_full().max_w(ui::CHAT_MAX_W).py_0p5().child(child))
            .into_any_element()
    };
    // The questions card is the one row that needs the view mutably (its answer fields), so only it is cloned.
    if let Some(Item::Approval(a)) = this.items().get(ix)
        && a.tool == skyelab_agent::QUESTION_TOOL
    {
        let a = a.clone();
        return column(ask_cards::render_questions(this, &a, window, cx));
    }
    let this: &V = this;
    let Some(item) = this.items().get(ix) else {
        return div().into_any_element();
    };
    match item {
        Item::Prompt(text) | Item::Steer(text) => {
            column(super::timeline_menu::prompt_row(this, ix, key, text, cx))
        }
        Item::Text(text) => column(super::timeline_menu::reply_row(
            this,
            ix,
            text,
            root.as_deref(),
            reply_at,
            window,
            cx,
        )),
        Item::Live {
            kind: DeltaKind::Text,
            text,
        } => super::timeline_text::streaming_row(this, ix, text, root.as_deref(), window, cx),
        Item::Live {
            kind: DeltaKind::Thinking,
            text,
        } => tight(tool_cards::render_thinking(
            this,
            &format!("thinking-{ix}"),
            text,
            true,
            cx,
        )),
        Item::Thinking { id, text } => {
            tight(tool_cards::render_thinking(this, id, text, false, cx))
        }
        Item::Todo(todos) => column(tool_cards::render_todo(todos, cx)),
        Item::Tool(tool) if tool_cards::is_shell(&tool.name) => {
            tight(super::shell_card::render_bash(this, tool, cx))
        }
        Item::Tool(tool)
            if tool_cards::is_edit(&tool.name) && tool.raw["file_path"].is_string() =>
        {
            tight(tool_cards::render_edit(this, tool, cx))
        }
        Item::Tool(tool) => match super::html_card::page_of(tool) {
            Some(page) => column(super::html_card::render(tool, page, window, cx)),
            None => tight(render_tool(this, tool, cx)),
        },
        Item::Subagent(s) => tight(super::subagent::render(this, s, cx)),
        Item::Approval(a) if a.tool == skyelab_agent::PLAN_TOOL => {
            column(ask_cards::render_plan(this, a, window, cx))
        }
        Item::Approval(a) if super::ask_approval::drawn_by_call(this, a) => {
            div().into_any_element()
        }
        Item::Approval(a) => column(ask_cards::render_approval(this, a, false, window, cx)),
        // A quiet history line (T3's work-log row); the docked banner is the loud one, with the actions.
        Item::Limit { resets_at } => column(
            h_flex()
                .debug_selector(|| "limit-row".into())
                .gap_1p5()
                .px_1()
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(
                    Icon::new(SkyeIcon::CircleAlert)
                        .size_3p5()
                        .text_color(ui::ink(theme, theme.warning)),
                )
                .child(limited_text(*resets_at, ui::now_ms() / 1000))
                .into_any_element(),
        ),
        Item::Notice { text, .. } => column(
            h_flex()
                .debug_selector(|| "notice-row".into())
                .gap_1p5()
                .px_1()
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child(Icon::new(SkyeIcon::Info).size_3p5())
                .child(text.clone())
                .into_any_element(),
        ),
        Item::Interrupted => column(
            div()
                .debug_selector(|| "interrupted-note".into())
                .px_1()
                .text_size(ui::META)
                .text_color(theme.muted_foreground)
                .child("(interrupted)")
                .into_any_element(),
        ),
        Item::Output { id, text } => tight(tool_cards::render_output(this, id, text, cx)),
        // The turn's fold header says it already.
        Item::Done { .. } if divider_folded => match files {
            Some(files) => column(files),
            None => div().into_any_element(),
        },
        Item::Done {
            is_error,
            duration_ms,
            cost_usd,
            usage,
            error,
            ..
        } => {
            let verb = skyelab_agent::timeline::cards::done_verb(*is_error, error.as_deref());
            let secs = *duration_ms as f64 / 1000.;
            let color = if verb == "Failed after" {
                ui::ink(theme, theme.danger)
            } else {
                theme.muted_foreground
            };
            let rule = || div().flex_1().h_px().bg(theme.border);
            column(
                v_flex()
                    .child(
                        h_flex()
                            .gap_3()
                            .py_1()
                            .text_size(ui::META)
                            .text_color(color)
                            .child(rule())
                            .child(divider_text(verb, secs, *usage, *cost_usd))
                            .child(rule()),
                    )
                    .children(files)
                    .into_any_element(),
            )
        }
    }
}

fn render_tool<V: ItemsView>(this: &V, tool: &ToolItem, cx: &mut Context<V>) -> AnyElement {
    let theme = cx.theme();
    let open = this.is_expanded(&tool.id);
    let live = tool.result.is_some() || this.tool_live(&tool.id);
    // SkyeLab's delegation tools read as actions, linking the child (as T3's own tools do).
    let ours = super::skyelab_tools::row(tool, this.tool_live(&tool.id), |id| this.child_title(id));
    let summary = match &ours {
        Some(r) => r
            .child
            .as_ref()
            .map(|c| c.1.to_string())
            .unwrap_or_default(),
        None => tool_summary(tool, this.files_root(), dirs::home_dir().as_deref()),
    };
    let name: SharedString = ours
        .as_ref()
        .map_or(&tool.name, |r| &r.label)
        .clone()
        .into();
    let full_path = tool_path(tool);
    let state = match super::shell_card::call_status(this.items(), tool, live) {
        s if s.is_empty() && tool.is_error => "error".to_owned(),
        s => s,
    };
    let id = tool.id.clone();
    let (icon, icon_color) = match (&tool.result, tool.is_error) {
        (None, _) => super::shell_card::open_icon(this.items(), tool, live, theme),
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
            |d, (id, title)| d.child(super::skyelab_tools::child_link(id, title, theme)),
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
