//! The sidebar's thread filter: the store search over titles and message text, rerun when the list reloads.

use super::{Workspace, lock};
use gpui::{AppContext as _, Context, SharedString};
use skyelab_agent::thread_list::preview_text;

impl Workspace {
    /// The thread list changed (a load, a project switch, a finished turn): run the filter's search again.
    pub(super) fn rerun_search(&mut self, cx: &mut Context<Self>) {
        if let Some((q, _)) = &self.thread_search {
            let q = SharedString::from(q.clone());
            self.search_threads(q, cx);
        }
    }

    /// The sidebar's filter changed: search titles and message text of every project's threads.
    pub(super) fn search_threads(&mut self, query: SharedString, cx: &mut Context<Self>) {
        let query = query.trim().to_owned();
        if query.is_empty() {
            self.thread_search = None;
            self._search = None;
            return self.refresh_sidebar(cx);
        }
        // Keep the last answer until the new one lands, so rows don't flicker on a rerun.
        let kept = match self.thread_search.take() {
            Some((q, ids)) if q == query => ids,
            _ => None,
        };
        self.thread_search = Some((query.clone(), kept));
        self.refresh_sidebar(cx);
        let store = self.backend.store.clone();
        let task =
            cx.background_spawn(async move { lock(&store)?.search_threads(&query, None, 500) });
        self._search = Some(cx.spawn(async move |this, cx| {
            let found = task.await;
            let _ = this.update(cx, |this, cx| {
                match found {
                    Ok(found) => {
                        if let Some((_, hits)) = this.thread_search.as_mut() {
                            *hits = Some(
                                found
                                    .into_iter()
                                    .enumerate()
                                    .map(|(rank, h)| {
                                        (h.thread.id, (rank, h.snippet.map(|s| (s, h.marks))))
                                    })
                                    .collect(),
                            );
                        }
                    }
                    Err(e) => this.store_error = Some(format!("{e:#}").into()),
                }
                this.refresh_sidebar(cx);
            });
        }));
    }
}

/// A thread row's preview: while searching, its matched line with the typed words' ranges stands in for the last
/// reply.
pub(super) fn row_preview(
    hits: Option<&super::SearchHits>,
    replies: &std::collections::HashMap<i64, String>,
    id: i64,
) -> Option<(SharedString, Vec<std::ops::Range<usize>>)> {
    hits.and_then(|hits| hits.get(&id).and_then(|(_, line)| line.clone()))
        .or_else(|| replies.get(&id).map(|r| (preview_text(r), Vec::new())))
        .filter(|(p, _)| !p.is_empty())
        .map(|(p, marks)| (p.into(), marks))
}
