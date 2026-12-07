//! Items addressed by content keys (the diff viewer's virtualized rows): an end keeps the key the item resolved it
//! to, so a selection and its copy outlive rows that scroll away, as the old kit's content keys do.

use super::{Endpoint, Item, State};
use gpui::{App, GlobalElementId, Pixels, Point};
use std::rc::Rc;

/// The text between two keys in reading order.
type KeysCopyFn = Rc<dyn Fn((u64, u64), &App) -> String>;

/// How a keyed item reads a point and copies between two keys.
#[derive(Clone)]
pub struct Keyed {
    /// The key nearest a window point, read from the rows drawn this frame.
    pub resolve: Rc<dyn Fn(Point<Pixels>) -> Option<u64>>,
    /// The text between two keys in reading order, from every row, drawn or not.
    pub copy: KeysCopyFn,
}

impl State {
    /// `end` with the content key its item resolves its point to, when the item is keyed.
    pub(super) fn keyed(&self, mut end: Endpoint) -> Endpoint {
        end.content = self
            .all()
            .find(|i| i.key == end.key)
            .and_then(|i| (i.keyed.as_ref()?.resolve)(end.last_seen_at));
        end
    }

    /// The selection's two keys in `item`, in reading order. An end on another item reads as the key nearest its
    /// point, as the old kit reads a cursor outside the participant. `None` when no end is on `item` or nothing lies
    /// between them.
    pub(super) fn keys_in(&self, item: &Item) -> Option<(u64, u64)> {
        let keyed = item.keyed.as_ref()?;
        let (a, c) = (self.anchor.as_ref()?, self.cursor.as_ref()?);
        if a.key != item.key && c.key != item.key {
            return None;
        }
        let key = |e: &Endpoint| match e.content.filter(|_| e.key == item.key) {
            Some(k) => Some(k),
            None => (keyed.resolve)(self.resolve(e)),
        };
        let (a, c) = (key(a)?, key(c)?);
        (a != c).then_some((a.min(c), a.max(c)))
    }

    pub(in crate::selection) fn keys_of(&self, key: &GlobalElementId) -> Option<(u64, u64)> {
        self.keys_in(self.active().find(|i| &i.key == key)?)
    }

    /// Selects `keys` in the item `key` (select-all).
    pub(in crate::selection) fn select_keys(
        &mut self,
        key: &GlobalElementId,
        (from, to): (u64, u64),
    ) {
        let Some(origin) = self
            .active()
            .find(|i| &i.key == key)
            .map(|i| i.bounds.origin)
        else {
            return;
        };
        self.clear();
        let end = |content| Endpoint {
            key: key.clone(),
            from_origin: Point::default(),
            last_seen_at: origin,
            content: Some(content),
            pin: None,
        };
        self.anchor = Some(end(from));
        self.cursor = Some(end(to));
        self.hit_text = true;
        self.anchor_hit = true;
    }
}
