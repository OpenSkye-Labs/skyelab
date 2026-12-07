//! Context and file chips inline in the prompt, at the caret (T3's inline context chips, `docs/user/composer.md`). A
//! chip is a marker in the prompt's plain text, `[label](skyelab-context:<id>)` or `[name](skyelab-file:<name>)`, that
//! the field draws as one of its inline tokens: it moves, deletes, undoes and copies as one unit, and the prompt's
//! value (drafted, stashed, sent) stays text. A context chip whose marker left the prompt is dormant: it is never sent,
//! and an undo brings it back. A file whose last chip a user edit deleted is removed.

use super::composer_context::{ChipKind, ContextChip};
use super::thread::ThreadView;
use crate::ui::ActiveTheme as _;
use crate::ui::TestSupportExt as _;
use crate::ui::{self, Icon, SkyeIcon, TextContent, Token, TokenContext, h_flex};
use gpui::{
    AnyElement, App, Context, FontWeight, SharedString, WeakEntity, Window, div, prelude::*, px,
};
use skyelab_agent::{Attachment, AttachmentKind as Kind};
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

const CONTEXT: &str = "](skyelab-context:";
const FILE: &str = "](skyelab-file:";
/// The longest label a marker carries; the chip itself is never wider than its row.
const MAX_LABEL: usize = 80;

/// Context chip ids, one counter for the app: a chip moved to another composer (`env_draft_machine.rs`) keeps its id.
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

pub(crate) fn next_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

/// `s` as a marker holds it: hidden characters named (never hidden inside a chip), and no brackets, line breaks or
/// control characters, so a marker is always one valid token.
fn clean(s: &str) -> String {
    let shown = skyelab_core::hidden_text::reveal(s);
    shown
        .chars()
        .map(|c| match c {
            '[' | ']' | '\u{2028}' | '\u{2029}' => ' ',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect()
}

/// What a chip shows and the agent reads in its place.
pub(crate) fn label_of(s: &str) -> String {
    let cut: String = clean(s).chars().take(MAX_LABEL).collect();
    match cut.trim() {
        "" => "chip".into(),
        t => t.into(),
    }
}

pub(crate) fn context_marker(c: &ContextChip) -> String {
    marker_of(&c.label, c.id)
}

/// A context chip's marker from its label and id.
pub(crate) fn marker_of(label: &str, id: u64) -> String {
    format!("[{}{CONTEXT}{id})", label_of(label))
}

pub(crate) fn file_marker(name: &str) -> String {
    format!("[{}{FILE}{})", label_of(name), file_href(name))
}

/// A file's part of its marker: no `)`, so a marker ends at its first one.
pub(crate) fn file_href(name: &str) -> String {
    clean(name).replace(')', "}")
}

/// Whether `text` is a chip's marker (held or not).
fn is_marker(text: &str) -> bool {
    find_markers(text)
        .first()
        .is_some_and(|m| m.range == (0..text.len()))
}

/// A chip's marker in a prompt's text, whether or not the composer holds its chip.
pub(crate) struct Found<'a> {
    pub range: Range<usize>,
    pub label: &'a str,
    pub file: bool,
    /// The context chip's id, or the file's name as its marker holds it.
    pub id: &'a str,
}

/// Every chip marker in `text`, in order.
pub(crate) fn find_markers(text: &str) -> Vec<Found<'_>> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(open) = text[from..].find('[').map(|i| from + i) {
        let start = open + 1;
        let Some(close) = text[start..].find(['[', ']', '\n']).map(|i| start + i) else {
            break;
        };
        let tail = &text[close..];
        let (file, href) = match () {
            _ if tail.starts_with(CONTEXT) => (false, close + CONTEXT.len()),
            _ if tail.starts_with(FILE) => (true, close + FILE.len()),
            _ => {
                from = close + usize::from(!tail.starts_with('['));
                continue;
            }
        };
        let Some(end) = text[href..].find([')', '\n']).map(|i| href + i) else {
            break;
        };
        from = end + 1;
        if text[end..].starts_with(')') && end > href {
            out.push(Found {
                range: open..end + 1,
                label: &text[start..close],
                file,
                id: &text[href..end],
            });
        }
    }
    out
}

/// `text` with each chip marker replaced by what `to` gives for it, in one pass (so a new marker is never mapped
/// again); `None`: its label, so a stale marker can't take a live chip's id.
pub(crate) fn remap(text: &str, to: impl Fn(&Found) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for m in find_markers(text) {
        out.push_str(&text[at..m.range.start]);
        out.push_str(&to(&m).unwrap_or_else(|| clean(m.label)));
        at = m.range.end;
    }
    out.push_str(&text[at..]);
    out
}

