//! SkyeLab's command list (the palette's and the file picker's): headed groups of rows the caller draws, a highlight
//! that Up/Down move (wrapping) and hover sets, Enter or a click to pick, and the highlighted row kept in view.
//! The caller ranks the rows and owns the query field, which it puts in the header so the list's keys
//! reach it.

use super::ActiveTheme as _;
use super::v_flex;
use super::{ScrollBounce, Scrollbar, ScrollbarHandle};
use crate::A11yScrollArea as _;
use crate::TestSupportExt as _;
use gpui::{
    AnyElement, App, Context, DefiniteLength, Entity, FocusHandle, Hsla, InteractiveElement as _,
    IntoElement, KeyBinding, ListAlignment, ListOffset, ListSizingBehavior, ListState,
    ParentElement as _, Pixels, Point, RenderOnce, Role, SharedString, Size,
    StatefulInteractiveElement as _, Styled as _, Window, actions, div, list,
    prelude::FluentBuilder as _, px, rems,
};
use std::rc::Rc;

#[path = "command_list_rows.rs"]
mod rows;
use rows::{confirm, row_element};

actions!(skyelab_command_list, [SelectPrev, SelectNext, Confirm]);

const KEY_CONTEXT: &str = "SkyeCommandList";
/// T3's list padding (`p-2`), and its scroll fade (`--fade-size: 1.5rem`), which a revealed row stays clear of.
const PAD: Pixels = px(8.);
const FADE: Pixels = px(24.);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectPrev, Some(KEY_CONTEXT)),
        KeyBinding::new("down", SelectNext, Some(KEY_CONTEXT)),
        KeyBinding::new("enter", Confirm, Some(KEY_CONTEXT)),
    ]);
}

/// An item's place: its group (counting every group given, empty ones too) and its row in that group.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ListIx {
    pub section: usize,
    pub row: usize,
}

type RenderRow = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// One row the caller draws; `label` is its accessible name and tells it from the row it replaces.
pub struct CommandItem {
    label: SharedString,
    render: RenderRow,
}

impl CommandItem {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            render: Rc::new(|_, _| div().into_any_element()),
        }
    }

    pub fn child<E: IntoElement>(
        mut self,
        f: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render = Rc::new(move |window, cx| f(window, cx).into_any_element());
        self
    }
}

#[derive(Default)]
pub struct CommandGroup {
    label: Option<SharedString>,
    items: Vec<CommandItem>,
}

impl CommandGroup {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = CommandItem>) -> Self {
        self.items.extend(items);
        self
    }
}

enum Row {
    /// A group's heading; `true` for the first one, which has no extra space above it.
    Heading(SharedString, bool),
    Item(ListIx, CommandItem),
}

impl Row {
    fn key(&self) -> (bool, &SharedString) {
        match self {
            Row::Heading(label, _) => (false, label),
            Row::Item(_, item) => (true, &item.label),
        }
    }
}

enum Scroll {
    First,
    Reveal,
}

pub struct CommandListState {
    list: ListState,
    focus: Option<FocusHandle>,
    keys: Vec<(bool, SharedString)>,
    items: Vec<(ListIx, usize)>,
    selected: Option<ListIx>,
    scroll: Option<Scroll>,
    inset: Pixels,
    measured: bool,
    pressed: Option<SharedString>,
    /// Set by a pick until other rows are shown: a second pick on the same rows (a repeat) is ignored.
    picked: bool,
    /// Enter's pick, made on its key-down once that is known not to be an auto-repeat.
    enter: Option<ListIx>,
    /// Nothing highlighted until a key, a hover or a query picks a row ([`Self::select_none`]).
    unselected: bool,
}

impl Default for CommandListState {
    fn default() -> Self {
        Self::new()
    }
}

impl CommandListState {
    pub fn new() -> Self {
        Self {
            list: ListState::new(0, ListAlignment::Top, px(1000.)).measure_all(),
            focus: None,
            keys: Vec::new(),
            items: Vec::new(),
            selected: None,
            scroll: None,
            inset: px(0.),
            measured: false,
            pressed: None,
            picked: false,
            enter: None,
            unselected: false,
        }
    }

    pub fn selected(&self) -> Option<ListIx> {
        self.selected
    }

