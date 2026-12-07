//! Which window a thread view belongs to. One view serves every window that shows the thread (one agent session
//! app-wide); the window that last showed it owns its prompt and its UI side effects.

use super::{SendPrompt, ThreadView};
use crate::ui::ActiveTheme as _;
use crate::ui::{TextInput, TextInputEvent};
use crate::workspace::thread_extras::prefs;
use crate::workspace::timeline_list::follow::{Glide, Target};
use gpui::{
    AnyElement, AnyWindowHandle, App, AppContext as _, Context, Entity, InteractiveElement as _,
    IntoElement as _, ListAlignment, ListState, MouseButton, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div,
    prelude::FluentBuilder as _, px,
};
use std::cell::Cell;
use std::rc::Rc;

pub(in crate::workspace) const PLACEHOLDER: &str =
    "Ask anything. @ files, $ skills, / commands, # threads";

/// The composer's text field, made in `window`: its focus and caret-blink hooks live in that window.
pub(super) fn new_prompt(window: &mut Window, cx: &mut Context<ThreadView>) -> Entity<TextInput> {
    cx.new(|cx| {
        let prefs = prefs::get(cx);
        TextInput::new(window, cx)
            .auto_grow(2, 10)
            .placeholder(PLACEHOLDER)
            .submit_on_enter(prefs.send_shortcut.enter_sends(""))
            .markdown(prefs.rich_text_composer)
    })
}

/// Settings → Chat's send shortcut on `prompt` for its text now: with submit-on-enter the field leaves a plain Enter
/// to us (no new line); Shift-Enter still adds one. And its rich text switch. Called on every change and focus, so a
/// setting changed elsewhere applies by the next keystroke.
pub(super) fn follow_send_shortcut(prompt: &Entity<TextInput>, cx: &mut App) {
    let prefs = prefs::get(cx);
    prompt.update(cx, |p, cx| {
        let sends = prefs.send_shortcut.enter_sends(&p.value());
        p.set_submit_on_enter(sends, cx);
        p.set_markdown(prefs.rich_text_composer, cx);
    });
}

/// Whether `e` sends the prompt: Cmd/Ctrl-Enter always, a plain Enter when the send shortcut lets it. The field has
/// already added the new line for an Enter that doesn't send, so its text then says "multiline".
fn enter_sends(e: &TextInputEvent, prompt: &Entity<TextInput>, cx: &App) -> bool {
    match e {
        TextInputEvent::PressEnter { secondary, shift } => {
            sends(*secondary, *shift, &prompt.read(cx).value(), cx)
        }
        _ => false,
    }
}

/// Whether an Enter with these modifiers sends `text`: Cmd/Ctrl-Enter always, a plain Enter when the send shortcut
/// lets it.
pub(in crate::workspace) fn sends(secondary: bool, shift: bool, text: &str, cx: &App) -> bool {
    secondary || (!shift && prefs::get(cx).send_shortcut.enter_sends(text))
}

/// Send on Enter per the send shortcut, and draft handling on every change; runs in `window`.
pub(super) fn prompt_subscription(
    prompt: &Entity<TextInput>,
    window: &mut Window,
    cx: &mut Context<ThreadView>,
) -> Subscription {
    cx.subscribe_in(
        prompt,
        window,
        |this, prompt, e: &TextInputEvent, window, cx| match e {
            // While dictating only Cmd/Ctrl-Enter sends: a stray Enter must not send half-heard words.
            TextInputEvent::PressEnter {
                secondary: false, ..
            } if this.composer.dictation.active() => {}
            // Cmd/Ctrl-Enter goes on to the prompt's `SendAlternate` binding, which sends it (`composer_queue_view`).
            TextInputEvent::PressEnter {
                secondary: true, ..
            } => {}
            TextInputEvent::PressEnter { .. } => {
                this.card_follows = false; // a send or a new line: the user acted
                if enter_sends(e, prompt, cx) {
                    this.send_prompt(&SendPrompt, window, cx);
                }
            }
            TextInputEvent::Change => {
                this.card_follows = false; // typing keeps the focus where it is
                this.composer.attach_error = None; // an edit moves on from a refused attach (#237)
                follow_send_shortcut(prompt, cx);
                this.prompt_changed(cx);
                this.restore_draft(window, cx);
            }
            TextInputEvent::Focus => follow_send_shortcut(prompt, cx),
            TextInputEvent::Blur => this.card_follows = false,
        },
    )
}

/// The timeline's list state per window: each window that shows the thread scrolls (and measures rows) on its own,
/// and rows added or changed reach every window's list. Never empty.
pub(in crate::workspace) struct Lists(Vec<(AnyWindowHandle, Timeline)>);