/// `text` with every chip marker as its label (a stash entry's snippet); with `files`, file markers stay.
pub(crate) fn unmarked(text: &str, files: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for m in find_markers(text)
        .into_iter()
        .filter(|m| !(files && m.file))
    {
        out.push_str(&text[at..m.range.start]);
        out.push_str(&clean(m.label));
        at = m.range.end;
    }
    out.push_str(&text[at..]);
    out
}

/// A file shown as an inline chip: anything but an image, which keeps its thumbnail above the prompt (T3's).
pub(crate) fn inline_file(a: &Attachment) -> bool {
    !matches!(a.kind, Kind::Image(_))
}

/// What a chip is, for drawing it and naming it.
pub(crate) struct ChipInfo {
    pub marker: String,
    pub kind: Option<ChipKind>,
    pub label: String,
}

impl ThreadView {
    /// The chips the composer holds: each one's marker, kind (`None`: a file) and shown label.
    pub(in crate::workspace) fn chip_infos(&self) -> Vec<ChipInfo> {
        let contexts = self.composer.contexts.iter().map(|c| ChipInfo {
            marker: context_marker(c),
            kind: Some(c.kind),
            label: label_of(&c.chip_label()),
        });
        let files =
            (self.composer.attachments.iter().filter(|a| inline_file(a))).map(|a| ChipInfo {
                marker: file_marker(&a.name),
                kind: None,
                label: label_of(&a.name),
            });
        contexts.chain(files).collect()
    }

    /// Puts `marker` and a space at the prompt's caret (after a space when the caret follows a word), once the
    /// current update is over: a chip often comes from a task with no window.
    pub(in crate::workspace) fn insert_chip(&mut self, marker: String, cx: &mut Context<Self>) {
        self.later(cx, move |this, window, cx| {
            this.insert_at_caret(&format!("{marker} "), window, cx);
            cx.notify();
        });
    }

    /// Takes every copy of `marker` out of the prompt (its chip went), as [`Self::insert_chip`] puts one in.
    pub(in crate::workspace) fn remove_chip_text(
        &mut self,
        marker: String,
        cx: &mut Context<Self>,
    ) {
        self.later(cx, move |this, window, cx| {
            this.prompt.update(cx, |p, cx| {
                while let Some(at) = p.value().find(&marker) {
                    p.set_selected_range(at..at + marker.len(), cx);
                    p.replace("", window, cx);
                }
            });
        });
    }

    fn later(
        &self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let (view, handle) = (cx.weak_entity(), self.window);
        cx.defer(move |cx| {
            let _ = handle.update(cx, |_, window, cx| {
                view.update(cx, |t, cx| f(t, window, cx))
            });
        });
    }

    /// A user edit deleted the last chip of these files: they go (T3's). Call before [`Self::note_chip_files`].
    pub(in crate::workspace) fn drop_unchipped_files(&mut self, cx: &mut Context<Self>) {
        let text = self.prompt.read(cx).value();
        let gone: Vec<String> = (self.composer.chip_files.iter())
            .filter(|n| !text.contains(&file_marker(n)))
            .cloned()
            .collect();
        if gone.is_empty() {
            return;
        }
        let composer = &mut self.composer;
        (composer.attachments).retain(|a| !(inline_file(a) && gone.contains(&a.name)));
        if (composer.pasted.as_ref()).is_some_and(|(n, _)| gone.contains(n)) {
            composer.pasted = None;
        }
        if composer
            .open_file
            .as_ref()
            .is_some_and(|n| gone.contains(n))
        {
            composer.open_file = None;
        }
        cx.notify();
    }

    /// [`Self::note_chip_files`] for the prompt as it is: after a `set_value`, which emits no Change.
    pub(in crate::workspace) fn renote_chip_files(&mut self, cx: &App) {
        let text = self.prompt.read(cx).value();
        self.note_chip_files(&text);
    }

    /// `set_value` on the prompt, its chips' files noted again (it emits no Change: a chip it clears isn't deleted).
    pub(in crate::workspace) fn reset_prompt(
        &mut self,
        text: impl AsRef<str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.prompt
            .update(cx, |p, cx| p.set_value(text, window, cx));
        self.renote_chip_files(cx);
    }

    /// The prompt with each chip as its name: where the text goes somewhere chips can't (an answer, a schedule).
    pub(in crate::workspace) fn plain_prompt(&self, cx: &App) -> String {
        unmarked(&self.prompt.read(cx).value(), false)
    }

