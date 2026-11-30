//! A markdown view's state: the text it was given, our parse of it, find marks and the stream fade. Appends parse in
//! the background, the last top-level block again with what came after it; a replace of up to 4 KB parses at once
//! so its first layout has its height, a longer one in the background. Appends queued while a parse runs are parsed
//! together when it ends.

use super::blocks::{self, Leaf};
use super::fade::{Fade, Motion};
use super::view::Hooks;
use crate::text_input_a11y::{self, Runs};
use gpui::{Context, Hsla, IntoElement, Render, Window};
use skyelab_core::markdown::{BlockParser, Document, Rendered};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

const MAX_SYNC_REPLACE: usize = 4096;
const FADE_TICK: Duration = Duration::from_millis(33);

/// The text a view renders (what find searches and plain copy writes), as of its last parse.
#[derive(Clone, Debug, Default)]
pub struct RenderedText(Arc<Rendered>);

impl RenderedText {
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl PartialEq for RenderedText {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || self.as_str() == other.as_str()
    }
}

/// A find mark: a range of the rendered text painted in `color`.
#[derive(Clone, Debug, PartialEq)]
pub struct RangeHighlight {
    range: Range<usize>,
    color: Hsla,
}

impl RangeHighlight {
    pub fn new(range: Range<usize>, color: Hsla) -> Self {
        Self { range, color }
    }
}

/// A find mark outside the rendered text, or off its char boundaries.
#[derive(Debug, PartialEq)]
pub struct RangeHighlightError(pub Range<usize>);

/// A background parse's input: the last parse, the text to reach, the replace it belongs to, the block parser, and
/// whether it parses the whole text (a replace, or a new parser) rather than appending to the last parse.
type Work = (Document, String, u64, Option<Arc<BlockParser>>, bool);

pub struct TextViewState {
    text: String,
    doc: Document,
    rendered: RenderedText,
    leaves: Vec<Leaf>,
    parser: Option<Arc<BlockParser>>,
    parsing: bool,
    /// The next background parse parses the whole text: a long replace, or a parser that came after the text.
    full: bool,
    /// Bumped by every replace, so a background parse of older text never lands.
    generation: u64,
    parse_count: usize,
    marks: Vec<(Range<usize>, Hsla)>,
    fades: HashMap<blocks::Key, Fade>,
    fade_tick: bool,
    pub(super) hooks: Hooks,
    pub(super) highlights: std::cell::RefCell<blocks::HighlightCache>,
    images: std::cell::RefCell<super::image::ImageCache>,
    /// The rendered text's runs for a screen reader, with the text and scale they were made for.
    a11y: std::cell::RefCell<Option<(RenderedText, f32, Rc<Runs>)>>,
    /// What the view painted this frame, for the window's selection.
    pub(super) frame: super::select::FrameRef,
}

impl TextViewState {
    pub fn markdown(text: &str, cx: &mut Context<Self>) -> Self {
        let mut state = Self {
            text: String::new(),
            doc: Document::default(),
            rendered: RenderedText::default(),
            leaves: Vec::new(),
            parser: None,
            parsing: false,
            full: false,
            generation: 0,
            parse_count: 0,
            marks: Vec::new(),
            fades: HashMap::new(),
            fade_tick: false,
            hooks: Hooks::default(),
            highlights: Default::default(),
            images: Default::default(),
            a11y: Default::default(),
            frame: Default::default(),
        };
        state.set_text(text, cx);
        state
    }

