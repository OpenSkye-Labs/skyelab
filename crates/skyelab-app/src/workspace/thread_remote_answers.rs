//! A remote thread's Interrupt and answers, sent to its machine (the rows update when that machine's events come
//! back), and its header's machine pill.

use crate::workspace::thread::ThreadView;
use gpui::Context;
use skyelab_client::Pending;

impl ThreadView {
    /// The header's "On <machine>" pill, its dot the connection's state (T3's ProjectEnvironmentBadge).
    pub(in crate::workspace) fn render_env_badge(
        &self,
        cx: &gpui::App,
    ) -> Option<gpui::AnyElement> {
        use crate::ui::ActiveTheme as _;
        use gpui::{IntoElement as _, ParentElement as _, Styled as _, div, px};
        let text = self.env_badge()?;
        let r = self.remote.as_ref()?;
        let theme = cx.theme();
        let dot = r.env.read(cx).state.color(theme);
        Some(
            crate::ui::h_flex()
                .flex_shrink_0()
                .gap_1p5()
                .px_2()
                .py_0p5()
                .rounded_md()
                .border_1()
                .border_color(theme.border)
                .text_xs()
                .child(div().size(px(6.)).rounded_full().bg(dot))
                .child(text)
                .into_any_element(),
        )
    }

    /// Interrupt (and Stop) on a remote thread: the other machine interrupts its turn.
    pub(in crate::workspace) fn remote_interrupt(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self
            .remote_thread_id()
            .filter(|_| self.remote_connected(cx))
        else {
            return;
        };
        let pending = self
            .remote
            .as_ref()
            .expect("has an id")
            .client
            .interrupt(id);
        if self.turn_running() {
            self.interrupt_pending(cx);
        }
        self.on_remote_reply(pending, cx, |_, (), _| {});
    }

    /// An answer to a permission request (or a plan) the remote agent waits on. The row updates when the agent's
    /// resolved event comes back from the other machine.
    pub(in crate::workspace) fn remote_answer(
        &mut self,
        id: &str,
        decision: skyelab_agent::Decision,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        use skyelab_protocol::PermissionAnswer as A;
        let answer = match decision {
            skyelab_agent::Decision::AllowOnce => A::AllowOnce,
            skyelab_agent::Decision::AllowThread => A::AllowThread,
            skyelab_agent::Decision::Deny => A::Deny,
            skyelab_agent::Decision::Withdrawn => return Ok(()),
        };
        let thread = self.remote_answerable(cx)?;
        let pending = self
            .remote
            .as_ref()
            .expect("answerable")
            .client
            .answer_permission(thread, id, answer);
        self.on_remote_reply(pending, cx, |_, (), _| {});
        Ok(())
    }

    /// Every answer to an AskUserQuestion; the picks stay until the other machine says the agent took them.
    pub(in crate::workspace) fn remote_answer_questions(
        &mut self,
        id: &str,
        answers: Vec<Vec<String>>,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let thread = self.remote_answerable(cx)?;
        let link = self.remote.as_ref().expect("answerable");
        if !link.env.read(cx).speaks(4) {
            return Err(format!(
                "{} runs an older SkyeLab without question answers",
                link.host
            ));
        }
        let pending = link.client.answer_questions(thread, id, answers);
        let id = id.to_owned();
        self.on_remote_reply(pending, cx, move |this, (), _| {
            this.drafts.remove(&id);
        });
        Ok(())
    }

    fn remote_answerable(&self, cx: &gpui::App) -> Result<i64, String> {
        let id = self.remote_thread_id().ok_or("the thread hasn't started")?;
        match self.remote_connected(cx) {
            true => Ok(id),
            false => Err("not connected to the thread's machine".into()),
        }
    }

    fn on_remote_reply<T: 'static>(
        &mut self,
        pending: Pending<T>,
        cx: &mut Context<Self>,
        on_ok: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        cx.spawn(async move |this, cx| {
            let reply = pending.recv_async().await;
            let _ = this.update(cx, |this, cx| {
                match reply {
                    Ok(v) => on_ok(this, v, cx),
                    Err(e) => this.error = Some(e.to_string().into()),
                }
                cx.notify();
            });
        })
        .detach();
    }
}
