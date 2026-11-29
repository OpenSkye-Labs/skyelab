//! The stream fade of one text leaf (a paragraph, a heading, a code block): characters an update adds start
//! transparent and reach full color over the motion's fade, one unit after another (a word with the white space
//! after it, or one CJK character) when the motion staggers them.

use std::ops::Range;
use std::time::{Duration, Instant};

/// How a reply's streamed text fades in; [`super::stream_fade`] builds the app's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    pub fade: Duration,
    pub stagger: Duration,
}

impl Motion {
    /// The gap between units: none for one unit, or when the units couldn't all light up within one fade (an update
    /// that large wasn't typed, and squeezing the gap only speeds the sweep), so it fades as one chunk.
    fn step(&self, units: usize) -> Duration {
        if units < 2 || self.stagger * (units as u32 - 1) > self.fade {
            return Duration::ZERO;
        }
        self.stagger
    }
}

struct Segment {
    range: Range<usize>,
    started: Instant,
}

/// One leaf's fading ranges.
pub struct Fade {
    motion: Motion,
    segments: Vec<Segment>,
}

impl Fade {
    pub fn new(motion: Motion) -> Self {
        Self {
            motion,
            segments: Vec::new(),
        }
    }

    /// The leaf's text went from `old` to `new` at `now`: what changed after their common prefix fades in.
    pub fn record(&mut self, old: &str, new: &str, now: Instant) {
        if self.motion.fade.is_zero() {
            self.segments.clear();
            return;
        }
        let mut prefix = old
            .bytes()
            .zip(new.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        while !new.is_char_boundary(prefix) {
            prefix -= 1;
        }
        self.segments.retain_mut(|s| {
            s.range.end = s.range.end.min(prefix);
            s.range.start < s.range.end
        });
        if prefix >= new.len() {
            return;
        }
        if self.motion.stagger.is_zero() {
            self.segments.push(Segment {
                range: prefix..new.len(),
                started: now,
            });
            return;
        }
        let words = units_from(new, prefix);
        let step = self.motion.step(words.len());
        self.segments
            .extend(words.into_iter().enumerate().map(|(ix, range)| Segment {
                range,
                started: now + step * ix as u32,
            }));
    }

    /// Each fading range and how much of its color it shows (0 = transparent), or `None` once nothing fades.
    pub fn frame(&mut self, now: Instant, reduce_motion: bool) -> Option<Vec<(Range<usize>, f32)>> {
        if reduce_motion || self.motion.fade.is_zero() {
            self.segments.clear();
        }
        let fade = self.motion.fade.as_secs_f32();
        self.segments
            .retain(|s| now.saturating_duration_since(s.started).as_secs_f32() < fade);
        let ranges: Vec<_> = self
            .segments
            .iter()
            .map(|s| {
                let t = now.saturating_duration_since(s.started).as_secs_f32() / fade;
                (s.range.clone(), ease_out(t).clamp(0., 1.))
            })
            .collect();
        (!ranges.is_empty()).then_some(ranges)
    }
}

/// `text` split into the units that fade one after another.
#[cfg(test)]
pub fn units(text: &str) -> Vec<Range<usize>> {
    units_from(text, 0)
}

fn units_from(text: &str, start: usize) -> Vec<Range<usize>> {
    let mut units = Vec::new();
    let (mut unit_start, mut has_glyph) = (start, false);
    let mut previous = text[..start].chars().next_back();
    for (ix, c) in text[start..].char_indices() {
        let at = start + ix;
        let starts = has_glyph
            && !c.is_whitespace()
            && (is_cjk(c) || previous.is_some_and(|p| p.is_whitespace() || is_cjk(p)));
        if starts && at > unit_start {
            units.push(unit_start..at);
            unit_start = at;
            has_glyph = false;
        }
        has_glyph |= !c.is_whitespace();
        previous = Some(c);
    }
    if unit_start < text.len() {
        units.push(unit_start..text.len());
    }
    units
}

fn is_cjk(c: char) -> bool {
    matches!(
        c as u32,
        0x3040..=0x30FF // Hiragana, Katakana
            | 0x3400..=0x4DBF // CJK Extension A
            | 0x4E00..=0x9FFF // CJK Unified Ideographs
            | 0xAC00..=0xD7AF // Hangul syllables
            | 0xF900..=0xFAFF // CJK Compatibility Ideographs
            | 0x20000..=0x2FA1F // CJK Extensions B and later
    )
}

/// CSS `ease-out`: cubic-bezier(0, 0, 0.58, 1), solved for `t` by bisection.
fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    let bezier = |u: f32, p1: f32, p2: f32| {
        3. * (1. - u) * (1. - u) * u * p1 + 3. * (1. - u) * u * u * p2 + u * u * u
    };
    let (mut lo, mut hi) = (0f32, 1f32);
    for _ in 0..40 {
        let mid = (lo + hi) / 2.;
        if bezier(mid, 0., 0.58) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    bezier((lo + hi) / 2., 0., 1.)
}