/// One window's timeline: its list and how it is moving (`timeline_follow`).
#[derive(Clone)]
pub(in crate::workspace) struct Timeline {
    pub list: ListState,
    /// A focus handle per row, so a focused control keeps its focus when its row scrolls out (#194).
    pub rows: crate::ui::FocusableRows,
    pub motion: Rc<Cell<Motion>>,
}

/// The list's glide, and a row that just opened and should be brought into view once it has laid out.
#[derive(Clone, Copy, Default)]
pub(in crate::workspace) struct Motion {
    pub glide: Glide,
    /// A disclosure that just opened: its header row and its last row.
    pub reveal: Option<(usize, usize)>,
    /// When the reader left the end (Scroll to end shows a moment later).
    pub left_end_at: Option<std::time::Instant>,
    /// A row to keep where the reader sees it (row, px below the view's top) through a change of the rows above it.
    pub keep: Option<(usize, f32)>,
    /// Where the glide left the list (row and offset; rows above changing height don't move it): the list elsewhere
    /// next frame means something moved it.
    pub left: Option<gpui::ListOffset>,
    /// A reader kept through streamed rows merging into one (`timeline_list::Hold`).
    pub hold: Option<crate::workspace::timeline_list::Hold>,
}

impl Timeline {
    fn new(rows: usize, cx: &gpui::App) -> Self {
        let t = Self {
            list: new_list(0),
            rows: crate::ui::FocusableRows::default(),
            motion: Rc::default(),
        };
        t.rows.reset(&t.list, rows, cx);
        t
    }

    /// Following its end: GPUI's tail follow, or a glide that stays on the end while a turn runs.
    pub(in crate::workspace) fn following(&self) -> bool {
        self.list.is_following_tail() || self.motion.get().glide.follows_end()
    }

    fn update(&self, f: impl FnOnce(&mut Motion)) {
        let mut m = self.motion.get();
        f(&mut m);
        self.motion.set(m);
    }
}

/// A chat log: it follows its end (an opened thread shows its latest rows, streamed ones stay in view) until the user
/// scrolls up, and follows again once they scroll back to the end.
pub(in crate::workspace) fn new_list(rows: usize) -> ListState {
    let list = ListState::new(rows, ListAlignment::Top, px(600.));
    list.set_follow_mode(gpui::FollowMode::Tail);
    list
}

impl Lists {
    pub(super) fn new(window: AnyWindowHandle, cx: &gpui::App) -> Self {
        Self(vec![(window, Timeline::new(0, cx))])
    }

    /// `window`'s timeline; a window not added yet draws the first one.
    pub(in crate::workspace) fn timeline(&self, window: AnyWindowHandle) -> &Timeline {
        let first = &self.0[0].1;
        self.0
            .iter()
            .find(|(w, _)| *w == window)
            .map_or(first, |(_, t)| t)
    }

    /// `window`'s list; a window not added yet draws the first one.
    pub(in crate::workspace) fn of(&self, window: AnyWindowHandle) -> &ListState {
        &self.timeline(window).list
    }

    /// A window that shows the thread gets its own list, starting where the first one is.
    pub(in crate::workspace) fn add(&mut self, window: AnyWindowHandle, cx: &gpui::App) {
        if self.0.iter().any(|(w, _)| *w == window) {
            return;
        }
        let first = &self.0[0].1;
        let timeline = Timeline::new(first.list.item_count(), cx);
        if !first.following() {
            timeline.list.scroll_to(first.list.logical_scroll_top());
        }
        self.0.push((window, timeline));
    }

    /// A closed window's list goes, unless it is the last one (macOS keeps a thread running with no window).
    pub(in crate::workspace) fn remove(&mut self, window: AnyWindowHandle) {
        if self.0.len() > 1 {
            self.0.retain(|(w, _)| *w != window);
        }
    }

    #[cfg(test)]
    pub(in crate::workspace) fn len(&self) -> usize {
        self.0.len()
    }

    pub(in crate::workspace) fn splice(
        &self,
        old: std::ops::Range<usize>,
        count: usize,
        cx: &gpui::App,
    ) {
        for (_, t) in &self.0 {
            splice_one(t, old.clone(), count, cx);
        }
    }

