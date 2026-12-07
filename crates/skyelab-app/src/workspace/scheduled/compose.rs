//! "Schedule this prompt…": from a composer, the Scheduled tasks editor with its text and project.

use super::super::Workspace;
use super::super::thread::ThreadView;
use gpui::{Context, Window, actions};

actions!(skyelab, [SchedulePrompt]);

/// Opens Scheduled tasks with a new task holding this prompt and project.
#[derive(Clone, PartialEq, gpui::Action)]
#[action(namespace = skyelab, no_json)]
pub(crate) struct ScheduleText {
    pub prompt: String,
    pub project: i64,
}

impl ThreadView {
    pub(in crate::workspace) fn schedule_prompt(
        &mut self,
        _: &SchedulePrompt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Scheduled tasks run this machine's projects: another machine's project id names nothing here.
        if self.remote.is_some() {
            return;
        }
        let action = ScheduleText {
            // A chip's text stays out: the task may run under another account. Its name stays.
            prompt: self.plain_prompt(cx),
            project: self.project_id,
        };
        crate::workspace::dispatch(Box::new(action), window, cx);
    }
}

impl Workspace {
    pub(in crate::workspace) fn schedule_text(
        &mut self,
        a: &ScheduleText,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_scheduled_tasks(&super::super::OpenScheduledTasks, window, cx);
        let page = self.scheduled.clone();
        if let Some(page) = page {
            let prompt = a.prompt.clone();
            page.update(cx, |p, cx| {
                p.new_task(Some(prompt), Some(a.project), window, cx)
            });
        }
    }
}
