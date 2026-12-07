//! Right-click context menu for timeline messages (user prompts and assistant replies).
//!
//! Drawn at the thread view level above the virtualized `list` (like `sidebar_snooze.rs`), never with
//! the old kit's `context_menu` inside a list row: a `deferred(anchored(..))` inside a GPUI `list` row opens
//! invisible and never paints.

use super::thread::ThreadView;
use super::thread_items::ItemsView;
use super::turn_files::minimap::markdown_plain;
use crate::ui::{PopupMenu, PopupMenuItem};
use gpui::{
    AnyElement, App, ClipboardItem, Context, DismissEvent, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, MouseButton, Pixels, Point, Subscription, Window,
    anchored, deferred, div, prelude::*, px,
};

type QuoteFn = Box<dyn Fn(&mut Window, &mut App)>;

struct MenuRequest {
    is_markdown: bool,
    text: String,
    at: Point<Pixels>,
    fallback_focus: FocusHandle,
    on_quote: Option<QuoteFn>,
}

struct OpenMenu {
    at: Point<Pixels>,
    menu: Entity<PopupMenu>,
    return_focus: Option<FocusHandle>,
    _dismiss: Subscription,
}

/// The open right-click menu for a thread view's timeline.
#[derive(Default)]
pub(in crate::workspace) struct TimelineMenu {
    open: Option<OpenMenu>,
}

impl TimelineMenu {
    /// Opens a message menu at window point `req.at`. `req.on_quote` is `Some` when the view accepts quotes.
    fn open<V: 'static>(
        &mut self,
        req: MenuRequest,
        on_dismiss: impl Fn(&mut V, &mut Context<V>) + 'static,
        window: &mut Window,
        cx: &mut Context<V>,
    ) {
        let return_focus = window.focused(cx);
        let action_ctx = return_focus.clone().unwrap_or(req.fallback_focus);
        let copy_text = shown(req.is_markdown, &req.text);
        let copy_plain = req
            .is_markdown
            .then(|| markdown_plain(&copy_text).trim_end().to_owned());
        let on_quote = req.on_quote;
        let menu =
            PopupMenu::build(window, cx, move |mut menu, _, _| {
                menu = menu.action_context(action_ctx).item(
                    PopupMenuItem::new("Copy message").on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copy_text.clone()));
                    }),
                );
                if let Some(plain) = copy_plain {
                    menu = menu.item(PopupMenuItem::new("Copy as plain text").on_click(
                        move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(plain.clone()));
                        },
                    ));
                }
                if let Some(quote) = on_quote {
                    menu = menu.item(
                        PopupMenuItem::new("Quote into composer")
                            .on_click(move |_, window, cx| quote(window, cx)),
                    );
                }
                menu
            });
        menu.focus_handle(cx).focus(window, cx);
        let _dismiss = cx.subscribe(&menu, move |this, _, _: &DismissEvent, cx| {
            on_dismiss(this, cx);
        });
        self.open = Some(OpenMenu {
            at: req.at,
            menu,
            return_focus,
            _dismiss,
        });
        cx.notify();
    }

    /// Closes the menu, restoring focus when it was still inside the menu. Returns whether it was open.
    pub(in crate::workspace) fn close<V: 'static>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> bool {
        let Some(open) = self.open.take() else {
            return false;
        };
        if open.menu.focus_handle(cx).contains_focused(window, cx)
            && let Some(prev) = open.return_focus
        {
            prev.focus(window, cx);
        }
        cx.notify();
        true
    }

    /// Clears the stored menu after `PopupMenu` already dismissed itself.
    pub(in crate::workspace) fn clear<V: 'static>(&mut self, cx: &mut Context<V>) {
        if self.open.take().is_some() {
            cx.notify();
        }
    }

    #[cfg(all(test, unix))]
    pub(in crate::workspace) fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// The open menu over everything, with an occluding backdrop that closes it on outside presses.
    pub(in crate::workspace) fn render<V: 'static>(
        &self,
        on_close: impl Fn(&mut V, &mut Window, &mut Context<V>) + 'static,
        cx: &mut Context<V>,
    ) -> Option<AnyElement> {
        let open = self.open.as_ref()?;
        let at = open.at;
        let menu = open.menu.clone();
        let on_close = std::rc::Rc::new(on_close);
        let left_close = on_close.clone();
        let right_close = on_close;
        Some(
            deferred(
                div()
                    .id("timeline-menu-backdrop")
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            left_close(this, window, cx);
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            right_close(this, window, cx);
                        }),
                    )
                    .child(
                        anchored()
                            .position(at)
                            .snap_to_window_with_margin(px(8.))
                            .child(
                                div()
                                    .debug_selector(|| "timeline-context-menu".into())
                                    .occlude()
                                    .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .on_mouse_down(MouseButton::Right, |_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .child(menu),
                            ),
                    ),
            )
            .with_priority(2)
            .into_any_element(),
        )
    }
}

