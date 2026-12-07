//! One leaf's text (a paragraph, a heading, a code block): `StyledText` with a run per mark, find marks painted behind
//! the glyphs they cover, and links that show a pointer and open on click.

use gpui::{
    App, Bounds, ClickEvent, CursorStyle, Element, ElementId, GlobalElementId, HighlightStyle,
    Hitbox, HitboxBehavior, Hsla, InspectorElementId, LayoutId, MouseButton, MouseClickEvent,
    MouseDownEvent, MouseUpEvent, Pixels, Point, SharedString, StyledText, TextLayout, TextRun,
    TextStyle, Window, point,
};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

pub type LinkFn = Arc<dyn Fn(&SharedString, &ClickEvent, &mut Window, &mut App)>;

/// A highlight over a range of the text, the font family it is set in when it names one, and whether it is inline
/// code (smaller, padded, on a chip: the inline flow lays it out).
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Run {
    pub style: HighlightStyle,
    pub family: Option<SharedString>,
    pub code: bool,
}

pub(super) struct Text {
    text: SharedString,
    runs: Vec<(Range<usize>, Run)>,
    links: Rc<Vec<(Range<usize>, SharedString)>>,
    backgrounds: Vec<(Range<usize>, Hsla)>,
    on_link: Option<LinkFn>,
    /// Where the text paints when not at its layout's origin (a flow piece at its exact place, not taffy's rounding).
    paint_origin: Option<Point<Pixels>>,
    styled: StyledText,
    /// Where it joins the window's selection, and the run it got this frame.
    pick: Option<super::select::Pick>,
    run: Option<usize>,
    link_id: Option<ElementId>,
    /// The link nodes it pushes (range, name, URL) when not one per link over its own text (a flow piece's).
    a11y_links: Option<Vec<(Range<usize>, SharedString, SharedString)>>,
}

pub(super) struct Prepainted {
    hitbox: Hitbox,
    scale: f32,
    link_nodes: Vec<(gpui::accesskit::NodeId, SharedString)>,
}

impl Text {
    pub fn new(text: SharedString, runs: Vec<(Range<usize>, Run)>) -> Self {
        Self {
            styled: StyledText::new(text.clone()),
            text,
            runs,
            links: Rc::default(),
            backgrounds: Vec::new(),
            on_link: None,
            paint_origin: None,
            pick: None,
            run: None,
            link_id: None,
            a11y_links: None,
        }
    }

    pub fn links(
        mut self,
        links: Vec<(Range<usize>, SharedString)>,
        on_link: Option<LinkFn>,
    ) -> Self {
        self.links = Rc::new(links);
        self.on_link = on_link;
        self
    }

    /// Gives its links accessibility nodes under `id`, unique among the text's siblings.
    pub fn link_id(mut self, id: impl Into<ElementId>) -> Self {
        self.link_id = Some(id.into());
        self
    }

    /// Pushes these link nodes instead of one per link over its text.
    pub fn a11y_links(mut self, links: Vec<(Range<usize>, SharedString, SharedString)>) -> Self {
        self.a11y_links = Some(links);
        self
    }

    pub fn paint_origin(mut self, origin: Point<Pixels>) -> Self {
        self.paint_origin = Some(origin);
        self
    }

    pub fn pick(mut self, pick: Option<super::select::Pick>) -> Self {
        self.pick = pick;
        self
    }

    pub fn backgrounds(mut self, backgrounds: Vec<(Range<usize>, Hsla)>) -> Self {
        self.backgrounds = backgrounds;
        self
    }

    /// Paints each range's color behind its text, row by row (find marks, the selection).
    fn paint_backgrounds(
        layout: &TextLayout,
        backgrounds: &[(Range<usize>, Hsla)],
        window: &mut Window,
    ) {
        let glyphs = glyph_boxes(layout);
        let origin = layout.bounds().origin;
        let line_height = layout.line_height();
        for (range, color) in backgrounds {
            for (row, left, right) in range_boxes(&glyphs, range.clone()) {
                window.paint_quad(gpui::fill(
                    Bounds::from_corners(
                        point(origin.x + left, origin.y + line_height * row as f32),
                        point(origin.x + right, origin.y + line_height * (row + 1) as f32),
                    ),
                    *color,
                ));
            }
        }
    }
}

