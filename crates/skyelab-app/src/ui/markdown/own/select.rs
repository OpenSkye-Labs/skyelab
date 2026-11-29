//! A reply's text on the window's selection (`ui::selection`): every text piece it paints this frame is one run of
//! one item, and its copy is the engine's plain text (`copy.rs`).

use super::blocks::Key;
use crate::ui::selection::{self, Run};
use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, HitboxBehavior,
    InspectorElementId, LayoutId, Pixels, TextLayout, Window,
};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// The key a leaf joins the selection under: its own, or for a leaf without a source span (an HTML child) the
/// address of its node in the parse, which drawing and copy both walk.
pub(crate) fn leaf_key<T>(key: Option<Key>, node: &T) -> Key {
    key.unwrap_or((std::ptr::from_ref(node).addr(), usize::MAX))
}

/// What a reply painted this frame, for its selection.
#[derive(Default)]
pub(crate) struct Frame {
    pub key: Option<GlobalElementId>,
    /// Each run's leaf, where it starts in the leaf's text, and the run.
    pub runs: Vec<(Key, usize, Run)>,
    pub cells: HashMap<Key, Bounds<Pixels>>,
    /// Each custom block's (a diagram's) address in the parse and bounds.
    pub customs: Vec<(usize, Bounds<Pixels>)>,
}

pub(crate) type FrameRef = Rc<RefCell<Frame>>;

/// Where a text piece sits in its reply: the frame it joins, its leaf, and its start in the leaf's text.
#[derive(Clone)]
pub(crate) struct Pick {
    pub frame: FrameRef,
    pub leaf: Key,
    pub offset: usize,
    /// A piece of an inline flow.
    pub flow: bool,
}

impl Pick {
    /// Joins this frame's runs; the index it gets is the one [`Pick::range`] asks for.
    pub fn push(&self, text: gpui::SharedString, layout: TextLayout) -> usize {
        let mut frame = self.frame.borrow_mut();
        frame.runs.push((
            self.leaf,
            self.offset,
            Run {
                text,
                layout,
                cell: None,
                group: 0,
                flow: self.flow,
            },
        ));
        frame.runs.len() - 1
    }

    pub fn range(&self, run: usize, window: &Window, cx: &App) -> Option<std::ops::Range<usize>> {
        let key = self.frame.borrow().key.clone()?;
        selection::range_of_run(&key, run, window, cx)
    }
}

/// What a [`Mark`] records.
pub(crate) enum Marked {
    /// A custom block, by its address in the parse: it has no text, so it is selected whole.
    Custom(usize),
    Cell(Key),
}

/// Records its child's bounds in the frame before the child lays out its text.
pub(crate) struct Mark {
    pub frame: FrameRef,
    pub what: Marked,
    pub child: AnyElement,
}

impl Element for Mark {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        {
            let mut frame = self.frame.borrow_mut();
            match self.what {
                Marked::Custom(ix) => frame.customs.push((ix, bounds)),
                Marked::Cell(key) => {
                    frame.cells.insert(key, bounds);
                }
            }
        }
        self.child.prepaint(window, cx);
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Marked::Custom(_) = self.what {
            let key = self.frame.borrow().key.clone();
            let band = key.and_then(|k| selection::band_of(&k, window, cx));
            if band.is_some_and(|b| selection::covers_block(bounds, b)) {
                window.paint_quad(gpui::fill(
                    bounds,
                    crate::ui::ActiveTheme::theme(cx).selection,
                ));
            }
        }
        self.child.paint(window, cx);
    }
}

/// Builds a reply's copy from its runs' leaves and its diagrams' bounds.
pub(crate) type CopyMaker =
    dyn Fn(&[(Key, usize)], &[(usize, Bounds<Pixels>)]) -> selection::CopyFn;

/// A reply's view: clears the frame, lays its text out, then joins the selection as one item.
pub(crate) struct Register {
    pub id: ElementId,
    pub frame: FrameRef,
    pub copy: Rc<CopyMaker>,
    pub child: AnyElement,
}

impl Element for Register {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }
    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        *self.frame.borrow_mut() = Frame {
            key: id.cloned(),
            ..Frame::default()
        };
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        self.child.prepaint(window, cx);
        let Some(key) = id else { return };
        let mut frame = self.frame.borrow_mut();
        let Frame {
            runs,
            cells,
            customs,
            ..
        } = &mut *frame;
        let mut groups: HashMap<Key, usize> = HashMap::new();
        let mut metas = Vec::with_capacity(runs.len());
        let runs: Vec<Run> = runs
            .iter()
            .enumerate()
            .map(|(ix, (leaf, offset, run))| {
                metas.push((*leaf, *offset));
                Run {
                    text: run.text.clone(),
                    layout: run.layout.clone(),
                    cell: cells.get(leaf).copied(),
                    group: *groups.entry(*leaf).or_insert(ix),
                    flow: run.flow,
                }
            })
            .collect();
        let copy = (self.copy)(&metas, customs);
        drop(frame);
        selection::register(key, bounds, hitbox, runs, copy, window, cx);
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}
