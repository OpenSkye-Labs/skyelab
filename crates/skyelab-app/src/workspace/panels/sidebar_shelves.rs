//! The sidebar's folded shelves (Snoozed, Settled, paged), foldable sections (Working), the groups pinned under the
//! list (Working, Settled) and the footer.

use super::*;
use crate::ui::SkyeIcon;

#[cfg(test)]
#[path = "sidebar_groups_test.rs"]
mod groups_test;

/// The room an opened shelf needs below its head (about five rows); with less, opening scrolls it up.
const SHELF_ROOM: gpui::Pixels = gpui::px(160.);

/// How tall a pinned group's rows (Working, opened Settled) get before they scroll (two rows and the top of a third,
/// saying it scrolls), so the list keeps the room.
const PINNED_MAX_H: gpui::Pixels = gpui::px(236.);

impl Sidebar {
    pub(super) fn entries(&self) -> Vec<Entry> {
        let mut out = Vec::new();
        // Working (a foldable section) and Settled (the paged shelf) go last: drawn pinned under the list
        // (`pinned_at`), not in it.
        let mut pinned = Vec::new();
        for (s, section) in self.sections.iter().enumerate() {
            let to = if section.foldable {
                &mut pinned
            } else {
                &mut out
            };
            if !(section.headless && !section.items.is_empty()) {
                to.push(Entry::Header(s));
            }
            if section.items.is_empty() {
                to.push(Entry::Empty(s));
            }
            if !(section.foldable && self.folded.contains(&section.title)) {
                to.extend((0..section.items.len()).map(|i| Entry::Row(s, i)));
            }
        }
        for (k, shelf) in self.shelves.iter().enumerate() {
            let to = if shelf.paged { &mut pinned } else { &mut out };
            to.push(Entry::ShelfHead(k));
            if self.opened.contains(&shelf.title) {
                let shown = self.shelf_shown(shelf);
                to.extend((0..shown).map(|i| Entry::ShelfRow(k, i)));
                if shown < shelf.items.len() {
                    to.push(Entry::ShelfMore(k));
                }
            }
        }
        out.extend(entries(self.archived.as_ref()));
        out.extend(pinned);
        out
    }

    /// Where the pinned entries start: the list holds the entries before, the block under it the rest.
    pub(super) fn pinned_at(&self) -> usize {
        self.entries
            .iter()
            .position(|e| self.pinned_head(*e))
            .unwrap_or(self.entries.len())
    }

    /// Whether `e` heads a group pinned under the list: Working or Settled.
    fn pinned_head(&self, e: Entry) -> bool {
        match e {
            Entry::Header(s) => self.sections[s].foldable,
            Entry::ShelfHead(k) => self.shelves[k].paged,
            _ => false,
        }
    }

    /// Working and Settled pinned to the sidebar's bottom (T3 keeps them in view), Working first: each group's head,
    /// then its rows in an area of their own that scrolls past [`PINNED_MAX_H`], so a long group never pushes the
    /// list away.
    pub(super) fn pinned(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let at = self.pinned_at();
        if at == self.entries.len() {
            return None;
        }
        // shortcut: every row here is drawn (not a `list`): Settled pages, Working lists each running thread (a few);
        // virtualize if many run at once.
        let mut groups: Vec<(usize, Vec<gpui::AnyElement>)> = Vec::new();
        for ix in at..self.entries.len() {
            if self.pinned_head(self.entries[ix]) {
                groups.push((ix, Vec::new()));
            } else if let Some((_, rows)) = groups.last_mut() {
                rows.push(self.render_entry(ix, window, cx));
            }
        }
        let groups: Vec<_> = groups
            .into_iter()
            .map(|(head, rows)| {
                let name = match self.entries[head] {
                    Entry::Header(s) => self.sections[s].title.clone(),
                    Entry::ShelfHead(k) => self.shelves[k].title.clone(),
                    _ => SharedString::default(),
                };
                let head = self.render_entry(head, window, cx);
                v_flex().child(head).when(!rows.is_empty(), |el| {
                    el.child(
                        v_flex()
                            .id(SharedString::from(format!(
                                "sidebar-{}",
                                name.to_lowercase()
                            )))
                            .role(gpui::accesskit::Role::List)
                            .aria_label(format!("{name} threads"))
                            .max_h(PINNED_MAX_H)
                            .overflow_y_scroll()
                            .a11y_scroll_area()
                            .children(rows),
                    )
                })
            })
            .collect();
        let theme = cx.theme();
        Some(
            v_flex()
                .id("sidebar-pinned")
                .key_context(keys::LIST_CONTEXT)
                .flex_shrink_0()
                .pb_1()
                .border_t_1()
                .border_color(theme.sidebar_border.opacity(0.6))
                .children(groups)
                .into_any_element(),
        )
    }