/// The text runs for `len` bytes: each highlight refines `base` over its range.
pub(super) fn text_runs(
    len: usize,
    base: &TextStyle,
    runs: &[(Range<usize>, Run)],
) -> Vec<TextRun> {
    let mut out = Vec::with_capacity(runs.len() * 2 + 1);
    let mut ix = 0;
    for (range, run) in runs {
        if ix < range.start {
            out.push(base.clone().to_run(range.start - ix));
        }
        let mut text_run = base.clone().highlight(run.style).to_run(range.len());
        if let Some(family) = &run.family {
            text_run.font.family = family.clone();
        }
        out.push(text_run);
        ix = range.end;
    }
    if ix < len {
        out.push(base.to_run(len - ix));
    }
    out
}

fn link_at(
    layout: &TextLayout,
    links: &[(Range<usize>, SharedString)],
    at: gpui::Point<Pixels>,
) -> Option<SharedString> {
    let offset = layout.index_for_position(at).ok()?;
    links
        .iter()
        .find(|(r, _)| r.contains(&offset))
        .map(|(_, url)| url.clone())
}

impl Element for Text {
    type RequestLayoutState = ();
    type PrepaintState = Prepainted;

    fn id(&self) -> Option<ElementId> {
        self.link_id.clone().filter(|_| !self.links.is_empty())
    }

    fn a11y_role(&self) -> Option<gpui::accesskit::Role> {
        self.id().map(|_| gpui::accesskit::Role::Paragraph)
    }