    /// Highlights `ix` and scrolls it into view.
    pub fn select(&mut self, ix: ListIx, cx: &mut Context<Self>) {
        self.unselected = false;
        self.selected = Some(ix);
        self.scroll = Some(Scroll::Reveal);
        cx.notify();
    }

    /// Highlights the first item of the rows drawn next and scrolls to the top: call it when the query changes.
    pub fn select_first(&mut self, cx: &mut Context<Self>) {
        self.scroll = Some(Scroll::First);
        self.selected = None;
        self.unselected = false;
        cx.notify();
    }

    /// Highlights no row, so Enter picks nothing until ↑/↓, a hover or a query does: for a choice with no safe
    /// default (which account a folder runs on).
    pub fn select_none(&mut self, cx: &mut Context<Self>) {
        self.selected = None;
        self.unselected = true;
        cx.notify();
    }

    fn hover(&mut self, ix: ListIx, cx: &mut Context<Self>) {
        self.unselected = false;
        if self.selected != Some(ix) {
            self.selected = Some(ix);
            cx.notify();
        }
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let len = self.items.len() as isize;
        if len == 0 {
            return;
        }
        let at = self
            .items
            .iter()
            .position(|&(ix, _)| Some(ix) == self.selected);
        let next = at.map_or(if by > 0 { 0 } else { len - 1 }, |at| {
            (at as isize + by).rem_euclid(len)
        });
        self.select(self.items[next as usize].0, cx);
    }

    fn selected_row(&self) -> Option<usize> {
        let found = self
            .items
            .iter()
            .find(|&&(ix, _)| Some(ix) == self.selected);
        found.map(|&(_, row)| row)
    }

    /// GPUI's `bounds_for_item` leaves out the list's top padding, so both edges here are one inset off.
    fn in_view(&self, row: usize) -> bool {
        let view = self.list.viewport_bounds();
        self.list.bounds_for_item(row).is_some_and(|b| {
            b.top() >= view.top() - px(0.01)
                && b.bottom() + self.inset * 2. <= view.bottom() + px(0.01)
        })
    }

    /// How far to scroll so `row` sits clear of the edge fades (0 when it does, `None` before it is measured).
    fn reveal_by(&self, row: usize) -> Option<Pixels> {
        let view = self.list.viewport_bounds();
        let b = self.list.bounds_for_item(row)?;
        let (top, bottom) = (b.top() + self.inset, b.bottom() + self.inset);
        Some(if top < view.top() + FADE {
            top - view.top() - FADE
        } else if bottom > view.bottom() - FADE {
            bottom - view.bottom() + FADE
        } else {
            px(0.)
        })
    }

    /// Takes the rows about to be drawn. True when they need one more frame, to reveal a row once it is measured.
    fn install(&mut self, rows: &[Row], inset: Pixels) -> bool {
        self.inset = inset;
        let kept_from = self.selected_row().filter(|&row| self.in_view(row));
        let keys: Vec<_> = rows
            .iter()
            .map(|r| (r.key().0, r.key().1.clone()))
            .collect();
        let changed = keys != self.keys;
        self.items = rows
            .iter()
            .enumerate()
            .filter_map(|(n, r)| match r {
                Row::Item(ix, _) => Some((*ix, n)),
                Row::Heading(..) => None,
            })
            .collect();
        if self.selected_row().is_none() && !self.unselected {
            self.selected = self.items.first().map(|&(ix, _)| ix);
            self.scroll = Some(Scroll::First);
        }
        if changed {
            self.picked = false;
            let mut top = self.list.logical_scroll_top();
            self.list.reset(keys.len());
            if let (Some(from), Some(to)) = (kept_from, self.selected_row()) {
                if top.item_ix + to < from {
                    top = ListOffset::default();
                } else {
                    top.item_ix = top.item_ix + to - from;
                }
                self.scroll.get_or_insert(Scroll::Reveal);
            }
            self.list.scroll_to(top);
            self.keys = keys;
            self.measured = false;
        }
        match self.scroll.take() {
            Some(Scroll::First) => self.list.scroll_to(ListOffset::default()),
            Some(Scroll::Reveal) if !self.measured => {
                self.scroll = Some(Scroll::Reveal);
                self.measured = true;
                return true;
            }
            Some(Scroll::Reveal) => {
                if let Some(row) = self.selected_row() {
                    let first = self.items.first().map(|&(_, r)| r);
                    // Clear of the fades, not only on screen: a highlighted row half under one reads as cut.
                    match self.reveal_by(row) {
                        // The first item goes all the way up, its heading too.
                        _ if Some(row) == first => self.list.scroll_to(ListOffset::default()),
                        Some(by) => self.list.scroll_by(by),
                        None => self.list.scroll_to_reveal_item(row),
                    }
                }
            }
            None => {}
        }
        self.measured = true;
        // New rows lay out next frame; the edge fades read that layout, so they draw one frame later.
        changed
    }

