//! The diff viewer's selection as it was before 8g-2, on gpui-base's `TextSelection`: the reference the parity test
//! (`diff_viewer_parity_test`) compares ours with. Test-only; 8j deletes it with gpui-base.

use super::diff_viewer::DiffViewer;
use super::diff_viewer_select::{Geometry, key};
use gpui::{App, Bounds, Context, FocusHandle, Hitbox, Pixels, Point, Subscription, Window};
use gpui_base::{
    TextSelection, TextSelectionContentKey, TextSelectionHandle, TextSelectionRegistration,
    TextSelectionRun,
};
use std::{cell::RefCell, rc::Rc};

pub(super) struct Reference {
    handle: TextSelectionHandle,
    geometry: Rc<RefCell<Geometry>>,
    /// The key at the end of the last row, for select-all.
    last: Option<u64>,
    _changed: Subscription,
}

impl Reference {
    pub(super) fn new(
        geometry: Rc<RefCell<Geometry>>,
        keyed: crate::ui::selection::Keyed,
        last: Option<u64>,
        focus: FocusHandle,
        cx: &mut Context<DiffViewer>,
    ) -> Rc<Self> {
        let handle = TextSelectionHandle::new("", cx);
        let resolve = geometry.clone();
        handle.resolve_content_key_with(
            move |point, _| {
                let key = resolve.borrow().key_at(point)?;
                Some(TextSelectionContentKey::new(key))
            },
            cx,
        );
        let view = cx.weak_entity();
        let changed = handle.subscribe(
            move |_, cx| {
                let _ = view.update(cx, |_, cx| cx.notify());
            },
            cx,
        );
        let this = Rc::new(Self {
            handle: handle.clone(),
            geometry,
            last,
            _changed: changed,
        });
        let copied = Rc::downgrade(&this);
        handle.copy_with(
            move |cx| {
                let keys = copied.upgrade().and_then(|r| r.keys(cx));
                keys.map(|k| (keyed.copy)(k, cx)).unwrap_or_default()
            },
            cx,
        );
        handle.focus_with(move |window, cx| window.focus(&focus, cx), cx);
        this
    }

    /// The selection's two ends in reading order; everything after select-all. A drag that started here and left the
    /// viewer keeps its end where it last was over our text.
    pub(super) fn keys(&self, cx: &App) -> Option<(u64, u64)> {
        let (selection, geometry) = (&self.handle, &self.geometry);
        if selection.has_local_selection(cx) {
            return Some((0, self.last?));
        }
        let snapshot = selection.snapshot(cx)?;
        let ours = Some(selection.entity_id());
        let anchor = snapshot.anchor();
        let a = (anchor.entity_id() == ours)
            .then(|| anchor.content_key())
            .flatten()?
            .value();
        let cursor = snapshot.cursor();
        let b = match cursor.content_key().filter(|_| cursor.entity_id() == ours) {
            Some(key) => key.value(),
            None if snapshot.is_selecting() => {
                let at = snapshot.window_points()?.cursor();
                let key = geometry.borrow().key_at_window(at)?;
                geometry.borrow_mut().last_cursor = Some(key);
                key
            }
            None => geometry.borrow().last_cursor?,
        };
        (a != b).then_some((a.min(b), a.max(b)))
    }

    pub(super) fn select_all(&self, window: &mut Window, cx: &mut App) {
        TextSelection::clear(window, cx);
        self.handle.set_local_selection(true, cx);
    }

    pub(super) fn register(
        &self,
        hitbox: Hitbox,
        bounds: Bounds<Pixels>,
        scroll: Point<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let text_bounds = self
            .geometry
            .borrow()
            .runs
            .iter()
            .map(|run| run.visible)
            .collect();
        let registration = TextSelectionRegistration::new(hitbox, bounds)
            .with_scroll_offset(scroll)
            .with_text_bounds(text_bounds)
            .with_rendered_element(&self.handle, window, cx);
        self.handle.register(registration, window, cx);
    }

    pub(super) fn update_runs(&self, cx: &mut App) {
        let runs: Vec<_> = self
            .geometry
            .borrow()
            .runs
            .iter()
            .map(|run| {
                TextSelectionRun::new(run.text.clone(), run.layout.clone(), run.visible)
                    .with_document_order(key(run.line, 0))
            })
            .collect();
        self.handle.update_runs(&runs, cx);
    }
}
