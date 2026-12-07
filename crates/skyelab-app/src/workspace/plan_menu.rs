//! The plan card's actions (T3's `ProposedPlanCard` menu): Copy, Download .md (a native save dialog) and, for a
//! thread with a local folder, Save to workspace: a new file in that folder, never over one without asking.

use crate::ui::toast::{self, Toast};
use crate::ui::{Button, PopupMenuItem};
use gpui::{
    AnyElement, AnyWindowHandle, App, ClipboardItem, IntoElement, SharedString, Window, prelude::*,
    px,
};
use skyelab_core::files::{Created, create_text, replace_text};
use skyelab_core::plan_text;
use std::path::{Path, PathBuf};

/// The "…" button whose menu holds the plan's actions. `root`: the thread's local folder, `None` on a remote thread.
pub(super) fn plan_menu(id: &str, plan: &str, root: Option<&Path>) -> AnyElement {
    let (plan, root) = (plan.to_owned(), root.map(Path::to_path_buf));
    Button::new(SharedString::from(format!("plan-menu-{id}")))
        .debug_selector(|| "plan-menu".into())
        .ghost()
        .xsmall()
        .icon(crate::ui::SkyeIcon::Ellipsis)
        .tooltip("Plan actions")
        .dropdown_menu_with_anchor(gpui::Anchor::TopRight, move |menu, _, _| {
            // Made when the menu opens, not on every draw of the card.
            let (copy, name) = (plan_text::for_file(&plan), plan_text::file_name(&plan));
            let (down, save) = (copy.clone(), copy.clone());
            let (down_name, save_name, root) = (name.clone(), name, root.clone());
            let menu = menu
                .item(
                    PopupMenuItem::new("Copy to clipboard").on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copy.clone()))
                    }),
                )
                .item(
                    PopupMenuItem::new("Download as markdown").on_click(move |_, window, cx| {
                        download(down.clone(), &down_name, window, cx)
                    }),
                );
            match root {
                Some(root) => menu.item(PopupMenuItem::new("Save to workspace").on_click(
                    move |_, window, cx| {
                        save_to(root.clone(), save_name.clone(), save.clone(), window, cx)
                    },
                )),
                None => menu,
            }
        })
        .into_any_element()
}

fn say(window: AnyWindowHandle, toast: Toast, cx: &mut gpui::AsyncApp) {
    let _ = window.update(cx, |_, window, cx| toast::push(window, toast, cx));
}

/// The native save dialog, in Downloads, named from the plan's title; it asks itself before replacing a file.
fn download(plan: String, name: &str, window: &mut Window, cx: &mut App) {
    let dir = dirs::download_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    let picked = cx.prompt_for_new_path(&dir, Some(name));
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        let path = match picked.await {
            Ok(Ok(Some(path))) => path,
            Ok(Ok(None)) | Err(_) => return, // cancelled
            Ok(Err(e)) => {
                return say(
                    handle,
                    Toast::error(format!("Couldn't open the save dialog: {e:#}")),
                    cx,
                );
            }
        };
        let wrote = cx
            .background_spawn(async move { std::fs::write(&path, plan).map(|()| path) })
            .await;
        say(
            handle,
            match wrote {
                Ok(path) => Toast::success(format!("Saved the plan to {}", path.display())),
                Err(e) => Toast::error(format!("Couldn't save the plan: {e}")),
            },
            cx,
        );
    })
    .detach(); // one small write; the window is held weakly
}

/// Writes the plan as `name` in the thread's folder `root`; a file already there is replaced only after Replace.
fn save_to(root: PathBuf, name: String, plan: String, window: &mut Window, cx: &mut App) {
    let handle = window.window_handle();
    cx.spawn(async move |cx| {
        let (r, n, p) = (root.clone(), name.clone(), plan.clone());
        let made = cx
            .background_spawn(async move { create_text(&r, Path::new(&n), &p) })
            .await;
        match made {
            Ok(Created::Written) => say(handle, saved(&name), cx),
            Ok(Created::Exists) => {
                let _ = handle.update(cx, |_, window, cx| {
                    ask_replace(root, name, plan, window, cx)
                });
            }
            Err(e) => say(
                handle,
                Toast::error(format!("Couldn't save the plan: {e:#}")),
                cx,
            ),
        }
    })
    .detach(); // one small write; the window is held weakly
}

fn saved(name: &str) -> Toast {
    Toast::success(format!("Saved {name} in the thread's folder"))
}

/// "Replace plan.md?": only Replace writes over it, and never through a link (`replace_text` checks again).
fn ask_replace(root: PathBuf, name: String, plan: String, window: &mut Window, cx: &mut App) {
    crate::ui::open_dialog(window, cx, move |dialog, _, _| {
        let (root, name, plan) = (root.clone(), name.clone(), plan.clone());
        dialog
            .w(px(440.))
            .title(format!("Replace {name}?"))
            .child(format!(
                "The thread's folder already has {name}. Replacing it writes the plan over that file."
            ))
            .footer(
                crate::ui::dialog_footer()
                    .child(crate::ui::dialog_cancel("plan-replace-cancel"))
                    .child(
                        Button::new("plan-replace-confirm")
                            .primary()
                            .small()
                            .label("Replace")
                            .on_click(move |_, window, cx| {
                                crate::ui::close_dialog(window, cx);
                                let (r, n, p) = (root.clone(), name.clone(), plan.clone());
                                let handle = window.window_handle();
                                cx.spawn(async move |cx| {
                                    let n2 = n.clone();
                                    let wrote = cx
                                        .background_spawn(async move {
                                            replace_text(&r, Path::new(&n2), &p)
                                        })
                                        .await;
                                    say(
                                        handle,
                                        match wrote {
                                            Ok(_) => saved(&n),
                                            Err(e) => Toast::error(format!(
                                                "Couldn't save the plan: {e:#}"
                                            )),
                                        },
                                        cx,
                                    );
                                })
                                .detach(); // one small write
                            }),
                    ),
            )
    });
}