    /// Notes which files have a chip in the prompt now, for [`Self::drop_unchipped_files`].
    pub(in crate::workspace) fn note_chip_files(&mut self, text: &str) {
        self.composer.chip_files = (self.composer.attachments.iter())
            .filter(|a| inline_file(a) && text.contains(&file_marker(&a.name)))
            .map(|a| a.name.clone())
            .collect();
    }

    /// `name`, or `name (2)` and on, so no two files share a chip.
    pub(in crate::workspace) fn unique_file_name(&self, name: String) -> String {
        let taken = |n: &str| {
            let m = file_marker(n);
            self.composer
                .attachments
                .iter()
                .any(|a| file_marker(&a.name) == m)
        };
        if !taken(&name) {
            return name;
        }
        let (stem, ext) = match name.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() => (s.to_owned(), format!(".{e}")),
            _ => (name.clone(), String::new()),
        };
        (2..)
            .map(|n| format!("{stem} ({n}){ext}"))
            .find(|n| !taken(n))
            .unwrap_or(name)
    }

    /// `text` with each chip marker in its label's place (a file's: its name), as the agent reads it. A context chip
    /// under a binding that no longer allows it loses its marker.
    pub(in crate::workspace) fn expand_chips(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut at = 0;
        for m in find_markers(text) {
            out.push_str(&text[at..m.range.start]);
            at = m.range.end;
            let contexts = &self.composer.contexts;
            if m.file {
                let files = self.composer.attachments.iter();
                match files
                    .filter(|a| inline_file(a))
                    .find(|a| file_href(&a.name) == m.id)
                {
                    Some(a) => out.push_str(&clean(&a.name)),
                    None => out.push_str(&clean(m.label)),
                }
            } else if let Some(c) = contexts.iter().find(|c| c.id.to_string() == m.id) {
                if self.chip_allowed(c.bound.as_ref()) {
                    out.push_str(&clean(m.label));
                }
            } else {
                out.push_str(&clean(m.label));
            }
        }
        out.push_str(&text[at..]);
        out
    }

    /// What a send of the prompt as it stands would give the agent.
    #[cfg(all(test, unix))] // its tests run the fake agent, a shell script
    pub(in crate::workspace) fn sent_now(&self, cx: &App) -> String {
        self.with_contexts(self.prompt.read(cx).value().trim(), false)
    }

    /// The context chips whose marker is in `text`: the ones a send of it carries.
    pub(in crate::workspace) fn chips_in<'a>(&'a self, text: &str) -> Vec<&'a ContextChip> {
        let ids: Vec<&str> = find_markers(text)
            .into_iter()
            .filter(|m| !m.file)
            .map(|m| m.id)
            .collect();
        let contexts = self.composer.contexts.iter();
        contexts
            .filter(|c| ids.contains(&c.id.to_string().as_str()))
            .collect()
    }

    /// A chip was clicked: a thread or pull request chip opens its thread, a review chip the Changes tab; any other
    /// opens or closes its text above the prompt.
    pub(in crate::workspace) fn open_chip(
        &mut self,
        marker: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut quote = None;
        if let Some(c) = self
            .composer
            .contexts
            .iter_mut()
            .find(|c| context_marker(c) == marker)
        {
            quote = (c.kind == ChipKind::Quote && !c.open).then_some(c.id);
            match (c.kind, c.thread) {
                (ChipKind::Thread | ChipKind::PullRequest, Some(id)) => {
                    let open = Box::new(crate::workspace::OpenThread { id });
                    return crate::workspace::dispatch(open, window, cx);
                }
                (ChipKind::Review, _) => {
                    return cx.emit(super::thread::ThreadViewEvent::OpenChanges);
                }
                _ => c.open = !c.open,
            }
        } else if let Some(a) = self
            .composer
            .attachments
            .iter()
            .find(|a| file_marker(&a.name) == marker)
        {
            let name = Some(a.name.clone());
            let open = &mut self.composer.open_file;
            *open = if *open == name { None } else { name };
        }
        if let Some(id) = quote {
            self.edit_quote_note(id, window, cx);
        }
        cx.notify();
    }
}

