use super::super::{form::Kind, page::Pick};
use super::{Editor, ScheduledPage};
use crate::ui::{
    self, ActiveTheme as _, Button, Checkbox, PopupMenuItem, TextField, h_flex, v_flex,
};
use gpui::{AnyElement, Context, Focusable as _, div, prelude::*};
use skyelab_agent::Mode;

impl ScheduledPage {
    pub(super) fn render_editor(&self, e: &Editor, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let d = &e.draft;
        let field = |label: &str, control: AnyElement| {
            v_flex()
                .gap_1p5()
                .child(
                    div()
                        .text_size(ui::META)
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(muted)
                        .child(label.to_owned()),
                )
                .child(control)
        };
        let page = cx.entity().downgrade();
        // `what` is the field it sits under: the button itself shows only the value.
        let menu =
            |id: &'static str, what: &str, label: String, items: Vec<(String, bool, Pick)>| {
                let page = page.clone();
                Button::new(id)
                    .outline()
                    .small()
                    .accessibility_label(format!("{what}: {label}"))
                    .label(label)
                    .dropdown_caret(true)
                    .dropdown_menu(move |mut menu, _, _| {
                        for (label, on, pick) in items.clone() {
                            let page = page.clone();
                            menu = menu.item(PopupMenuItem::new(label).checked(on).on_click(
                                move |_, window, cx| {
                                    let _ = page.update(cx, |this, cx| this.pick(pick, window, cx));
                                },
                            ));
                        }
                        menu
                    })
            };
        let project_name = d
            .project
            .and_then(|id| self.projects.iter().find(|p| p.id == id))
            .map_or_else(|| "Pick a project".to_owned(), |p| p.name.clone());
        let projects = self
            .projects
            .iter()
            .map(|p| (p.name.clone(), d.project == Some(p.id), Pick::Project(p.id)))
            .collect();
        let kinds = Kind::ALL
            .iter()
            .map(|&k| (k.label().to_owned(), d.kind == k, Pick::Kind(k)))
            .collect();
        let modes = Mode::ALL
            .iter()
            .map(|&m| {
                (
                    ScheduledPage::mode_label(m).to_owned(),
                    d.mode == m,
                    Pick::Mode(m),
                )
            })
            .collect();
        let places = [(false, "Local checkout"), (true, "New worktree")]
            .iter()
            .map(|&(w, l)| (l.to_owned(), d.worktree == w, Pick::Worktree(w)))
            .collect();
        let now = super::super::now_ms(cx);
        let schedule = d.kind.spec(e.value.read(cx).value().as_ref());
        let preview = super::super::next_run(&schedule, now).map_or_else(
            || "Enter a valid schedule".to_owned(),
            |at| {
                format!(
                    "Next run: {} · {}",
                    super::overview::clock(at, now),
                    super::until(now, at)
                )
            },
        );
        let where_label = if d.worktree {
            "New worktree"
        } else {
            "Local checkout"
        };
        v_flex()
            .id("sched-editor")
            .gap_4()
            .p_4()
            .rounded(ui::RADIUS_LG)
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .child(
                h_flex()
                    .gap_3().flex_wrap()
                    .child(
                        div().flex_1().child(field(
                            "Name",
                            TextField::new(&e.title)
                                .small()
                                .accessibility_label("Task name")
                                .into_any_element(),
                        )),
                    )
                    .child(field(
                        "Project",
                        menu("sched-project", "Project", project_name, projects).into_any_element(),
                    )),
            )
            .child(field(
                "Prompt",
                TextField::new(&e.prompt)
                    .accessibility_label("Task prompt")
                    .into_any_element(),
            ))
            .child(
                h_flex()
                    .gap_3().flex_wrap()
                    .items_end()
                    .child(field(
                        "Schedule",
                        menu("sched-kind", "Schedule", d.kind.label().to_owned(), kinds).into_any_element(),
                    ))
                    .child(
                        div().w(gpui::px(160.)).child(field(
                            if d.kind == Kind::Cron {
                                "Expression"
                            } else {
                                "Value"
                            },
                            TextField::new(&e.value)
                                .small()
                                .accessibility_label(if d.kind == Kind::Cron {
                                    "Cron expression"
                                } else {
                                    "Schedule value"
                                })
                                .into_any_element(),
                        )),
                    )
                    .child(div().pb_1().text_size(ui::META).text_color(muted).child(preview)),
            )
            .child(
                h_flex().gap_3().flex_wrap().items_end()
                    .child(field(
                        "Runs in",
                        menu("sched-where", "Runs in", where_label.to_owned(), places).into_any_element(),
                    ))
                    .child(field(
                        "Permissions",
                        menu("sched-mode", "Permissions", ScheduledPage::mode_label(d.mode).to_owned(), modes)
                            .into_any_element(),
                    ))
                    .child(
                        div().w(gpui::px(160.)).child(field(
                            "Model",
                            TextField::new(&e.model)
                                .small()
                                .accessibility_label("Task model")
                                .into_any_element(),
                        )),
                    ),
            )
            .when(d.mode == Mode::Bypass, |this| {
                this.child(
                    Checkbox::new("sched-bypass-confirm")
                        .checked(d.bypass_confirmed)
                        .label("Run this task with Full access: no permission checks, and nobody watching")
                        .on_click(cx.listener(|this, on: &bool, _, cx| {
                            let on = *on;
                            this.update_draft(|d| d.bypass_confirmed = on, cx)
                        })),
                )
            })
            .into_any_element()
    }

    pub(super) fn editor_footer(&self, e: &Editor, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let danger = ui::ink(theme, theme.danger);
        h_flex()
            .h(gpui::px(56.))
            .flex_shrink_0()
            .items_center()
            .px_6()
            .gap_2()
            .border_t_1()
            .border_color(theme.border)
            .child(
                div()
                    .id("sched-error")
                    .role(gpui::accesskit::Role::Alert)
                    .flex_1()
                    .min_w_0()
                    .text_size(ui::META)
                    .text_color(danger)
                    .children(e.error.clone()),
            )
            .child(
                Button::new("sched-cancel")
                    .ghost()
                    .small()
                    .label("Cancel")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.leave_editor(window, cx);
                    })),
            )
            .child(
                Button::new("sched-save")
                    .primary()
                    .small()
                    .label(if e.draft.id == 0 {
                        "Create task"
                    } else {
                        "Save changes"
                    })
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.save(cx);
                        if this.editor.is_none() {
                            this.open_pending(window, cx);
                            this.focus_handle(cx).focus(window, cx);
                        }
                    })),
            )
            .into_any_element()
    }
}