    /// Which edges have more to scroll, so they fade (T3's virtualized scroll fade).
    fn fades(&self) -> (bool, bool) {
        let top = self.list.logical_scroll_top();
        (
            top.item_ix > 0 || top.offset_in_item > px(0.),
            self.list.is_scrolled_to_end() == Some(false),
        )
    }
}

/// `ListState` reports its content without the list's padding, so the wheel and the thumb would stop short of the end.
#[derive(Clone)]
struct PaddedList(ListState, Pixels);

impl ScrollbarHandle for PaddedList {
    fn viewport_bounds(&self) -> gpui::Bounds<Pixels> {
        self.0.viewport_bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        self.0.offset()
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.0.set_offset(offset);
    }

    fn content_size(&self) -> Size<Pixels> {
        let mut size = self.0.content_size();
        if self.0.is_scrolled_to_end().is_some() {
            size.height += self.1 * 2.;
        }
        size
    }

    fn start_drag(&self) {
        self.0.start_drag();
    }

    fn end_drag(&self) {
        self.0.end_drag();
    }
}

type OnConfirm = Rc<dyn Fn(ListIx, &mut Window, &mut App)>;

/// The list, built each frame by its owner over a [`CommandListState`] it keeps.
#[derive(IntoElement)]
pub struct CommandList {
    state: Entity<CommandListState>,
    groups: Vec<CommandGroup>,
    header: Option<AnyElement>,
    footer: Option<AnyElement>,
    empty: Option<AnyElement>,
    loading: bool,
    max_h: DefiniteLength,
    bg: Option<Hsla>,
    on_confirm: Option<OnConfirm>,
    label: Option<SharedString>,
}

impl CommandList {
    pub fn new(state: &Entity<CommandListState>) -> Self {
        Self {
            state: state.clone(),
            groups: Vec::new(),
            header: None,
            footer: None,
            empty: None,
            loading: false,
            max_h: rems(18.75).into(),
            bg: None,
            on_confirm: None,
            label: None,
        }
    }

    pub fn group(mut self, group: CommandGroup) -> Self {
        self.groups.push(group);
        self
    }

    pub fn items(self, items: impl IntoIterator<Item = CommandItem>) -> Self {
        self.group(CommandGroup::new().items(items))
    }

    pub fn header(mut self, header: AnyElement) -> Self {
        self.header = Some(header);
        self
    }

    pub fn footer(mut self, footer: AnyElement) -> Self {
        self.footer = Some(footer);
        self
    }

    /// Shown instead of the rows when there are none, unless loading.
    pub fn empty(mut self, empty: AnyElement) -> Self {
        self.empty = Some(empty);
        self
    }

    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// The list's accessible name ("Commands"), which a screen reader says when it enters the results.
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn max_h(mut self, max_h: impl Into<DefiniteLength>) -> Self {
        self.max_h = max_h.into();
        self
    }

    pub fn bg(mut self, bg: impl Into<Hsla>) -> Self {
        self.bg = Some(bg.into());
        self
    }

    /// Runs after the key press or click that picked `ListIx`.
    pub fn on_confirm(mut self, f: impl Fn(ListIx, &mut Window, &mut App) + 'static) -> Self {
        self.on_confirm = Some(Rc::new(f));
        self
    }
}