/// Attaches a right-click handler to timeline message `key`'s element that opens the view's `TimelineMenu`.
pub(super) fn on_message<V: ItemsView, E: InteractiveElement>(
    el: E,
    is_markdown: bool,
    text: &str,
    key: u64,
    cx: &mut Context<V>,
) -> E {
    let text = text.to_owned();
    el.on_mouse_down(
        MouseButton::Right,
        cx.listener(move |this, e: &gpui::MouseDownEvent, window, cx| {
            cx.stop_propagation();
            this.message_menu(is_markdown, text.clone(), e.position, key, window, cx);
        }),
    )
}

/// Renders a user prompt / steer row with right-click context menu support.
pub(super) fn prompt_row<V: ItemsView>(
    this: &V,
    ix: usize,
    key: u64,
    text: &str,
    window: &mut Window,
    cx: &mut Context<V>,
) -> AnyElement {
    use crate::ui;
    use crate::ui::ActiveTheme as _;
    use crate::ui::TestSupportExt as _;
    use crate::ui::v_flex;
    use gpui::relative;
    let sent = this.sent(ix);
    let images = sent.map(|s| &s.images).filter(|i| !i.is_empty());
    // Its chips and images draw inside the bubble (T3's user message): an older "Attached:" line drops their names.
    let body = super::thread_find::prompt_body(this, ix, text);
    let chips = sent.and_then(|s| super::sent_message::chips(this, key, s, cx));
    let files = sent
        .and_then(|s| s.meta.as_ref())
        .map(|m| m.files.join(", "));
    let named = match files.as_deref() {
        _ if !body.is_empty() => &body,
        Some(files) if !files.is_empty() => files, // files alone: named by them
        _ => text,
    };
    // T3 folds a long message to 11rem behind a fade; find's reveal opens it (`thread_find::reveal_match`).
    let fold_key = format!("prompt:{key}");
    let long = long_prompt(&body);
    let folded = long && !this.is_expanded(&fold_key);
    let toggle = long.then(|| fold_toggle(key, folded, fold_key, cx));
    // A files-only message has no text: Copy takes its file names, as its bubble is named.
    let copied = if text.is_empty() { named } else { text };
    let shown_text = shown(false, copied);
    let first = super::timeline_text::first_words(&shown_text);
    let actions = actions(key, "prompt-actions", window, cx);
    let theme = cx.theme();
    let (bubble, muted) = (theme.secondary, theme.muted_foreground);
    v_flex()
        .w_full()
        .items_end()
        .gap_1p5()
        .group(MESSAGE)
        .child(on_message(
            v_flex()
                // Named for a screen reader, and AXShowMenu opens its menu (#168), as on the reply.
                .id(("prompt", key))
                // A bubble holding image buttons is a group: a label's children aren't reachable.
                .role(if images.is_some() || chips.is_some() || long {
                    gpui::accesskit::Role::Group
                } else {
                    gpui::accesskit::Role::Label
                })
                // From the text as drawn: a hidden character shows as its token (#129).
                .aria_label(format!(
                    "Prompt: {}",
                    super::timeline_text::first_words(&skyelab_core::hidden_text::reveal(named))
                ))
                .accessibility_id(format!("{}prompt-{key}", ui::MENU_ID_PREFIX))
                .debug_selector(|| "prompt-text".into())
                .max_w(relative(0.8))
                .p_3()
                .rounded(ui::RADIUS_XL)
                .bg(theme.secondary)
                .text_size(ui::BODY)
                .gap_2()
                .when(!body.is_empty(), |d| {
                    let words =
                        super::find_marks::prompt_text(&body, this.find_words(ix), theme.warning);
                    d.child(
                        div()
                            .debug_selector(|| "prompt-clip".into())
                            .relative()
                            .when(folded, |d| d.max_h(gpui::rems(11.)).overflow_hidden())
                            .child(words)
                            .when(folded, |d| d.child(fade(bubble))),
                    )
                })
                .children(chips)
                .children(images.map(|images| super::image_viewer::thumbnails(key, images, cx)))
                .children(toggle)
                .test_support(),
            false,
            copied,
            key,
            cx,
        ))
        .child(
            actions
                .text_color(muted)
                .children(this.items().sent_at(ix).map(ui::clock))
                .child(
                    super::tool_cards::copy(("copy-prompt", key), shown_text)
                        .accessibility_label(format!("Copy message: {first}")),
                )
                .children(
                    this.edit_from(ix)
                        .map(|a| super::thread_extras::edit_from::button(key, a)),
                ),
        )
        .when(
            this.resend().is_some()
                && skyelab_agent::timeline::cards::undelivered(this.items(), ix),
            |d| d.child(undelivered(key, text, cx)),
        )
        .into_any_element()
}