    /// Before `record` applies: each window's reader away from the end inside a run of streamed rows, as the key of
    /// the run's first row and the reader's offset below its top. A final message merges the run into that row.
    pub(in crate::workspace) fn streamed_readers(
        &self,
        record: &super::super::thread_model::Record,
        items: &super::super::thread_model::Items,
    ) -> Vec<Option<(u64, f32)>> {
        use super::super::thread_model::Record;
        use super::super::timeline_list::{live_run_start, within};
        if !matches!(
            record,
            Record::Agent(skyelab_agent::Event::Assistant { .. })
        ) {
            return Vec::new();
        }
        let away_in_run = |t: &Timeline| {
            let m = t.motion.get();
            let top = t.list.logical_scroll_top();
            // A wheel the glide hasn't seen yet left the list elsewhere than the glide put it.
            let away = !t.list.is_following_tail()
                && (!m.glide.follows_end() || m.left.is_some_and(|left| left != top));
            let start = live_run_start(items, top.item_ix).filter(|_| away)?;
            Some((
                items.key(start),
                f32::from(within(&t.list, start, top).offset_in_item),
            ))
        };
        self.0.iter().map(|(_, t)| away_in_run(t)).collect()
    }

    /// Rows `old` were replaced by `count` rows. A reader [`Self::streamed_readers`] noted in a run that merged into one
    /// row stays on the same text there, wherever the merged row lays out short (`timeline_list::Hold`).
    pub(in crate::workspace) fn splice_after(
        &self,
        readers: &[Option<(u64, f32)>],
        items: &super::super::thread_model::Items,
        old: std::ops::Range<usize>,
        count: usize,
        cx: &gpui::App,
    ) {
        use super::super::thread_model::Item;
        use super::super::timeline_list::Hold;
        for (i, (_, t)) in self.0.iter().enumerate() {
            let merged = readers.get(i).copied().flatten().and_then(|(key, below)| {
                let ix = items.position(key)?;
                (!matches!(items[ix], Item::Live { .. })).then(|| gpui::ListOffset {
                    item_ix: ix,
                    offset_in_item: gpui::px(below),
                })
            });
            let Some(want) = merged else {
                splice_one(t, old.clone(), count, cx);
                continue;
            };
            super::super::timeline_list::splice(&t.list, Some((&t.rows, cx)), old.clone(), count);
            t.list.scroll_to(want);
            t.update(|m| {
                m.glide.stop();
                m.hold = Some(Hold::new(want));
            });
        }
    }

    /// An ask (permission, question, plan) waits on you: every window's list goes to its end, where it is, even if
    /// you had scrolled up (T3 docks it above the composer).
    pub(in crate::workspace) fn reveal_ask(&self, record: &super::super::thread_model::Record) {
        use super::super::thread_model::Record;
        if matches!(
            record,
            Record::Agent(skyelab_agent::Event::Permission { .. })
        ) {
            for (_, t) in &self.0 {
                if !t.following() {
                    t.list.scroll_to_end();
                }
            }
        }
    }

    /// Rows `rows` just opened under their header (the first of them): each window that shows the header keeps it
    /// where it is (T3 anchors on the clicked disclosure, #252), then brings the opened rows into view once they have
    /// laid out, never past the header's top. A list that followed its end would push the header up.
    pub(in crate::workspace) fn reveal(&self, rows: std::ops::Range<usize>) {
        for (_, t) in &self.0 {
            // Only a header on screen: find opens rows off screen and puts them in view itself.
            if t.list.bounds_for_item(rows.start).is_some() {
                t.update(|m| m.reveal = Some((rows.start, rows.end - 1)));
            }
        }
    }

    /// [`Self::splice`] for a disclosure the user just toggled, whose header is row `old.start`: each window that
    /// shows the header keeps it where it is through the change of the rows under it, and stops following its end
    /// (T3 anchors on the clicked disclosure, #252). Read before the splice, which forgets the rows' bounds.
    pub(in crate::workspace) fn splice_anchored(
        &self,
        old: std::ops::Range<usize>,
        count: usize,
        cx: &gpui::App,
    ) {
        for (_, t) in &self.0 {
            let header = t.list.bounds_for_item(old.start);
            let below = header.map(|row| f32::from(row.top() - t.list.viewport_bounds().top()));
            splice_one(t, old.clone(), count, cx);
            if let Some(below) = below {
                t.update(|m| {
                    m.glide.stop();
                    // A reader held through a merge would be put back over the anchor.
                    m.hold = None;
                    m.keep = Some((old.start, below));
                });
            }
        }
    }

    /// `window`'s list glides back to its end (Scroll to end).
    pub(in crate::workspace) fn glide_to_end(&self, window: AnyWindowHandle) {
        self.timeline(window).update(|m| m.glide.start(Target::End));
    }