    pub fn set_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.text == text {
            return;
        }
        if !self.text.is_empty()
            && let Some(delta) = text.strip_prefix(self.text.as_str())
        {
            self.push_str(delta, cx);
            return;
        }
        self.replace(text.to_owned(), cx);
    }

    pub fn push_str(&mut self, delta: &str, cx: &mut Context<Self>) {
        if delta.is_empty() {
            return;
        }
        self.text.push_str(delta);
        self.schedule(cx);
    }

    fn replace(&mut self, text: String, cx: &mut Context<Self>) {
        self.generation += 1;
        // A re-parse of the same text (the block parser arriving on the first draw) keeps the fades it started.
        if text != self.doc.source() {
            self.fades.clear();
        }
        self.text = text;
        if self.text.len() <= MAX_SYNC_REPLACE {
            let doc = Document::parse(&self.text, self.parser.as_deref());
            self.full = false;
            self.commit(doc, false, cx.background_executor().now());
            cx.notify();
        } else {
            self.full = true;
            self.schedule(cx);
        }
    }

    /// Starts a background parse unless one runs; it takes whatever text is there when it starts, and the next one
    /// what arrived during it.
    fn schedule(&mut self, cx: &mut Context<Self>) {
        if self.parsing {
            return;
        }
        self.parsing = true;
        cx.spawn(async move |this, cx| {
            loop {
                let Ok(Some((mut doc, text, generation, parser, full))) =
                    this.update(cx, |s, _| s.work())
                else {
                    return;
                };
                let doc = cx
                    .background_executor()
                    .spawn(async move {
                        let parser = parser.as_deref();
                        match text.strip_prefix(doc.source()) {
                            Some(delta) if !full && !doc.source().is_empty() => {
                                doc.append(delta, parser)
                            }
                            _ => doc = Document::parse(&text, parser),
                        }
                        doc
                    })
                    .await;
                let _ = this.update(cx, |s, cx| {
                    if s.generation == generation {
                        let append = !full
                            && doc.source().starts_with(s.doc.source())
                            && !s.doc.source().is_empty();
                        s.commit(doc, append, cx.background_executor().now());
                        cx.notify();
                    }
                });
            }
        })
        .detach();
    }

    /// What the next background parse works on, or `None` (and the parse loop ends) when the parse is current.
    fn work(&mut self) -> Option<Work> {
        if !self.full && self.doc.source() == self.text {
            self.parsing = false;
            return None;
        }
        let full = std::mem::take(&mut self.full);
        Some((
            self.doc.clone(),
            self.text.clone(),
            self.generation,
            self.parser.clone(),
            full,
        ))
    }

    fn commit(&mut self, doc: Document, append: bool, now: Instant) {
        let leaves = blocks::leaves(doc.blocks());
        // Text set on an empty view is all new blocks: a live one fades in from its first words.
        let fresh = self.doc.source().is_empty();
        if (append || fresh) && !self.hooks.motion.fade.is_zero() {
            self.record_fades(&doc, &leaves, now);
        } else if doc.source() != self.doc.source() {
            self.fades.clear();
        }
        let rendered = RenderedText(Arc::new(doc.rendered()));
        // Marks follow the text they were set on: one whose text changed goes until find sets marks again.
        let old = self.rendered.as_str();
        self.marks.retain(|(r, _)| {
            old.get(r.clone()).is_some() && rendered.as_str().get(r.clone()) == old.get(r.clone())
        });
        self.doc = doc;
        self.rendered = rendered;
        self.leaves = leaves;
        self.parse_count += 1;
    }

    /// The leaves of the blocks the append reached fade in what changed in them since the last parse.
    fn record_fades(&mut self, doc: &Document, leaves: &[Leaf], now: Instant) {
        let origin = self.doc.source().len();
        let reached = doc
            .blocks()
            .iter()
            .rev()
            .take_while(|b| b.span().is_none_or(|s| s.end > origin))
            .filter_map(|b| b.span().map(|s| s.start))
            .min();
        let Some(from) = reached else { return };
        let olds: HashMap<blocks::Key, &str> = self
            .leaves
            .iter()
            .map(|o| (o.key, o.text.as_str()))
            .collect();
        for leaf in leaves.iter().filter(|l| l.key.0 >= from) {
            let old = olds.get(&leaf.key).copied().unwrap_or("");
            self.fades
                .entry(leaf.key)
                .or_insert_with(|| Fade::new(self.hooks.motion))
                .record(old, &leaf.text, now);
        }
    }

    pub(super) fn doc(&self) -> &Document {
        &self.doc
    }

    /// The text this view renders, which find marks index: as of the last parse that landed.
    pub fn rendered_text(&self) -> RenderedText {
        self.rendered.clone()
    }

    /// The rendered text as text runs, as the engine's view gives a screen reader its body; kept until the text or
    /// the scale changes, so a long reply isn't split into characters again on every frame.
    /// Without an accessibility client the runs aren't drawn: don't keep them.
    pub(crate) fn drop_a11y_runs(&self) {
        self.a11y.borrow_mut().take();
    }

    // shortcut: runs keep a String per character (the kit's input runs); the engine keeps each run's text and byte
    // lengths, about 3 bytes a character. Slim `Runs` if a profile with VoiceOver on shows it.
    pub(crate) fn a11y_runs(&self, scale: f32) -> Rc<Runs> {
        let mut cached = self.a11y.borrow_mut();
        if let Some((text, at, runs)) = &*cached
            && *at == scale
            && *text == self.rendered
        {
            return runs.clone();
        }
        let runs = Rc::new(text_input_a11y::read_only(self.rendered.as_str(), scale));
        *cached = Some((self.rendered.clone(), scale, runs.clone()));
        runs
    }

    pub fn set_range_highlights(
        &mut self,
        marks: impl IntoIterator<Item = RangeHighlight>,
        cx: &mut Context<Self>,
    ) -> Result<(), RangeHighlightError> {
        let text = self.rendered.as_str();
        let marks = marks
            .into_iter()
            .map(|m| match text.get(m.range.clone()) {
                Some(_) => Ok((m.range, m.color)),
                None => Err(RangeHighlightError(m.range)),
            })
            .collect::<Result<Vec<_>, _>>()?;
        if marks != self.marks {
            self.marks = marks;
            cx.notify();
        }
        Ok(())
    }

    pub fn clear_range_highlights(&mut self, cx: &mut Context<Self>) {
        if !self.marks.is_empty() {
            self.marks.clear();
            cx.notify();
        }
    }

    /// How many parses landed, for tests.
    #[cfg(any(test, feature = "test-support"))]
    pub fn parse_count(&self) -> usize {
        self.parse_count
    }

    /// The source range the last parse handed to the parser.
    #[cfg(any(test, feature = "test-support"))]
    pub fn last_parse(&self) -> Range<usize> {
        self.doc.last_parse()
    }

    /// The view's block parser; the first one given parses the text again with it (it may claim blocks).
    pub(super) fn set_parser(&mut self, parser: Arc<BlockParser>, cx: &mut Context<Self>) {
        if self.parser.is_some() {
            return;
        }
        self.parser = Some(parser);
        if !self.text.is_empty() {
            let text = std::mem::take(&mut self.text);
            self.replace(text, cx);
        }
    }

    /// The motion new text fades in with. Fades already running finish on the motion they started with, so a reply
    /// that settles mid-fade doesn't snap.
    pub fn set_motion(&mut self, motion: Motion) {
        self.hooks.motion = motion;
    }

    /// This frame's fades by leaf, dropping the ones that ended; asks for the next frame while any runs.
    fn fade_frame(
        &mut self,
        cx: &mut Context<Self>,
    ) -> HashMap<blocks::Key, Vec<(Range<usize>, f32)>> {
        // The executor's clock: the wall clock in the app, the test clock in a test.
        let (now, reduce) = (cx.background_executor().now(), cx.reduce_motion());
        let mut frame = HashMap::new();
        self.fades
            .retain(|key, fade| match fade.frame(now, reduce) {
                Some(ranges) => {
                    frame.insert(*key, ranges);
                    true
                }
                None => false,
            });
        if !frame.is_empty() && !self.fade_tick {
            self.fade_tick = true;
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(FADE_TICK).await;
                let _ = this.update(cx, |s, cx| {
                    s.fade_tick = false;
                    cx.notify();
                });
            })
            .detach();
        }
        frame
    }
}

impl Render for TextViewState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let _render = crate::debug_renders::count("MarkdownOwn");
        let fades = self.fade_frame(cx);
        let leaves: HashMap<blocks::Key, usize> =
            self.leaves.iter().map(|l| (l.key, l.start)).collect();
        let rem = window.rem_size();
        let draw = blocks::Draw {
            doc: &self.doc,
            hooks: &self.hooks,
            style: super::style::Style::new(cx),
            body: window.text_style().font_size.to_pixels(rem),
            rem,
            leaves: &leaves,
            marks: &self.marks,
            fades: &fades,
            highlights: &self.highlights,
            images: &self.images,
            spanless: std::cell::Cell::new(0),
            frame: self.hooks.selectable.then_some(&self.frame),
        };
        let document = draw.document(window, cx);
        self.highlights.borrow_mut().sweep();
        self.images.borrow_mut().sweep();
        document
    }
}