/// The chip tokens over every copy of each held chip's marker in `text`, and the held tokens over a marker whose chip
/// went (a file removed, then an undo), which go back to plain text.
pub(in crate::workspace) fn tokens(
    text: &str,
    chips: &[ChipInfo],
    held: &[crate::ui::TokenSpan],
) -> (Vec<(Range<usize>, Token)>, Option<TextContent>) {
    let found = chips.iter().flat_map(|c| {
        text.match_indices(c.marker.as_str()).map(|(at, m)| {
            (
                at..at + m.len(),
                Token::new(m.to_owned()).with_label(c.label.clone()),
            )
        })
    });
    let stale = |t: &str| is_marker(t) && !chips.iter().any(|c| c.marker == t);
    let keep = match held.iter().any(|s| stale(s.token().text())) {
        true => Some(
            held.iter()
                .filter(|s| !stale(s.token().text()))
                .try_fold(TextContent::new(text.to_owned()), |c, s| {
                    c.with_token(s.range(), s.token().clone())
                })
                .unwrap_or_else(|_| TextContent::new(text.to_owned())),
        ),
        false => None,
    };
    (found.collect(), keep)
}

/// A context or file chip, as T3 draws one inline: the kind's icon and a medium label in its ink, clickable to open its
/// source. `None`: the token isn't a chip's marker (a mention, a hidden character).
pub(in crate::workspace) fn chip(
    ctx: &TokenContext,
    view: &WeakEntity<ThreadView>,
    cx: &App,
) -> Option<AnyElement> {
    let marker = ctx.token().text().to_string();
    if !is_marker(&marker) {
        return None;
    }
    let theme = cx.theme();
    let kind = view.upgrade().and_then(|v| {
        let t = v.read(cx);
        (t.chip_infos().into_iter()).find(|c| c.marker == marker)
    });
    let kind = kind.and_then(|c| c.kind);
    let (icon, ink, what) = match kind {
        Some(k) => {
            let (icon, ink) = k.icon(cx);
            (icon, ink, k.name())
        }
        None => (SkyeIcon::File, ui::ink(theme, theme.primary), "File"),
    };
    let label = ctx.token().label().clone();
    let view = view.clone();
    Some(
        h_flex()
            .id(("inline-chip", ctx.range().start))
            .debug_selector(|| "inline-chip".into())
            .role(gpui::accesskit::Role::Button)
            .aria_label(SharedString::from(format!("{what} chip: {label}")))
            .h(ctx.line_height())
            .max_w(ctx.available_width())
            .gap(px(3.))
            .px(px(1.))
            .rounded(ui::RADIUS_SM)
            .when(ctx.is_selected(), |this| this.bg(theme.selection))
            .text_color(ink)
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .on_click(move |_, window, cx| {
                let _ = view.update(cx, |t, cx| t.open_chip(&marker, window, cx));
            })
            .child(Icon::new(icon).size(px(14.)).flex_shrink_0())
            .child(div().min_w_0().truncate().child(label))
            .test_support()
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_are_found_and_shown_as_their_labels() {
        let file = file_marker("a (1).txt");
        assert_eq!(
            file, "[a (1).txt](skyelab-file:a (1}.txt)",
            "a file's part has no `)`"
        );
        let text = format!("see [x] [Terminal 2](skyelab-context:7) and {file} [y](other:1)");
        let found: Vec<_> = find_markers(&text)
            .into_iter()
            .map(|m| (m.label, m.file, m.id))
            .collect();
        assert_eq!(
            found,
            [("Terminal 2", false, "7"), ("a (1).txt", true, "a (1}.txt")]
        );
        assert_eq!(
            unmarked(&text, false),
            "see [x] Terminal 2 and a (1).txt [y](other:1)"
        );
        assert_eq!(
            unmarked(&text, true),
            format!("see [x] Terminal 2 and {file} [y](other:1)")
        );
        assert!(
            find_markers("[a\n](skyelab-context:1) [b](skyelab-context:\n)").is_empty(),
            "one line each"
        );
    }

    #[test]
    fn a_remap_is_one_pass_and_drops_stale_ids() {
        // Restored after a restart: old 2 takes new 3, old 3 takes 4. Mapped one by one, the second would rewrite both.
        let text = "[T](skyelab-context:2) [T](skyelab-context:3) [S](skyelab-context:9)";
        let new = |id: &str| match id {
            "2" => Some(marker_of("T", 3)),
            "3" => Some(marker_of("T", 4)),
            _ => None,
        };
        let out = remap(text, |m| new(m.id));
        assert_eq!(
            out, "[T](skyelab-context:3) [T](skyelab-context:4) S",
            "a stale one is its label"
        );
    }

    #[test]
    fn labels_never_hide_or_break_a_marker() {
        assert_eq!(label_of("a]b[c\n\u{200B}"), "a b c ⟪ZWSP⟫");
        assert_eq!(label_of(" \t "), "chip");
        assert_eq!(label_of(&"x".repeat(200)).chars().count(), MAX_LABEL);
        assert!(is_marker(&marker_of("a]b", 3)));
    }
}
