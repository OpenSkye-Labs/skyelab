//! A thread's timeline (its rows and the minimap) as its own view, drawn cached by the thread view: the composer's
//! caret blink and other composer-only redraws render the thread view, not the rows. It renders again when the thread
//! view notifies (an event, a streamed delta, a fold, find marks), since everything its rows show lives there, and on
//! a wheel scroll of its list (the list notifies the view that drew it), which moves the minimap's current tick.
//! The dock draws the center uncached for this to hold (`center_skin.rs`, docs/gpui/redraw.md).

use super::thread::ThreadView;
use super::thread_items::render_item;
use gpui::{
    AnyView, Context, Entity, IntoElement, Render, StyleRefinement, Subscription, WeakEntity,
    Window, div, list, prelude::*,
};

pub(in crate::workspace) struct TimelineView {
    thread: WeakEntity<ThreadView>,
    _thread_changed: Subscription,
}

impl TimelineView {
    pub(in crate::workspace) fn new(thread: &Entity<ThreadView>, cx: &mut Context<Self>) -> Self {
        Self {
            thread: thread.downgrade(),
            _thread_changed: cx.observe(thread, |_, _, cx| cx.notify()),
        }
    }
}

/// The timeline as its thread view draws it: cached, filling what is left of the timeline column.
pub(in crate::workspace) fn cached(
    view: &Entity<TimelineView>,
    window: &gpui::Window,
) -> impl IntoElement {
    crate::ui::cached_view(
        AnyView::from(view.clone()),
        StyleRefinement::default().flex_1().min_h_0().w_full(),
        window,
    )
}

impl Render for TimelineView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("Timeline");
        let Some(thread) = self.thread.upgrade() else {
            return div().into_any_element();
        };
        let (timeline, running, finding, minimap) = thread.update(cx, |v, cx| {
            let timeline = v.lists.timeline(window.window_handle()).clone();
            let finding = v.timeline.find.input.is_some();
            (
                timeline,
                v.turn_running(),
                finding,
                v.render_minimap(window, cx),
            )
        });
        let rows = timeline.list.clone();
        super::timeline_list::settle_rows_above(&rows);
        // The list's padding (`py_3` below), top and bottom together.
        let pads = f32::from(window.rem_size()) * 1.5;
        let now = cx.background_executor().now();
        super::timeline_list::glide(&timeline, running, pads, now, cx.reduce_motion());
        let (away, just_left) = super::timeline_list::away_since(&timeline, pads, now);
        if just_left {
            cx.spawn(async move |this, cx| {
                cx.background_executor()
                    .timer(super::timeline_list::SCROLL_TO_END_AFTER)
                    .await;
                this.update(cx, |_, cx| cx.notify()).ok();
            })
            .detach();
        }
        let pill = (!finding
            && away.is_some_and(|at| {
                now.saturating_duration_since(at) >= super::timeline_list::SCROLL_TO_END_AFTER
            }))
        .then(|| scroll_to_end(self.thread.clone(), cx));
        let thread = self.thread.clone();
        let keep_for = (timeline.clone(), self.thread.clone());
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            // Before the list lays out: a reader kept through a change of the rows above it.
            .child(gpui::canvas(
                move |_, window, cx| keep_reader(&keep_for.0, &keep_for.1, window, cx),
                |_, _, _, _| {},
            ))
            // Rows are built on the thread view (their clicks and inputs are its); the list draws them here.
            .child(
                list(rows, move |ix, window, cx| {
                    thread
                        .update(cx, |v, cx| {
                            let row = render_item(v, ix, window, cx);
                            // Rows a live record just added fade in once (Rex's list insertion).
                            let since = v.appeared.filter(|a| ix >= a.0).map(|a| a.1);
                            let key = super::thread_items::ItemsView::items(v).key(ix);
                            let id = gpui::ElementId::NamedInteger("appear".into(), key);
                            crate::ui::motion::appear_since(row, since, id)
                        })
                        .unwrap_or_else(|_| div().into_any_element())
                })
                .flex_1()
                .py_3(),
            )
            // After the list's layout: the glide's next frame, and where the list drew, as a `scroll` trace event.
            .child(gpui::canvas(
                move |_, window, _| {
                    super::timeline_list::after_layout(&timeline, pads, window);
                    super::timeline_list::trace_scroll(&timeline.list, running);
                },
                |_, _, _, _| {},
            ))
            .children(minimap)
            .children(pill)
            .into_any_element()
    }
}

/// Puts the list's top so the row the reader saw stays put (`timeline_list::keep_reader`), laying out each row above
/// it as the list would.
fn keep_reader(
    timeline: &super::thread::Timeline,
    thread: &WeakEntity<ThreadView>,
    window: &mut Window,
    cx: &mut gpui::App,
) {
    let mut m = timeline.motion.get();
    let Some(keep) = m.keep.take() else {
        return;
    };
    timeline.motion.set(m);
    let width = timeline.list.viewport_bounds().size.width;
    let space = gpui::size(
        gpui::AvailableSpace::Definite(width),
        gpui::AvailableSpace::MinContent,
    );
    super::timeline_list::keep_reader(&timeline.list, keep, |ix| {
        thread
            .update(cx, |v, cx| {
                let mut row = render_item(v, ix, window, cx);
                f32::from(row.layout_as_root(space, window, cx).height)
            })
            .unwrap_or(0.)
    });
}

/// T3's Scroll to end pill, centered over the bottom of the timeline: it glides the list back to its end.
fn scroll_to_end(
    thread: WeakEntity<ThreadView>,
    cx: &mut Context<TimelineView>,
) -> impl IntoElement {
    use crate::ui::ActiveTheme as _;
    let me = cx.entity().downgrade();
    let theme = cx.theme();
    let (border, popover, dark) = (theme.border, theme.popover, theme.is_dark());
    div()
        .absolute()
        .bottom_2()
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(
            // Raised over the text it floats on, as T3's glass pill.
            div()
                .debug_selector(|| "scroll-to-end".into())
                .rounded_md()
                .border_1()
                .border_color(border)
                .bg(popover)
                .shadow(crate::ui::motion::overlay_shadow(1., dark))
                .child(
                    crate::ui::Button::new("scroll-to-end")
                        .ghost()
                        .xsmall()
                        .icon(crate::ui::SkyeIcon::ChevronDown)
                        .label("Scroll to end")
                        .on_click(move |_, window, cx| {
                            let handle = window.window_handle();
                            thread.update(cx, |v, _| v.lists.glide_to_end(handle)).ok();
                            me.update(cx, |_, cx| cx.notify()).ok();
                        }),
                ),
        )
}
