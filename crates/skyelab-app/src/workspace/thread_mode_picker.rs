//! The composer's permission-mode picker and the Full access confirm.

use super::*;

/// The mode's icon, T3's: a lock (asks), a clipboard (plans), a pen (edits go ahead), an open shield (nothing asks).
fn mode_icon(mode: skyelab_agent::Mode) -> SkyeIcon {
    use skyelab_agent::Mode;
    match mode {
        Mode::Default => SkyeIcon::Ask,
        Mode::Plan => SkyeIcon::ClipboardList,
        Mode::AcceptEdits => SkyeIcon::PenLine,
        Mode::Bypass => SkyeIcon::ShieldOff,
    }
}

/// What each permission mode is called in the composer, and what it does in one line (T3's popover copy).
pub(in crate::workspace) fn mode_label(mode: skyelab_agent::Mode) -> (&'static str, &'static str) {
    use skyelab_agent::Mode;
    match mode {
        Mode::Default => (
            "Ask",
            "Ask before commands and edits its rules don't allow.",
        ),
        Mode::Plan => ("Plan", "Read and plan only: no edits, no commands."),
        Mode::AcceptEdits => (
            "Accept edits",
            "Edits in this folder go ahead; anything else asks.",
        ),
        Mode::Bypass => (
            "Full access",
            "Nothing asks. Codex also leaves its sandbox.",
        ),
    }
}

/// The segment the popover opens on: `mode` when offered, else the first offered, else none.
fn landing(
    mode: skyelab_agent::Mode,
    offered: &[skyelab_agent::Mode],
) -> Option<skyelab_agent::Mode> {
    offered
        .iter()
        .find(|m| **m == mode)
        .or(offered.first())
        .copied()
}

#[cfg(test)]
#[test]
fn the_popover_lands_on_an_offered_mode() {
    use skyelab_agent::Mode;
    assert_eq!(landing(Mode::Plan, &Mode::ALL), Some(Mode::Plan));
    // Another machine's thread in Full access, which that machine never offers here.
    assert_eq!(
        landing(Mode::Bypass, &[Mode::Default, Mode::Plan]),
        Some(Mode::Default)
    );
    assert_eq!(landing(Mode::Plan, &[]), None, "its list hasn't arrived");
}

impl ThreadView {
    /// The modes this thread's picker offers: another machine's thread only that machine's (never Full access,
    /// which is turned on there).
    fn offered_modes(&self) -> Vec<skyelab_agent::Mode> {
        match &self.remote {
            Some(r) => r.modes.clone(),
            None => skyelab_agent::Mode::ALL.to_vec(),
        }
    }

    /// The thread's permission mode as the footer's last chip, T3's: the mode's icon and name, opening a popover
    /// with a "Permissions" heading, the modes as a row of icons and the picked one's name and what it does. Full
    /// access is drawn in the warning color. `compact` (a tight footer) keeps only the icon.
    pub(in crate::workspace) fn render_mode_picker(
        &self,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let (label, _) = mode_label(self.mode);
        if self.is_side_chat() {
            // Locked: text, not a button with no press (#211), and the tooltip says why.
            return h_flex()
                .id("permission-mode")
                .test_support()
                .role(gpui::accesskit::Role::Label)
                .aria_label(format!("Permissions: {label}"))
                .flex_shrink_0()
                .gap_1()
                .child(Icon::new(mode_icon(self.mode)).size_3())
                .when(!compact, |d| {
                    d.child(crate::workspace::shown_text::label("side-mode-text", label))
                })
                .tooltip(ui::Tooltip::text(super::super::side_chat::PLAN_ONLY))
                .into_any_element();
        }
        let view = cx.entity().downgrade();
        // The segment the keyboard lands on: the picked mode, else the first offered (another machine's thread may
        // be in a mode that machine doesn't offer here); none while that machine's list hasn't arrived.
        let offered = self.offered_modes();
        let land = landing(self.mode, &offered)
            .and_then(|m| skyelab_agent::Mode::ALL.iter().position(|a| *a == m))
            .and_then(|ix| self.mode_focus.get(ix).cloned());
        Button::new("permission-mode")
            .ghost()
            .xsmall()
            .icon(Icon::new(mode_icon(self.mode)))
            .when(!compact, |b| b.label(label))
            .accessibility_label(format!("Permissions: {label}"))
            // A thread keeps its own mode; Settings → Chat only sets where a new one starts.
            .tooltip("Permissions: this thread's own. New threads start as Settings → Chat says.")
            .disabled(self.read_only)
            .when(self.mode == skyelab_agent::Mode::Bypass, |b| {
                b.text_color(ui::ink(theme, theme.warning))
            })
            .dropdown_popover(gpui::Anchor::BottomRight, move |_, cx| {
                view.upgrade()
                    .map(|v| v.read(cx).render_mode_popover(&v, cx))
                    .unwrap_or_else(|| div().into_any_element())
            })
            .on_open_change(move |open, window, cx| {
                // Keyboard users land on the picked mode, as in a radio group.
                if let Some(h) = land.as_ref().filter(|_| *open) {
                    h.focus(window, cx);
                }
            })
            .into_any_element()
    }