impl RenderOnce for CommandList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut rows = Vec::new();
        for (section, group) in self.groups.into_iter().enumerate() {
            if group.items.is_empty() {
                continue;
            }
            let first = rows.is_empty();
            rows.extend(group.label.map(|label| Row::Heading(label, first)));
            rows.extend(
                group
                    .items
                    .into_iter()
                    .enumerate()
                    .map(|(row, item)| Row::Item(ListIx { section, row }, item)),
            );
        }
        let state = self.state.clone();
        let inset = PAD;
        if state.update(cx, |s, _| s.install(&rows, inset)) {
            let id = state.entity_id();
            window.defer(cx, move |_, cx| cx.notify(id));
        }
        let focus = state.update(cx, |s, cx| {
            s.focus.get_or_insert_with(|| cx.focus_handle()).clone()
        });
        let list_state = state.read(cx).list.clone();
        let (fade_top, fade_bottom) = state.read(cx).fades();
        let theme = cx.theme();
        let (popover, on_popover) = (theme.popover, theme.popover_foreground);
        // The fades blend into what is behind the list: its own fill, or the popover it sits on.
        let surface = self.bg.filter(|bg| bg.a > 0.).unwrap_or(popover);
        let fade = |id: &'static str, down: bool| {
            let (from, to) = if down { (0., 1.) } else { (1., 0.) };
            div()
                .debug_selector(move || id.into())
                .absolute()
                .left_0()
                .right_0()
                .h(FADE)
                .map(|d| if down { d.bottom_0() } else { d.top_0() })
                .bg(gpui::linear_gradient(
                    180.,
                    gpui::linear_color_stop(surface.opacity(from), 0.),
                    gpui::linear_color_stop(surface.opacity(to), 1.),
                ))
        };
        let empty = rows.is_empty();
        let rows = Rc::new(rows);
        let on_confirm = self.on_confirm;
        let (prev, next, enter, held) =
            (state.clone(), state.clone(), state.clone(), state.clone());
        let confirm_with = on_confirm.clone();
        v_flex()
            .key_context(KEY_CONTEXT)
            // A click on a row keeps the keys on the list, not on the dialog above it.
            .track_focus(&focus)
            .on_action(move |_: &SelectPrev, _, cx| prev.update(cx, |s, cx| s.step(-1, cx)))
            .on_action(move |_: &SelectNext, _, cx| next.update(cx, |s, cx| s.step(1, cx)))
            // Actions can't see a held key: Enter only notes its row, and the key-down below picks it.
            .on_action(move |_: &Confirm, _, cx| {
                cx.propagate();
                enter.update(cx, |s, _| s.enter = s.selected);
            })
            .on_key_down(move |event, window, cx| {
                let pick = held.update(cx, |s, _| s.enter.take());
                if let Some(ix) = pick.filter(|_| !event.is_held) {
                    cx.stop_propagation();
                    confirm(&held, &confirm_with, ix, window, cx);
                }
            })
            .w_full()
            .overflow_hidden()
            .bg(self.bg.unwrap_or(popover))
            .text_color(on_popover)
            .children(self.header)
            .child(
                v_flex()
                    .id("command-list-container")
                    .a11y_list_area(&list_state)
                    .test_support()
                    .role(Role::ListBox)
                    .when_some(self.label, |el, label| el.aria_label(label))
                    .relative()
                    .flex_1()
                    .when(empty && !self.loading, |this| this.p_1())
                    .max_h(self.max_h)
                    .overflow_hidden()
                    .when(empty && !self.loading, |this| this.children(self.empty))
                    .when(!empty, |this| {
                        let shown = rows.clone();
                        let list = list(list_state.clone(), move |n, window, cx| {
                            row_element(n, &shown[n], &state, &on_confirm, window, cx)
                        })
                        .with_sizing_behavior(ListSizingBehavior::Infer)
                        .w_full()
                        .max_h(self.max_h)
                        .p(PAD);
                        let padded = PaddedList(list_state.clone(), inset);
                        this.child(ScrollBounce::new("command-scroll-bounce", &padded, list))
                            .when(fade_top, |this| {
                                this.child(fade("command-list-fade-top", false))
                            })
                            .when(fade_bottom, |this| {
                                this.child(fade("command-list-fade-bottom", true))
                            })
                            .child(Scrollbar::vertical(&padded))
                    }),
            )
            .children(self.footer)
    }
}