    /// Named by its text: macOS reads a `Paragraph` as a group, and an unnamed one around each table link said
    /// nothing (#201).
    fn write_a11y_info(&self, node: &mut gpui::accesskit::Node) {
        node.set_label(super::link_nodes::name(&self.text));
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Prepainted,
        builder: &mut gpui::A11ySubtreeBuilder,
    ) {
        let named = self.a11y_links.clone().unwrap_or_else(|| {
            super::flow::piece_links(&self.links, &self.text, 0..self.text.len())
        });
        prepaint.link_nodes =
            super::link_nodes::push(builder, self.styled.layout(), &named, prepaint.scale);
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let runs = text_runs(self.text.len(), &window.text_style(), &self.runs);
        self.styled = StyledText::new(self.text.clone()).with_runs(runs);
        let (layout, _) = self.styled.request_layout(id, inspector, window, cx);
        (layout, ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Prepainted {
        let bounds = Bounds::new(self.paint_origin.unwrap_or(bounds.origin), bounds.size);
        self.styled
            .prepaint(id, inspector, bounds, &mut (), window, cx);
        self.run = self
            .pick
            .as_ref()
            .map(|p| p.push(self.text.clone(), self.styled.layout().clone(), window));
        Prepainted {
            hitbox: window.insert_hitbox(bounds, HitboxBehavior::Normal),
            scale: window.scale_factor(),
            link_nodes: Vec::new(),
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        prepainted: &mut Prepainted,
        window: &mut Window,
        cx: &mut App,
    ) {
        super::link_nodes::listen(window, &prepainted.link_nodes, self.on_link.as_ref());
        let hitbox = &prepainted.hitbox;
        let layout = self.styled.layout().clone();
        let selected = self
            .pick
            .as_ref()
            .zip(self.run)
            .and_then(|(p, run)| p.range(run, window, cx));
        if let Some(range) = selected {
            let color = crate::ActiveTheme::theme(cx).selection;
            Self::paint_backgrounds(&layout, &[(range, color)], window);
        }
        if !self.backgrounds.is_empty() {
            Self::paint_backgrounds(&layout, &self.backgrounds, window);
        }
        let _ = layout.paint_background(window, cx);
        let _ = layout.paint_foreground(window, cx);
        if self.links.is_empty() {
            return;
        }
        // Only text under the pointer reads where it is, so a moving pointer redraws nothing else.
        if hitbox.is_hovered(window)
            && link_at(&layout, &self.links, window.mouse_position()).is_some()
        {
            window.set_cursor_style(CursorStyle::PointingHand, hitbox);
        }
        let (links, hitbox, on_link) = (self.links.clone(), hitbox.clone(), self.on_link.clone());
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            // A right press opens the text's context menu (and is what AXShowMenu sends): it never follows a link.
            if !phase.bubble()
                || !hitbox.is_hovered(window)
                || !matches!(event.button, MouseButton::Left | MouseButton::Middle)
            {
                return;
            }
            let Some(url) = link_at(&layout, &links, event.position) else {
                return;
            };
            // A left drag that ends on a link selected text; only a click opens it.
            if event.button == MouseButton::Left
                && !crate::selection::selected_text(window, cx).is_empty()
            {
                return;
            }
            cx.stop_propagation();
            let click = ClickEvent::Mouse(MouseClickEvent {
                down: MouseDownEvent {
                    button: event.button,
                    position: event.position,
                    modifiers: event.modifiers,
                    click_count: event.click_count,
                    first_mouse: false,
                },
                up: event.clone(),
            });
            match &on_link {
                Some(on_link) => on_link(&url, &click, window, cx),
                None => cx.open_url(&url),
            }
        });
    }
}

/// Where one glyph paints: the text it draws, its row and horizontal extent from the text's origin.
pub(super) struct GlyphBox {
    text: Range<usize>,
    row: usize,
    left: Pixels,
    right: Pixels,
}

/// Every glyph of `layout`, sorted by the text it draws; a glyph reaches to the next one on its row, or the row's end.
pub(super) fn glyph_boxes(layout: &TextLayout) -> Vec<GlyphBox> {
    let mut boxes = Vec::new();
    let (mut row, mut line_start) = (0, 0);
    for line in layout.line_layouts() {
        let unwrapped = &line.unwrapped_layout;
        let glyphs: Vec<_> = unwrapped
            .runs
            .iter()
            .flat_map(|r| r.glyphs.iter())
            .collect();
        let run_starts: Vec<usize> = unwrapped
            .runs
            .iter()
            .scan(0, |at, r| {
                let start = *at;
                *at += r.glyphs.len();
                Some(start)
            })
            .collect();
        let row_starts = line
            .wrap_boundaries
            .iter()
            .map(|b| run_starts[b.run_ix] + b.glyph_ix);
        let first = boxes.len();
        let mut from = 0;
        for (in_line, to) in row_starts.chain([glyphs.len()]).enumerate() {
            let start_x = if in_line == 0 {
                Pixels::ZERO
            } else {
                glyphs[from].position.x
            };
            let end_x = glyphs.get(to).map_or(unwrapped.width, |g| g.position.x);
            for ix in from..to {
                let right = if ix + 1 < to {
                    glyphs[ix + 1].position.x
                } else {
                    end_x
                };
                boxes.push(GlyphBox {
                    text: line_start + glyphs[ix].index..line_start + glyphs[ix].index,
                    row: row + in_line,
                    left: glyphs[ix].position.x - start_x,
                    right: right - start_x,
                });
            }
            from = to;
        }
        let mine = &mut boxes[first..];
        mine.sort_by_key(|g| g.text.start);
        let line_end = line_start + line.len();
        for ix in 0..mine.len() {
            let start = mine[ix].text.start;
            mine[ix].text.end = mine[ix + 1..]
                .iter()
                .map(|g| g.text.start)
                .find(|next| *next > start)
                .unwrap_or(line_end);
        }
        row += line.wrap_boundaries.len() + 1;
        line_start = line_end + 1;
    }
    boxes
}

/// The boxes behind `range`: every glyph drawing some of it, joined where they touch on a row.
pub(super) fn range_boxes(
    glyphs: &[GlyphBox],
    range: Range<usize>,
) -> Vec<(usize, Pixels, Pixels)> {
    let first = glyphs.partition_point(|g| g.text.end <= range.start);
    let mut hits: Vec<_> = glyphs[first..]
        .iter()
        .take_while(|g| g.text.start < range.end)
        .map(|g| (g.row, g.left, g.right))
        .collect();
    hits.sort_by(|a, b| {
        (a.0, a.1)
            .partial_cmp(&(b.0, b.1))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut out: Vec<(usize, Pixels, Pixels)> = Vec::with_capacity(hits.len());
    for (row, left, right) in hits {
        match out.last_mut() {
            Some(last) if last.0 == row && left <= last.2 => last.2 = last.2.max(right),
            _ => out.push((row, left, right)),
        }
    }
    out
}