    /// The permissions popover's body (T3's `ComposerPermissionsSection`): a pick sets the mode and closes it.
    fn render_mode_popover(&self, view: &gpui::Entity<Self>, cx: &gpui::App) -> AnyElement {
        let theme = cx.theme();
        let modes = self.offered_modes();
        let (label, tip) = mode_label(self.mode);
        let handles = modes
            .iter()
            .filter_map(|m| skyelab_agent::Mode::ALL.iter().position(|a| a == m))
            .filter_map(|ix| self.mode_focus.get(ix).cloned())
            .collect();
        let view = view.downgrade();
        let picks = modes.clone();
        let mut segments = ui::SegmentedControl::new("permission-modes")
            .accessibility_label("Permissions")
            .stretch()
            .selected(modes.iter().position(|m| *m == self.mode))
            .focus_handles(handles)
            .on_click(move |ix, window, cx| {
                if let Some(&mode) = picks.get(*ix) {
                    let _ = view.update(cx, |this, cx| this.set_mode(mode, cx));
                }
                window.dispatch_action(Box::new(ui::ClosePopover), cx);
            });
        for &mode in &modes {
            segments = segments.icon_only_item(mode_icon(mode), mode_label(mode).0);
        }
        v_flex()
            .debug_selector(|| "permission-popover".into())
            .w(px(272.))
            .gap_1p5()
            .child(
                div()
                    .text_size(ui::META)
                    .font_weight(gpui::FontWeight::MEDIUM)
                    .text_color(theme.muted_foreground)
                    .child("Permissions"),
            )
            .child(segments)
            .child(
                v_flex()
                    .gap_0p5()
                    .child(div().text_size(ui::BODY).child(label))
                    .child(
                        div()
                            .text_size(ui::META)
                            .text_color(theme.muted_foreground)
                            .child(tip),
                    ),
            )
            .into_any_element()
    }

    /// Full access was picked: say what it allows and ask before turning it on.
    pub(super) fn render_bypass_confirm(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.confirm_bypass {
            return None;
        }
        let actions = h_flex()
            .gap_2()
            .child(
                Button::new("confirm-bypass")
                    .danger()
                    .small()
                    .label("Turn on Full access")
                    .on_click(cx.listener(|this, _, _, cx| this.confirm_mode(true, cx))),
            )
            .child(
                Button::new("cancel-bypass")
                    .ghost()
                    .small()
                    .label(if self.mode == skyelab_agent::Mode::Plan {
                        "Keep planning"
                    } else {
                        "Keep asking"
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.confirm_mode(false, cx))),
            );
        Some(banner(
            "Give this thread's agent full access?",
            "It will run any command and change any file without asking, under this folder's account. A Codex \
             agent also leaves its sandbox: it can write outside the folder and use the network.",
            div()
                .debug_selector(|| "bypass-confirm".into())
                .child(actions),
            cx,
        ))
    }
}
