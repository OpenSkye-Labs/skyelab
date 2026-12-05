//! Settings → About (T3's About): this build's version, Check now, and the sidebar pill's update actions.

use super::{Settings, widgets};
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::updates::{self, Step, UpdateStatus};
use crate::workspace::update_notice;
use gpui::{AnyElement, Context, prelude::*};

impl Settings {
    pub(super) fn render_about(&self, cx: &mut Context<Self>) -> AnyElement {
        let u = cx.try_global::<updates::Updates>();
        let status = u.map_or(UpdateStatus::Idle, |u| u.status.clone());
        let said = match &status {
            UpdateStatus::Idle => None,
            UpdateStatus::Checking => Some("Checking…".to_owned()),
            UpdateStatus::UpToDate => Some("SkyeLab is up to date.".to_owned()),
            UpdateStatus::NoRelease => Some("No release published yet.".to_owned()),
            UpdateStatus::Available { tag, .. } => Some(update_notice::headline(tag, None)),
            UpdateStatus::Updating { tag, step, .. } => {
                let mut said = update_notice::headline(tag, Some(step));
                // The percent the pill shows; the headline leaves it out.
                if let Step::Downloading {
                    done,
                    total: Some(t),
                } = step
                    && done < t
                {
                    said.push_str(&format!(" ({}%)", done * 100 / (*t).max(1)));
                }
                Some(said)
            }
            UpdateStatus::Failed(e) => Some(format!("Couldn't check: {e}")),
        }
        .map(|said| match update_notice::note(cx) {
            // A failure reads "couldn't …": its own sentence here.
            Some(note) => {
                let mut c = note.chars();
                let first = c.next().map(|f| f.to_uppercase().collect::<String>());
                format!("{said}. {}{}", first.unwrap_or_default(), c.as_str())
            }
            None => said,
        });
        let control = gpui::div()
            .flex()
            .flex_wrap()
            .justify_end()
            .items_center()
            .gap_1()
            .children(update_notice::actions(cx))
            .child(
                Button::new("about-check")
                    .outline()
                    .small()
                    .label("Check now")
                    .disabled(status == UpdateStatus::Checking)
                    .on_click(|_, _, cx| updates::check(true, cx)),
            );
        let version = widgets::setting(
            true,
            &format!("SkyeLab {}", env!("CARGO_PKG_VERSION")),
            &said.unwrap_or_else(|| "Releases come from GitHub.".to_owned()),
            control,
            cx,
        );
        let brand = widgets::row(false, cx)
            .gap_3()
            .child(ui::peek_mark(gpui::px(28.), cx.theme().foreground))
            .child(widgets::label(
                "Every folder on its own account",
                "SkyeLab binds each folder to one Claude, Codex, Cursor or Antigravity login and never starts an agent under another.",
                cx,
            ))
            .into_any_element();
        widgets::section(
            "About",
            "This build, and where releases come from.",
            [version, brand],
            cx,
        )
        .into_any_element()
    }
}
