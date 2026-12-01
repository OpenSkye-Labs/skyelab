//! A paragraph with inline code or images among its text, drawn as the engine's inline flow: its own line breaking
//! (`wrap.rs`) and layout (`flow_layout.rs`), then each piece painted on its own: a chip's box, the piece's text on
//! one line at its size with its links, find marks and fades, or an image.

use super::flow_layout::{Fragment, Layout, layout};
use super::image;
use super::text::{LinkFn, Run, Text};
use super::wrap::{inset, slice};
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Corners, DefiniteLength, Element, ElementId,
    GlobalElementId, Hsla, ImageSource, InspectorElementId, IntoElement, LayoutId, Pixels,
    Refineable as _, SharedString, Size, TextStyle, TextStyleRefinement, WhiteSpace, Window, point,
    size,
};
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

pub(super) struct TextItem {
    /// Where it starts in its paragraph's text.
    pub start: usize,
    pub text: SharedString,
    pub runs: Vec<(Range<usize>, Run)>,
    pub links: Vec<(Range<usize>, SharedString)>,
    pub marks: Vec<(Range<usize>, Hsla)>,
}

pub(super) struct ImageItem {
    pub source: ImageSource,
    /// The URL it opens and its accessible name.
    pub link: Option<(SharedString, SharedString)>,
    pub size: (Option<DefiniteLength>, Option<DefiniteLength>),
}

pub(super) enum Item {
    Text(TextItem),
    Image(ImageItem),
}

impl Item {
    /// Its length in the flow: its text's, or one byte for an image.
    pub fn len(&self) -> usize {
        match self {
            Item::Text(t) => t.text.len(),
            Item::Image(_) => 1,
        }
    }
}

/// The links a piece of `text` (its `piece` range) names for accessibility: each that starts in it, over its part of
/// the piece (in the piece's offsets) and named by its whole text, so a link the flow wraps over several pieces is one
/// node (#187). A blank link names nothing.
pub(super) fn piece_links(
    links: &[(Range<usize>, SharedString)],
    text: &str,
    piece: Range<usize>,
) -> Vec<(Range<usize>, SharedString, SharedString)> {
    links
        .iter()
        .filter(|(r, _)| piece.contains(&r.start))
        .filter_map(|(r, url)| {
            let name = text.get(r.clone()).filter(|t| !t.trim().is_empty())?;
            let local = r.start - piece.start..r.end.min(piece.end) - piece.start;
            Some((local, SharedString::from(name.to_owned()), url.clone()))
        })
        .collect()
}

pub(super) struct Flow {
    id: ElementId,
    items: Rc<Vec<Item>>,
    on_link: Option<LinkFn>,
    chip_radius: Pixels,
    pick: Option<super::select::Pick>,
}

impl Flow {
    pub fn new(
        id: impl Into<ElementId>,
        items: Vec<Item>,
        on_link: Option<LinkFn>,
        chip_radius: Pixels,
    ) -> Self {
        Self {
            id: id.into(),
            items: Rc::new(items),
            on_link,
            chip_radius,
            pick: None,
        }
    }

    /// The paragraph's place in the window's selection (offset 0 of its text).
    pub fn pick(mut self, pick: Option<super::select::Pick>) -> Self {
        self.pick = pick;
        self
    }
}

pub(super) struct FlowState {
    style: TextStyle,
    rem: Pixels,
    /// The layout the last measurement gave, which is the one painted.
    current: Rc<RefCell<Option<Rc<Layout>>>>,
}

pub(super) struct Painted {
    element: AnyElement,
    chip: Option<(Bounds<Pixels>, Option<Hsla>)>,
}