/// The hover group of a message row: its actions show while any of it is hovered.
const MESSAGE: &str = "message-row";

/// A message's actions row (copy, time, fork), T3's: hidden until its message is hovered or one of its controls has
/// the keyboard focus (`contains_focused` on the tracked handle, read from the last frame; a focus change redraws the
/// window). Faded out, never `invisible()`: it still paints and keeps its accessibility nodes, so a screen reader or
/// agent-desktop presses it without hovering.
fn actions(
    key: u64,
    selector: &'static str,
    window: &mut Window,
    cx: &mut App,
) -> gpui::Stateful<gpui::Div> {
    let focus = window
        .use_keyed_state(("message-actions", key), cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone();
    let focused = focus.contains_focused(window, cx);
    crate::ui::h_flex()
        .id(("message-actions", key))
        .track_focus(&focus)
        .gap_1()
        .text_size(crate::ui::META)
        .opacity(if focused { 1. } else { 0. })
        .group_hover(MESSAGE, |s| s.opacity(1.))
        // Tests find a revealed row by `<selector>-focused`.
        .debug_selector(|| match focused {
            true => format!("{selector}-focused"),
            false => selector.into(),
        })
}

/// Whether a prompt is taller than T3's folded height (11rem, about 8 lines in the bubble).
/// shortcut: estimates wrapping at 80 characters a line, as a row's height isn't known before layout; measure the
/// laid-out text if folds land visibly off.
pub(super) fn long_prompt(text: &str) -> bool {
    let lines = text.lines().map(|l| l.chars().count().div_ceil(80).max(1));
    lines.sum::<usize>() > 8
}

/// The fade over a folded prompt's last lines, drawn on the bubble's color.
fn fade(bg: gpui::Hsla) -> impl IntoElement {
    div()
        .absolute()
        .bottom_0()
        .left_0()
        .right_0()
        .h(gpui::rems(1.75))
        .bg(gpui::linear_gradient(
            180.,
            gpui::linear_color_stop(bg.opacity(0.), 0.),
            gpui::linear_color_stop(bg, 1.),
        ))
}

/// "Show full message" / "Show less" under a long prompt.
fn fold_toggle<V: ItemsView>(
    key: u64,
    folded: bool,
    fold_key: String,
    cx: &mut Context<V>,
) -> impl IntoElement + use<V> {
    crate::ui::h_flex().justify_end().child(
        crate::ui::Button::new(("prompt-fold", key))
            .debug_selector(|| "prompt-fold".into())
            .xsmall()
            .ghost()
            .label(if folded {
                "Show full message"
            } else {
                "Show less"
            })
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_tool(&fold_key, cx))),
    )
}

/// How a view sends a prompt again ([`ItemsView::resend`]).
pub(super) type Resend<V> = fn(&mut V, &str, &mut Window, &mut Context<V>);

