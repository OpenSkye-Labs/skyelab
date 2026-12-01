//! A new thread's checkout menu in the composer footer: this folder or a new worktree.

use super::thread::ThreadView;
use crate::ui;
use crate::ui::ActiveTheme as _;
use crate::ui::Button;
use crate::ui::SkyeIcon;
use crate::ui::{Icon, h_flex, v_flex};
use gpui::{AnyElement, Context, div, prelude::*, px};

impl ThreadView {
    /// A new thread's checkout: where its agent will run, picked from a menu with one line on each choice.
    pub(super) fn render_checkout_menu(
        &self,
        label_shown: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        const CHOICES: [(bool, SkyeIcon, &str, &str); 2] = [
            (
                false,
                SkyeIcon::Folder,
                "Local checkout",
                "Runs in this folder, on the branch checked out now",
            ),
            (
                true,
                SkyeIcon::FolderGit2,
                "New worktree",
                "Runs in its own git worktree on a new skyelab/… branch; this folder stays as it is",
            ),
        ];
        let current = self.wt.use_worktree;
        let (_, icon, label, _) = CHOICES[usize::from(current)];
        let view = cx.entity().downgrade();
        Button::new("checkout-mode")
            .ghost()
            .xsmall()
            .icon(Icon::new(icon))
            .when(label_shown, |b| b.label(label))
            .dropdown_caret(true)
            .accessibility_label(format!("Checkout: {label}"))
            .tooltip(if label_shown {
                "Where this thread runs: here, or in a new git worktree".to_owned()
            } else {
                format!("Checkout: {label}. Where this thread runs: here, or in a new git worktree")
            })
            .disabled(self.read_only)
            .min_w_0()
            .dropdown_menu_with_anchor(gpui::Anchor::BottomLeft, move |mut menu, _, _| {
                menu = menu.checks_right().label("Run in");
                for (worktree, icon, label, tip) in CHOICES {
                    let view = view.clone();
                    let item = ui::PopupMenuItem::element(label, move |_, cx: &mut gpui::App| {
                        let theme = cx.theme();
                        v_flex()
                            .w(px(300.))
                            .py_0p5()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(Icon::new(icon).size_3p5())
                                    .child(label),
                            )
                            .child(
                                div()
                                    .pl(px(22.))
                                    .text_size(ui::META)
                                    .text_color(theme.muted_foreground)
                                    .child(tip),
                            )
                    })
                    .checked(worktree == current)
                    .on_click(move |_, _, cx| {
                        let _ = view.update(cx, |this, cx| {
                            if this.thread.is_none() && !this.starting {
                                this.wt.use_worktree = worktree;
                                cx.notify();
                            }
                        });
                    });
                    menu = menu.item(item);
                }
                menu
            })
            .into_any_element()
    }
}
