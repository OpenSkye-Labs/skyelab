//! A thread's timeline (its rows and the minimap) as its own view, drawn cached by the thread view: the composer's
//! caret blink and other composer-only redraws render the thread view, not the rows. It renders again when the thread
//! view notifies (an event, a streamed delta, a fold, find marks), since everything its rows show lives there, and on
//! a wheel scroll of its list (the list notifies the view that drew it), which moves the minimap's current tick.
//! The dock draws the center uncached for this to hold (`center_skin.rs`, docs/gpui/redraw.md).

#[path = "timeline_entry.rs"]
pub(in crate::workspace) mod entry;

use super::thread::ThreadView;
use super::thread_items::render_item;
use crate::ui::A11yScrollArea as _;
use crate::ui::ListWalk as _;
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
        let wid = window.window_handle().window_id();
        let (timeline, running, finding, minimap, stack, (_, rows_focus, walk_entry)) = thread
            .update(cx, |v, cx| {
                let timeline = v.lists.timeline(window.window_handle()).clone();
                let finding = v.timeline.find.input.is_some();
                let stack = (
                    super::floating_stack::inset(&v.details.stack_heights, wid),
                    super::floating_stack::height(&v.details.stack_heights, wid),
                );
                (
                    timeline,
                    v.working(),
                    finding,
                    v.render_minimap(window, cx),
                    stack,
                    v.timeline.entry.handles(cx),
                )
            });
        let rows = timeline.list.clone();
        let row_focus = timeline.rows.clone();
        super::timeline_list::settle_rows_above(&rows);
        // The list's padding, top (`pt_3` below) and bottom (the floating stack's room) together.
        let pads = f32::from(window.rem_size()) * 0.75 + f32::from(stack.0);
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
        let top_fade = top_fade(cx);
        let bottom_fade = super::floating_stack::fade(stack.1, cx);
        let pill = (!finding
            && away.is_some_and(|at| {
                now.saturating_duration_since(at) >= super::timeline_list::SCROLL_TO_END_AFTER
            }))
        .then(|| scroll_to_end(self.thread.clone(), stack.1, cx));
        let thread = self.thread.clone();
        let keep_for = (timeline.clone(), self.thread.clone());
        // Tab onto a row's control scrolls the list itself, never by a wheel (#190): what floats over its edges, the top
        // fade and the composer stack, counts as out of view.
        let fade_h = window.rem_size() * 1.5;
        div()
            .id("timeline")
            // Where the focus is, for Shift-Tab into rows not drawn (`timeline_entry`).
            .track_focus(&rows_focus)
            .a11y_list_area_inset(&rows, fade_h, stack.0)
            // Tab and Shift-Tab from a row's control walk the rows not drawn yet (#209).
            .walks_tab(&rows, &row_focus, &rows_focus, &walk_entry)
            .size_full()
            .relative()
            .flex()
            .flex_col()
            // Before the list lays out: a reader kept through a change of the rows above it.
            .child(gpui::canvas(
                move |_, window, cx| {
                    keep_reader(&keep_for.0, &keep_for.1, window, cx);
                    keep_for.0.rows.note_kept(&keep_for.0.list, window, cx);
                },
                |_, _, _, _| {},
            ))
            // Rows are built on the thread view (their clicks and inputs are its); the list draws them here.
            .child(
                list(rows, move |ix, window, cx| {
                    thread
                        .update(cx, |v, cx| {
                            let row = render_item(v, ix, window, cx);
                            // Rows a live record just added fade in once (Rex's list insertion), timed on the
                            // animation's own clock (the executor's), as `appeared` is stamped.
                            let now = crate::ui::motion::Appeared::now(cx);
                            let fading = v.appeared.is_some_and(|(at, when)| {
                                ix >= at && now.since(when) < crate::ui::motion::FADE_FAST * 3
                            });
                            let key = super::thread_items::ItemsView::items(v).key(ix);
                            let id = gpui::ElementId::NamedInteger("appear".into(), key);
                            let row = crate::ui::motion::appear_while(row, fading, id);
                            // The row's own handle: GPUI keeps a row holding the focus drawn when it scrolls out (#194).
                            row_focus.wrap(ix, row)
                        })
                        .unwrap_or_else(|_| div().into_any_element())
                })
                .flex_1()
                .pt_3()
                .pb(stack.0),
            )
            // After the list's layout: the glide's next frame, and where the list drew, as a `scroll` trace event.
            .child(gpui::canvas(
                move |_, window, cx| {
                    super::timeline_list::after_layout(
                        &timeline,
                        (pads, f32::from(stack.0)),
                        window,
                    );
                    super::timeline_list::trace_scroll(&timeline.list, running);
                    // Where the list drew: a kept row decided on the end anchor of a `scroll_to_end` redraws.
                    if timeline.rows.note_kept(&timeline.list, window, cx) {
                        let view = window.current_view();
                        window.on_next_frame(move |_, cx| cx.notify(view));
                    }
                },
                |_, _, _, _| {},
            ))
            .child(top_fade)
            .child(bottom_fade)
            // The rail keeps clear of the floating stack, which would hide its newest ticks while they still take clicks.
            .children(minimap.map(|m| {
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom(stack.0)
                    .child(m)
            }))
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

/// T3's fade at the top of the timeline (`topbar-scroll-fade`, 1.5 rem): text dissolves under the header instead of
/// being cut. It takes no pointer, so the rows under it still scroll and click.
fn top_fade(cx: &Context<TimelineView>) -> gpui::Div {
    use crate::ui::ActiveTheme as _;
    let page = cx.theme().background;
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(gpui::rems(1.5))
        .bg(gpui::linear_gradient(
            180.,
            gpui::linear_color_stop(page, 0.),
            gpui::linear_color_stop(page.opacity(0.), 1.),
        ))
}

/// T3's Scroll to end pill, centered 4 px above the floating stack (`stack` tall) on a fading band: it glides the
/// list back to its end.
fn scroll_to_end(
    thread: WeakEntity<ThreadView>,
    stack: gpui::Pixels,
    cx: &mut Context<TimelineView>,
) -> impl IntoElement {
    use crate::ui::ActiveTheme as _;
    let me = cx.entity().downgrade();
    let theme = cx.theme();
    let (border, popover, dark, page) = (
        theme.border,
        theme.popover,
        theme.is_dark(),
        theme.background,
    );
    div()
        .absolute()
        .bottom(stack)
        .left_0()
        .right_0()
        .pt_6()
        .pb_1()
        .flex()
        .justify_center()
        // Across the lane, the text beside the pill dissolves into the page instead of running into it (#188): solid
        // from the pill's middle down, fading out above it. It takes no pointer.
        .debug_selector(|| "scroll-to-end-backing".into())
        .bg(gpui::linear_gradient(
            180.,
            gpui::linear_color_stop(page.opacity(0.), 0.),
            gpui::linear_color_stop(page, 0.6),
        ))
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