    /// Where the owner window's reader is, kept so a reopened thread opens there (T3 keeps each thread's scroll):
    /// `None` while it follows the end.
    pub(in crate::workspace) fn mark(&self, owner: AnyWindowHandle) -> Option<(usize, f32)> {
        let t = self.timeline(owner);
        (!t.following()).then(|| {
            let top = t.list.logical_scroll_top();
            (top.item_ix, f32::from(top.offset_in_item))
        })
    }

    /// Opens every list at a kept [`Self::mark`]; one past the rows (they changed since) opens at the end.
    pub(in crate::workspace) fn restore(&self, mark: Option<(usize, f32)>) {
        let Some((item_ix, offset)) = mark else {
            return;
        };
        for (_, t) in &self.0 {
            if item_ix < t.list.item_count() {
                t.update(|m| m.glide.stop());
                t.list.scroll_to(gpui::ListOffset {
                    item_ix,
                    offset_in_item: px(offset),
                });
            }
        }
    }

    pub(in crate::workspace) fn reset(&self, rows: usize, cx: &gpui::App) {
        for (_, t) in &self.0 {
            t.update(|m| *m = Motion::default());
            t.rows.reset(&t.list, rows, cx);
        }
    }
}

impl ThreadView {
    /// The list `window` draws the timeline with.
    pub(in crate::workspace) fn list_in(&self, window: AnyWindowHandle) -> &ListState {
        self.lists.of(window)
    }

    /// The owner window's list: where the user typed, searched or sent, so where a scroll for it lands.
    pub(in crate::workspace) fn own_list(&self) -> &ListState {
        self.lists.of(self.window)
    }

    /// The prompt as another window draws it while this view's owner has the live input: its draft as text, and a
    /// click takes the prompt here. Both windows drawing the one input would redraw each other forever (it notifies
    /// whenever its drawn size changes, and two windows give it two sizes).
    pub(in crate::workspace) fn render_borrowed_prompt(
        &self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let text = self.prompt.read(cx).value();
        let muted = cx.theme().muted_foreground;
        div()
            .id("composer-borrowed")
            .role(gpui::accesskit::Role::Button)
            .aria_label("Use the composer in this window")
            .on_a11y_action(gpui::accesskit::Action::Click, {
                let view = cx.entity().downgrade();
                move |_, window, cx| {
                    let _ = view.update(cx, |this, cx| {
                        this.attach(window, cx);
                        this.focus_prompt(window, cx);
                    });
                }
            })
            .min_h(px(44.))
            .pb_2()
            .cursor_text()
            .whitespace_normal()
            .when(text.is_empty(), |d| d.text_color(muted))
            .child(if text.is_empty() {
                self.idle_placeholder().into()
            } else {
                text
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    this.attach(window, cx);
                    this.focus_prompt(window, cx);
                }),
            )
            .into_any_element()
    }

    /// Whether `window` owns this view: only the owner acts on its events.
    pub(in crate::workspace) fn owned_by(&self, window: &Window) -> bool {
        self.window == window.window_handle()
    }

    /// Makes `window` this view's owner: called when a window shows it, and when its owner window closes. Window-bound
    /// hooks (the prompt's subscription, its focus and blink) die with the window that made them, so they are made
    /// again here, keeping the typed text, its chips and its undo history.
    pub(in crate::workspace) fn attach(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.window == window.window_handle() {
            return;
        }
        self.window = window.window_handle();
        self.lists.add(self.window, cx);
        self.prompt.update(cx, |p, cx| p.rebind(window, cx));
        // The prompt's subscription is always the first.
        self._subs[0] = prompt_subscription(&self.prompt, window, cx);
        // The find bar, branch search and Run menu hold inputs of the old window too: close or make them again.
        self.timeline.find = Default::default();
        let (owner, cwd) = (cx.weak_entity(), self.cwd.clone());
        let (store, project) = (self.backend.store.clone(), self.project_id);
        self.branch_picker = cx.new(|cx| {
            super::super::branch_picker::BranchPicker::new(owner.clone(), cwd, window, cx)
        });
        self.scripts =
            cx.new(|cx| super::super::scripts::ScriptMenu::new(owner, store, project, window, cx));
        cx.notify();
    }
}

/// Rows `old` were replaced by `count` rows in `t`'s list, keeping a reader whose rows above changed.
fn splice_one(t: &Timeline, old: std::ops::Range<usize>, count: usize, cx: &gpui::App) {
    if let Some(keep) = (!t.following())
        .then(|| super::super::timeline_list::reader_to_keep(&t.list, old.clone()))
        .flatten()
    {
        t.update(|m| m.keep = Some(keep));
    }
    super::super::timeline_list::splice(&t.list, Some((&t.rows, cx)), old, count);
}