impl Element for Flow {
    type RequestLayoutState = FlowState;
    type PrepaintState = Vec<Painted>;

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
    ) -> (LayoutId, FlowState) {
        let (style, rem, line_height) =
            (window.text_style(), window.rem_size(), window.line_height());
        let images: Vec<Option<Size<Pixels>>> = self
            .items
            .iter()
            .enumerate()
            .map(|(ix, item)| match item {
                Item::Image(i) => Some(image::measure(
                    ix,
                    &i.source,
                    i.size,
                    line_height,
                    window,
                    cx,
                )),
                Item::Text(_) => None,
            })
            .collect();
        let current: Rc<RefCell<Option<Rc<Layout>>>> = Rc::default();
        // shortcut: layouts are kept for one frame (one per width taffy asks for); the engine keeps them across
        // frames. 7d-1c-2's perf run matched main without it; port it if a profile shows the flow.
        let layouts: RefCell<Vec<Rc<Layout>>> = RefCell::default();
        let (items, measure_style, painted) = (self.items.clone(), style.clone(), current.clone());
        let id = window.request_measured_layout(
            Default::default(),
            move |known, available, window, _| {
                let wrap = if measure_style.white_space == WhiteSpace::Normal {
                    known.width.or(match available.width {
                        AvailableSpace::Definite(w) => Some(w),
                        _ => None,
                    })
                } else {
                    None
                };
                let found = layouts.borrow().iter().find(|l| l.wrap == wrap).cloned();
                let laid = found.unwrap_or_else(|| {
                    let laid = Rc::new(window.with_rem_size(Some(rem), |window| {
                        layout(&items, &images, &measure_style, wrap, window)
                    }));
                    layouts.borrow_mut().push(laid.clone());
                    laid
                });
                let size = laid.size;
                *painted.borrow_mut() = Some(laid);
                size
            },
        );
        (
            id,
            FlowState {
                style,
                rem,
                current,
            },
        )
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut FlowState,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<Painted> {
        let Some(laid) = state.current.borrow().clone() else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(laid.fragments.len());
        for fragment in &laid.fragments {
            match fragment {
                Fragment::Text {
                    item,
                    origin,
                    size: piece,
                    range,
                    font_size,
                    text,
                    runs,
                    code_box,
                } => {
                    let Item::Text(t) = &self.items[*item] else {
                        continue;
                    };
                    let side = inset(runs);
                    let mut style = state.style.clone();
                    style.font_size = (*font_size).into();
                    style.line_height = piece.height.into();
                    style.white_space = WhiteSpace::Nowrap;
                    let at = bounds.origin + *origin + point(side, Pixels::ZERO);
                    let links = slice(&t.links, range.start, range.end);
                    let mut text = Text::new(text.clone(), runs.clone());
                    if !links.is_empty() {
                        text = text.link_id(SharedString::from(format!(
                            "own-links-{item}-{}",
                            range.start
                        )));
                    }
                    let mut element = text
                        .links(links, self.on_link.clone())
                        .a11y_links(piece_links(&t.links, &t.text, range.clone()))
                        .backgrounds(slice(&t.marks, range.start, range.end))
                        .pick(self.pick.as_ref().map(|p| super::select::Pick {
                            offset: p.offset + t.start + range.start,
                            flow: true,
                            ..p.clone()
                        }))
                        .paint_origin(at)
                        .into_any_element();
                    let room = size(
                        AvailableSpace::Definite(piece.width - side * 2.),
                        AvailableSpace::Definite(piece.height),
                    );
                    window.with_rem_size(Some(state.rem), |window| {
                        window.with_text_style(
                            Some(style.subtract(&TextStyleRefinement::default())),
                            |window| element.prepaint_as_root(at, room, window, cx),
                        )
                    });
                    let chip =
                        code_box.map(|(b, c)| (Bounds::new(bounds.origin + b.origin, b.size), c));
                    out.push(Painted { element, chip });
                }
                Fragment::Image {
                    item,
                    origin,
                    size: at,
                } => {
                    let Item::Image(i) = &self.items[*item] else {
                        continue;
                    };
                    let mut element = image::element(
                        out.len(),
                        &i.source,
                        i.link.clone(),
                        (Some(at.width.into()), Some(at.height.into())),
                        self.on_link.clone(),
                    );
                    let room = size(
                        AvailableSpace::Definite(at.width),
                        AvailableSpace::Definite(at.height),
                    );
                    element.prepaint_as_root(bounds.origin + *origin, room, window, cx);
                    out.push(Painted {
                        element,
                        chip: None,
                    });
                }
            }
        }
        out
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut FlowState,
        painted: &mut Vec<Painted>,
        window: &mut Window,
        cx: &mut App,
    ) {
        for Painted { element, chip } in painted {
            if let Some((bounds, color)) = chip {
                let r = gpui::AbsoluteLength::Pixels(self.chip_radius);
                let style = gpui::Style {
                    corner_radii: Corners {
                        top_left: r,
                        top_right: r,
                        bottom_right: r,
                        bottom_left: r,
                    },
                    background: color.map(Into::into),
                    ..Default::default()
                };
                style.paint(*bounds, window, cx, |_, _| {});
            }
            element.paint(window, cx);
        }
    }
}
