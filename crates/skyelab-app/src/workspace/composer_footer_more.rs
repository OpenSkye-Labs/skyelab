//! The composer footer's "…" menu: the chips with no room for their label (#252).

use super::thread::ThreadView;
use crate::ui;
use crate::ui::Button;
use crate::ui::Icon;
use crate::ui::SkyeIcon;
use gpui::{AnyElement, Context, SharedString, prelude::*};

impl ThreadView {
    /// The footer's "…" button, named after what it holds (T3's "More composer controls").
    pub(super) fn more_button(holds: String) -> Button {
        let name = match holds.is_empty() {
            true => "More footer controls".to_owned(),
            false => format!("More footer controls ({holds})"),
        };
        Button::new("footer-more")
            .ghost()
            .xsmall()
            .icon(Icon::new(SkyeIcon::Ellipsis))
            .accessibility_label(name.clone())
            .tooltip(name)
    }

    /// The "…" holding the chips with no room for their label (#252): the machine switcher and a draft's checkout.
    pub(super) fn render_more(
        &self,
        machine: Option<SharedString>,
        checkout: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let current = self.wt.use_worktree;
        let holds = machine
            .iter()
            .map(|m| format!("Machine: {m}"))
            .chain(checkout.then(|| {
                format!(
                    "Checkout: {}",
                    super::composer_checkout_menu::CHOICES[usize::from(current)].2
                )
            }))
            .collect::<Vec<_>>()
            .join(", ");
        let view = cx.entity().downgrade();
        // A started thread can't move machines: its item only names where it runs, as its chip does (#286).
        let draft = self.is_draft();
        Self::more_button(holds)
            .disabled(self.read_only && machine.is_none())
            .dropdown_menu_with_anchor(gpui::Anchor::BottomLeft, move |mut menu, _, _| {
                if let Some(m) = &machine {
                    menu = menu.item(
                        ui::PopupMenuItem::new(format!("Machines ({m})"))
                            .icon(Icon::new(SkyeIcon::Monitor))
                            .disabled(!draft)
                            .on_click(|e, window, cx| {
                                use crate::workspace::env_picker as env;
                                // A keyboard press has no point (0, 0): open it unanchored, as the palette does.
                                let action: Box<dyn gpui::Action> = match e {
                                    gpui::ClickEvent::Keyboard(_) => {
                                        Box::new(env::ToggleEnvironments)
                                    }
                                    _ => Box::new(env::ShowEnvironments::at(e.position())),
                                };
                                crate::workspace::dispatch(action, window, cx)
                            }),
                    );
                }
                if checkout {
                    if machine.is_some() {
                        menu = menu.separator();
                    }
                    menu = super::composer_checkout_menu::checkout_choices(
                        menu,
                        view.clone(),
                        current,
                    );
                }
                menu
            })
            .into_any_element()
    }
}