    pub(super) fn shelf_shown(&self, shelf: &Shelf) -> usize {
        match shelf.paged {
            true => shelf.items.len().min(self.paged_rows),
            false => shelf.items.len(),
        }
    }

    /// Opens or folds a shelf, or folds or opens a foldable section, by title.
    pub fn toggle(&mut self, title: &SharedString, cx: &mut Context<Self>) {
        let shelf = self.shelves.iter().any(|s| &s.title == title);
        let set = if shelf {
            &mut self.opened
        } else {
            &mut self.folded
        };
        let opening = !set.remove(title);
        if opening {
            set.insert(title.clone());
        }
        // An opened shelf near the list's bottom edge would open out of sight: bring its head to the top. Read where
        // it is before the rebuild, which forgets the drawn rows' bounds. Rows before it don't change.
        let head = self
            .entries
            .iter()
            .position(|e| matches!(*e, Entry::ShelfHead(k) if &self.shelves[k].title == title));
        let near_bottom = head
            .filter(|_| opening && shelf)
            .and_then(|h| self.list.bounds_for_item(h))
            .is_some_and(|b| b.bottom() + SHELF_ROOM > self.list.viewport_bounds().bottom());
        self.rows_changed(cx);
        if let Some(head) = head.filter(|_| near_bottom) {
            self.list.scroll_to(gpui::ListOffset {
                item_ix: head,
                offset_in_item: gpui::px(0.),
            });
        }
    }

    /// How many rows section or shelf `title` draws now, and whether a "Show N more" row follows.
    #[cfg(test)]
    pub fn drawn(&self, title: &str) -> (usize, bool) {
        let rows = self.entries.iter().filter(|e| match **e {
            Entry::Row(s, _) => self.sections[s].title.as_ref() == title,
            Entry::ShelfRow(k, _) => self.shelves[k].title.as_ref() == title,
            _ => false,
        });
        let more = self
            .entries
            .iter()
            .any(|e| matches!(*e, Entry::ShelfMore(k) if self.shelves[k].title.as_ref() == title));
        (rows.count(), more)
    }

    /// The paged shelf's "Show N more".
    pub fn show_more(&mut self, cx: &mut Context<Self>) {
        self.paged_rows += SETTLED_PAGE;
        self.rows_changed(cx);
    }

    /// A foldable section's or shelf's header (T3's "Working 1 ⌄", "Settled 227 ›"): title, count, chevron.
    pub(super) fn fold_head(
        &self,
        title: &SharedString,
        count: usize,
        open: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let theme = cx.theme();
        let t = title.clone();
        ui::row(SharedString::from(format!("fold-{title}")), false, theme)
            .aria_label(format!("{title} ({count})"))
            .aria_expanded(open)
            .debug_selector({
                let s = format!("fold-{title}");
                move || s.clone()
            })
            .text_size(ui::META)
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(theme.muted_foreground)
            .on_click(cx.listener(move |this, _, _, cx| this.toggle(&t, cx)))
            .child(div().flex_1().child(title.clone()))
            .child(
                div()
                    .font_weight(gpui::FontWeight::NORMAL)
                    .child(count.to_string()),
            )
            .child(
                Icon::new(if open {
                    SkyeIcon::ChevronDown
                } else {
                    SkyeIcon::ChevronRight
                })
                .size_3(),
            )
    }
}

#[cfg(test)]
pub(crate) const FOOTER_BUTTON_IDS: &[&str] = &["sidebar-update-check"];

/// The sidebar footer, as T3's: the update control at the row's end (the check button, or the update pill taking the
/// free space). Refresh threads lives in the command palette (and Settings → Keys) instead.
pub(super) fn footer(update: gpui::AnyElement) -> impl IntoElement {
    h_flex()
        .flex_shrink_0()
        .px_2()
        .py_2()
        .gap_0p5()
        .child(update)
}

/// The archived toggle and rows, then the bottom padding.
fn entries(archived: Option<&ArchivedRows>) -> Vec<Entry> {
    let mut out = Vec::new();
    // "Archived" at the end of the list, as the user guide says.
    if let Some(a) = archived.filter(|a| !a.items.is_empty()) {
        out.push(Entry::ArchivedHead);
        if a.open {
            out.extend((0..a.items.len()).map(Entry::Archived));
        }
    }
    out.push(Entry::End);
    out
}

/// One line of the sidebar's list: section `s`'s header, its row `i` or its empty state, the archived toggle and
/// rows, then the bottom padding.
#[derive(Clone, Copy)]
pub(super) enum Entry {
    Header(usize),
    Row(usize, usize),
    Empty(usize),
    /// Shelf `k`'s toggle row, its row `i`, its "Show N more" row.
    ShelfHead(usize),
    ShelfRow(usize, usize),
    ShelfMore(usize),
    ArchivedHead,
    Archived(usize),
    End,
}
