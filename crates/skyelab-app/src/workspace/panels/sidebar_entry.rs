//! One line of the sidebar's list: a section header, a thread or project row, a shelf, the archived toggle.

use super::*;

/// Room above a section header.
const SECTION_GAP: f32 = 24.;
/// Room between a header and its first row.
const UNDER_HEAD: f32 = 8.;
/// Room between two rows: their cards read apart.
const ROW_GAP: f32 = 6.;

impl Sidebar {
    /// List line `ix`: 24 px above a section header (the groups read apart), 8 under it, 6 between rows.
    pub(super) fn render_entry(
        &self,
        ix: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let fade_now = ui::motion::Appeared::now(cx);
        let ring = cx.theme().ring;
        let theme = cx.theme();
        let now = (self.clock.now)();
        let (top, el) = match self.entries[ix] {
            Entry::Header(s) if self.sections[s].foldable => {
                let s = &self.sections[s];
                let open = !self.folded.contains(&s.title);
                let head = self.fold_head(&s.title, s.items.len(), open, cx);
                let head = focusable(head, self.row_focus(ix), window, ring);
                (if ix == 0 { 0. } else { SECTION_GAP }, head)
            }
            Entry::ShelfHead(k) => {
                let shelf = &self.shelves[k];
                let open = self.opened.contains(&shelf.title);
                let head = self.fold_head(&shelf.title, shelf.items.len(), open, cx);
                // The pinned Settled head sits right under its divider.
                let top = if shelf.paged { 4. } else { SECTION_GAP };
                (top, focusable(head, self.row_focus(ix), window, ring))
            }
            Entry::ShelfRow(k, i) => (
                ROW_GAP,
                self.row(
                    ix,
                    &self.shelves[k].items[i],
                    false,
                    (now, fade_now),
                    window,
                    theme,
                ),
            ),
            Entry::ShelfMore(k) => {
                let more = (self.shelves[k].items.len() - self.shelf_shown(&self.shelves[k]))
                    .min(SETTLED_PAGE);
                let row = ui::row("shelf-more", false, theme)
                    .aria_label(format!("Show {more} more"))
                    .pl(gpui::px(THREAD_INDENT))
                    .text_size(ui::META)
                    .text_color(theme.muted_foreground)
                    .on_click(cx.listener(|this, _, _, cx| this.show_more(cx)))
                    .child(format!("Show {more} more"));
                (
                    ROW_GAP,
                    focusable(row, self.row_focus(ix), window, theme.ring),
                )
            }
            Entry::Header(s) => {
                let s = &self.sections[s];
                let header = ui::SectionHeader::new(s.title.clone())
                    .when_some(section_button(s), |h, b| h.trailing(b));
                (
                    if ix == 0 { 0. } else { SECTION_GAP },
                    header.into_any_element(),
                )
            }
            Entry::Empty(s) => {
                let s = &self.sections[s];
                let empty = ui::EmptyState::new(s.empty_title.clone()).hint(s.empty_hint.clone());
                (4., empty.into_any_element())
            }
            Entry::Row(s, i) => {
                let row = self.row(
                    ix,
                    &self.sections[s].items[i],
                    false,
                    (now, fade_now),
                    window,
                    theme,
                );
                (if i == 0 { UNDER_HEAD } else { ROW_GAP }, row)
            }
            Entry::ArchivedHead => {
                let head = self.archived_head(theme);
                let head = focusable(head, self.row_focus(ix), window, theme.ring);
                (if ix == 0 { 0. } else { SECTION_GAP }, head)
            }
            Entry::Archived(i) => match &self.archived {
                Some(a) => (
                    ROW_GAP,
                    self.row(ix, &a.items[i], true, (now, fade_now), window, theme),
                ),
                None => (0., div().into_any_element()),
            },
            Entry::End => (12., div().into_any_element()),
        };
        div().px_2().pt(gpui::px(top)).child(el).into_any_element()
    }

    fn row(
        &self,
        ix: usize,
        item: &SidebarItem,
        indent: bool,
        (now, fade_now): (i64, ui::motion::Appeared),
        window: &Window,
        theme: &crate::ui::Theme,
    ) -> AnyElement {
        let row = sidebar_row(
            item,
            self.marks.get(&item.id),
            indent,
            super::sidebar_rows::RowLook {
                cards: !self.cards_held,
                searching: self.searching,
                now,
                meta: self.meta.clone(),
                focus: self.row_focus(ix),
            },
            &self.snooze,
            window,
            theme,
        );
        let since = self
            .appeared
            .as_ref()
            .filter(|a| a.0 == item.id)
            .map(|a| a.1);
        ui::motion::appear_since(row, since, fade_now, item.id.clone())
    }

    /// The archived threads' toggle row ("Archived 3").
    fn archived_head(&self, theme: &crate::ui::Theme) -> gpui::Stateful<gpui::Div> {
        let (open, count, toggle) = self.archived.as_ref().map_or((false, 0, None), |a| {
            (a.open, a.items.len(), Some(a.toggle.boxed_clone()))
        });
        ui::row("archived-toggle", false, theme)
            .aria_label(format!("Archived ({count})"))
            .aria_expanded(open)
            .pl(gpui::px(THREAD_INDENT))
            .text_size(ui::META)
            .text_color(theme.muted_foreground)
            .on_click(move |_, window, cx| {
                if let Some(t) = &toggle {
                    dispatch(t.boxed_clone(), window, cx)
                }
            })
            .child(
                Icon::new(if open {
                    SkyeIcon::ChevronDown
                } else {
                    SkyeIcon::ChevronRight
                })
                .size_3(),
            )
            .child(Icon::new(SkyeIcon::Archive).size_3())
            .child(div().flex_1().child("Archived"))
            .child(count.to_string())
    }
}