/// The line under a prompt that never reached the agent (T3's status pill on the message), with Send again.
fn undelivered<V: ItemsView>(key: u64, text: &str, cx: &mut Context<V>) -> impl IntoElement {
    use crate::ui;
    use crate::ui::ActiveTheme as _;
    let theme = cx.theme();
    let text = text.to_owned();
    ui::h_flex()
        .debug_selector(|| "prompt-undelivered".into())
        .gap_1p5()
        .text_size(ui::META)
        .text_color(ui::ink(theme, theme.danger))
        .child(ui::Icon::new(ui::SkyeIcon::CircleAlert).size_3p5())
        .child("Not delivered")
        .child(
            ui::Button::new(gpui::SharedString::from(format!("send-again-{key}")))
                .debug_selector(|| "prompt-send-again".into())
                .xsmall()
                .ghost()
                .label("Send again")
                .tooltip("The agent never got this message: its turn was stopped before any reply")
                .on_click(cx.listener(move |this, _, window, cx| {
                    if let Some(send) = this.resend() {
                        send(this, &text, window, cx);
                    }
                })),
        )
}

/// Renders an assistant reply row with right-click context menu support.
pub(super) fn reply_row<V: ItemsView>(
    this: &V,
    ix: usize,
    text: &str,
    root: Option<&std::path::Path>,
    reply_at: Option<i64>,
    window: &mut Window,
    cx: &mut Context<V>,
) -> AnyElement {
    use crate::ui;
    use crate::ui::ActiveTheme as _;
    use crate::ui::v_flex;
    let key = this.items().key(ix);
    let muted = cx.theme().muted_foreground;
    on_message(
        v_flex()
            .group(MESSAGE)
            .debug_selector(|| "reply-text".into())
            .px_1()
            .gap_1()
            .text_size(ui::BODY)
            .child(super::timeline_text::markdown(
                ("md", key),
                ("Reply", text, true),
                {
                    let new = this.first_draw_of_new(ix, cx);
                    (new, new, (false, false))
                },
                root,
                this.find_words(ix),
                window,
                cx,
            ))
            .child(
                actions(key, "message-copy", window, cx)
                    .text_color(muted)
                    .child(super::tool_cards::copy_reply(("copy-msg", key), text))
                    .children(reply_at.map(ui::clock))
                    .children(this.fork(ix).map(super::thread_extras::fork::button)),
            ),
        true,
        text,
        key,
        cx,
    )
    .into_any_element()
}

impl ThreadView {
    pub(in crate::workspace) fn open_message_menu(
        &mut self,
        is_markdown: bool,
        text: String,
        at: Point<Pixels>,
        key: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.composer.quote = None;
        let weak = cx.weak_entity();
        let quote_text = shown(is_markdown, &text);
        // Find searches a reply as drawn, without its markdown marks.
        let source = is_markdown.then(|| markdown_plain(&quote_text));
        let on_quote: Option<QuoteFn> =
            (!self.read_only && !quote_text.trim().is_empty()).then(|| {
                Box::new(move |window: &mut Window, cx: &mut App| {
                    let _ = weak.update(cx, |this, cx| {
                        this.quote_reply(&quote_text, source.clone(), Some(key), window, cx);
                    });
                }) as QuoteFn
            });
        let req = MenuRequest {
            is_markdown,
            text,
            at,
            fallback_focus: self.focus.clone(),
            on_quote,
        };
        self.timeline.menu.open(
            req,
            |this: &mut Self, cx| this.timeline.menu.clear(cx),
            window,
            cx,
        );
    }

    pub(in crate::workspace) fn close_message_menu(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.timeline.menu.close(window, cx)
    }

    pub(in crate::workspace) fn render_message_menu(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.timeline.menu.render(
            |this: &mut Self, window, cx| {
                this.close_message_menu(window, cx);
            },
            cx,
        )
    }
}

/// A message's text as drawn, for Copy and Quote: hidden bidi and zero-width characters as tokens (#129), a reply's
/// character references too (a prompt is drawn as typed, so its `&#x202E;` stays text).
fn shown(is_markdown: bool, text: &str) -> String {
    use skyelab_core::hidden_text::{reveal, reveal_markdown};
    if is_markdown {
        reveal_markdown(text).into_owned()
    } else {
        reveal(text).into_owned()
    }
}
